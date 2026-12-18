//! The events socket: a WebSocket that lives only as long as its session.
use super::cookie;
use crate::announce::{Announcer, Notice};
use axum::{
    body::Bytes,
    extract::{
        ws::{close_code, CloseCode, CloseFrame, Message, WebSocket},
        State, WebSocketUpgrade,
    },
    http::HeaderMap,
    response::Response,
};
use sidereal_core::database::Database;
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{broadcast::error::RecvError, Semaphore},
    time::{interval_at, sleep, timeout, timeout_at, Instant, MissedTickBehavior},
};

const HEARTBEAT: &str = r#"{"type":"heartbeat"}"#;
/// How long the server gives a close: its frame's send and the client's
/// answer together.
const CLOSING_GRACE: Duration = Duration::from_secs(5);
/// The server ignores what a client sends, so it reads no more than this.
const MAX_CLIENT_MESSAGE: usize = 4 * 1024;

/// How often the socket beats, how long the client may stay silent, and how
/// long one session check may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventTiming {
    pub heartbeat: Duration,
    pub silence: Duration,
    pub check: Duration,
}

impl Default for EventTiming {
    fn default() -> Self {
        Self {
            heartbeat: Duration::from_secs(30),
            silence: Duration::from_secs(60),
            check: Duration::from_secs(5),
        }
    }
}

/// What the events route needs beside the database.
pub struct EventsSetup {
    pub timing: EventTiming,
    pub announcer: Announcer,
    /// The test's socket task gate, `None` in production.
    pub gate: Option<Arc<Semaphore>>,
}

/// The events route's state: the database, the timing, the broadcast of
/// Asset messages, and the test's socket task gate, `None` in production.
pub type EventsState = (Database, EventTiming, Announcer, Option<Arc<Semaphore>>);

/// The guards have admitted the request, so the cookie names a live session.
/// The socket subscribes to Asset messages here, before the 101, so a
/// message sent at once after the 101 reaches its task even before the task
/// first runs.
pub async fn open(
    State((database, timing, announcer, gate)): State<EventsState>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let token = cookie::token(&headers).unwrap_or_default().to_owned();
    let notices = announcer.subscribe();
    upgrade
        .max_message_size(MAX_CLIENT_MESSAGE)
        .max_frame_size(MAX_CLIENT_MESSAGE)
        .on_upgrade(move |socket| async move {
            if let Some(gate) = gate {
                match gate.acquire().await {
                    Ok(permit) => permit.forget(),
                    Err(_) => return,
                }
            }
            watch(socket, database, token, timing, notices).await;
        })
}

/// One task per socket. The session is checked again before each heartbeat,
/// before each Asset message and on each client message, whose content is
/// ignored. A client that sends nothing, not even a pong, for the silence
/// window is dropped.
///
/// The loop runs one wait at a time, and while it waits it runs no other
/// check, so each wait is bounded: a session check by the earlier of the
/// silence deadline and `timing.check` after it starts, the heartbeat's
/// check by `timing.check` after its tick was due, and a send by the
/// connection deadline, the earlier of the silence deadline and the next
/// heartbeat check, `next_check`. A check still waiting closes with 1011; a
/// send still waiting ends the connection with no close frame, since a
/// half-sent frame cannot be followed by one.
async fn watch(
    mut socket: WebSocket,
    database: Database,
    token: String,
    timing: EventTiming,
    mut notices: tokio::sync::broadcast::Receiver<Notice>,
) {
    let mut next_check = Instant::now() + timing.heartbeat;
    let mut beat = interval_at(next_check, timing.heartbeat);
    beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let silence = sleep(timing.silence);
    tokio::pin!(silence);
    let check_deadline = |silence: Instant| std::cmp::min(silence, Instant::now() + timing.check);
    loop {
        tokio::select! {
            () = &mut silence => return,
            due = beat.tick() => {
                next_check = Instant::now() + timing.heartbeat;
                // Counted from when the tick was due, not from now: a check
                // already running at the tick, such as one before an Asset
                // message, cannot push this one, and so the close of a
                // revoked session's socket, past the tick plus `timing.check`.
                let deadline = std::cmp::min(silence.deadline(), due + timing.check);
                if let Some(code) = recheck(&database, &token, deadline).await {
                    return close(socket, code).await;
                }
                let beat = async {
                    socket.send(Message::text(HEARTBEAT)).await?;
                    socket.send(Message::Ping(Bytes::new())).await
                };
                let deadline = std::cmp::min(silence.deadline(), next_check);
                if !matches!(timeout_at(deadline, beat).await, Ok(Ok(()))) {
                    return;
                }
            }
            notice = notices.recv() => match notice {
                Ok(Notice::Asset(text)) => {
                    let deadline = check_deadline(silence.deadline());
                    if let Some(code) = recheck(&database, &token, deadline).await {
                        return close(socket, code).await;
                    }
                    let deadline = std::cmp::min(silence.deadline(), next_check);
                    let send = socket.send(Message::text(&*text));
                    if !matches!(timeout_at(deadline, send).await, Ok(Ok(()))) {
                        return;
                    }
                }
                // A message this socket needed is gone: close, so the page
                // loads the list again.
                Ok(Notice::Lost) | Err(RecvError::Lagged(_)) => {
                    return close(socket, close_code::ERROR).await;
                }
                // The library, and so the router, is gone.
                Err(RecvError::Closed) => return,
            },
            frame = socket.recv() => match frame {
                Some(Ok(Message::Text(_) | Message::Binary(_))) => {
                    silence.as_mut().reset(Instant::now() + timing.silence);
                    let deadline = check_deadline(silence.deadline());
                    if let Some(code) = recheck(&database, &token, deadline).await {
                        return close(socket, code).await;
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {
                    silence.as_mut().reset(Instant::now() + timing.silence);
                }
                // The reply to the client's close frame is queued, and goes
                // out on the next read. Without it a browser reports 1006.
                Some(Ok(Message::Close(_))) => {
                    let _ = timeout(CLOSING_GRACE, socket.recv()).await;
                    return;
                }
                Some(Err(_)) | None => return,
            },
        }
    }
}

/// The close code for a session that can no longer hold the socket, or
/// `None` while it can. A lookup still waiting at `deadline` counts as
/// PostgreSQL that cannot be read.
async fn recheck(database: &Database, token: &str, deadline: Instant) -> Option<CloseCode> {
    match timeout_at(deadline, database.session_alive(token)).await {
        Ok(Ok(true)) => None,
        Ok(Ok(false)) => Some(close_code::POLICY),
        Ok(Err(_)) | Err(_) => Some(close_code::ERROR),
    }
}

/// Send the close frame, then wait for the client's. Dropping the connection
/// with its reply unread would send a TCP reset, and the browser could then
/// report 1006 in place of `code`. The whole close is held to
/// `CLOSING_GRACE`: a client that reads nothing cannot keep the task
/// waiting, and its connection ends with no close frame.
async fn close(mut socket: WebSocket, code: CloseCode) {
    let frame = CloseFrame {
        code,
        reason: "".into(),
    };
    let _ = timeout(CLOSING_GRACE, async {
        if socket.send(Message::Close(Some(frame))).await.is_err() {
            return;
        }
        while let Some(Ok(frame)) = socket.recv().await {
            if matches!(frame, Message::Close(_)) {
                return;
            }
        }
    })
    .await;
}
