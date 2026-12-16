//! Asset messages for the events socket: one in-process broadcast that every
//! open socket subscribes to, fed by one reading task.
//!
//! The upload and the worker ask for an Asset's message after each change
//! commits, with [`Announcer::request`], which only queues the request. The
//! reading task takes the requests in order, reads each Asset's list entry,
//! and broadcasts it, so the order of reads is the order of sends and the
//! last message for an Asset shows its latest state. A read that fails, or
//! has not finished by its request's deadline, makes the task broadcast
//! [`Notice::Lost`], and every socket closes so its page loads the list
//! again.
use crate::{assets, Log};
use serde_json::json;
use sidereal_core::database::Database;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    sync::{broadcast, mpsc},
    time::{timeout_at, Instant},
};
use uuid::Uuid;

/// How many notices the broadcast holds for each receiver. A socket whose
/// task falls further behind closes with 1011.
pub const CAPACITY: usize = 256;

/// How long the reading task may take to read an Asset for its message,
/// counted from the request.
pub const READ_LIMIT: Duration = Duration::from_secs(5);

/// What every open socket receives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// The serialized Asset message, `{"type":"asset","asset":<entry>}`,
    /// sent as is.
    Asset(Arc<str>),
    /// A message could not be built: every socket closes with 1011.
    Lost,
}

/// One request for an Asset's message: the goal whose state the entry
/// shows, the Asset, and when the request was made.
#[derive(Debug)]
struct Request {
    goal: String,
    asset: Uuid,
    at: Instant,
}

/// The broadcast of Asset messages, and the queue of requests for them.
/// Cloning shares both.
#[derive(Clone)]
pub struct Announcer {
    notices: broadcast::Sender<Notice>,
    requests: mpsc::UnboundedSender<Request>,
    /// The queue's reading end, until [`Announcer::start`] takes it.
    queue: Arc<Mutex<Option<mpsc::UnboundedReceiver<Request>>>>,
}

impl Default for Announcer {
    fn default() -> Self {
        let (notices, _) = broadcast::channel(CAPACITY);
        let (requests, queue) = mpsc::unbounded_channel();
        Self {
            notices,
            requests,
            queue: Arc::new(Mutex::new(Some(queue))),
        }
    }
}

impl Announcer {
    /// Send `notice` to every receiver subscribed now. It never waits, and a
    /// notice with no receiver is dropped.
    pub fn send(&self, notice: Notice) {
        let _ = self.notices.send(notice);
    }

    /// Ask for the message of `asset`, showing the state of its `goal`. The
    /// request is queued and this returns at once: the caller never waits
    /// for the read or the send. Call it after the change it announces has
    /// committed. The read must finish within the read limit of the time of
    /// this call.
    pub fn request(&self, goal: &str, asset: Uuid) {
        let _ = self.requests.send(Request {
            goal: goal.to_owned(),
            asset,
            at: Instant::now(),
        });
    }

    /// A receiver of every notice sent from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Notice> {
        self.notices.subscribe()
    }

    /// Spawn the one reading task over `database`, writing its lines to
    /// `log`, with `read_limit` from each request to the end of its read. A
    /// second call starts nothing more. The task ends when every
    /// [`Announcer`] is dropped.
    pub fn start(&self, database: Database, log: Log, read_limit: Duration) {
        let taken = self
            .queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        let Some(queue) = taken else {
            return;
        };
        let notices = self.notices.clone();
        tokio::spawn(read(queue, database, log, read_limit, notices));
    }
}

/// Take each request in order, read its Asset held to the request's
/// deadline, and broadcast its message. On a read that fails, finds no
/// Asset or does not finish in time, log one line and [`give_up`].
async fn read(
    mut queue: mpsc::UnboundedReceiver<Request>,
    database: Database,
    log: Log,
    read_limit: Duration,
    notices: broadcast::Sender<Notice>,
) {
    while let Some(request) = queue.recv().await {
        let deadline = request.at + read_limit;
        let unfinished = || format!("the read did not finish within {read_limit:?}");
        let error = if Instant::now() >= deadline {
            unfinished()
        } else {
            match timeout_at(deadline, database.asset(request.asset, &request.goal)).await {
                Ok(Ok(Some(record))) => {
                    let message = json!({ "type": "asset", "asset": assets::entry(&record) });
                    let _ = notices.send(Notice::Asset(message.to_string().into()));
                    continue;
                }
                Ok(Ok(None)) => "the Asset is missing".to_owned(),
                Ok(Err(error)) => error.to_string(),
                Err(_) => unfinished(),
            }
        };
        log.line(&format!(
            "the Asset message for asset {} could not be built: {error}",
            request.asset
        ));
        give_up(&mut queue, || {
            let _ = notices.send(Notice::Lost);
        });
    }
}

/// Discard every request queued now, with no read and no log line, and only
/// then call `send_lost`. Each socket that gets the `Lost` loads the list
/// again, which reads after every discarded change. A request queued while
/// or after `Lost` is sent stays, so it is read and sent: a socket that
/// subscribed after the `Lost` still learns of that change.
fn give_up(queue: &mut mpsc::UnboundedReceiver<Request>, send_lost: impl FnOnce()) {
    while queue.try_recv().is_ok() {}
    send_lost();
}

#[cfg(test)]
#[path = "../../core/src/database/test_support.rs"]
#[allow(dead_code)]
mod test_support;

#[cfg(test)]
mod tests {
    use super::{test_support::TestDatabase, *};
    use sidereal_core::database::initialize;
    use sqlx::{Connection, PgConnection};
    use tokio::sync::broadcast::error::TryRecvError;

    /// A log that keeps its lines for the test to read.
    fn kept_log() -> (Log, Arc<Mutex<Vec<String>>>) {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let kept = lines.clone();
        let log = Log::new(move |line| kept.lock().unwrap().push(line.to_owned()));
        (log, lines)
    }

    async fn database(db: &TestDatabase) -> Database {
        initialize(
            db.options.clone(),
            Duration::from_secs(10),
            Duration::from_secs(10),
        )
        .await
        .unwrap()
    }

    /// Insert an original named `name` with one version and its `pending`
    /// goal `processed`, and answer its id.
    async fn original(db: &TestDatabase, name: &str, hash: char) -> Uuid {
        let (asset, version) = (Uuid::new_v4(), Uuid::new_v4());
        let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "BEGIN; \
             INSERT INTO public.assets (id, kind, name, current_version_id, origin) \
             VALUES ('{asset}', 'image', '{name}', '{version}', 'source'); \
             INSERT INTO public.asset_versions (id, asset_id, content_hash, byte_size, \
             media_type, source_id, source_version, ingested_at) VALUES ('{version}', \
             '{asset}', '{}', 4, 'image/png', 'image.manual-upload', '0.1.0', now()); \
             INSERT INTO public.processing_goals (id, asset_version_id, goal, state, \
             queued_at, updated_at) VALUES (gen_random_uuid(), '{version}', 'processed', \
             'pending', now(), now()); \
             COMMIT;",
            hash.to_string().repeat(64)
        )))
        .execute(&mut conn)
        .await
        .unwrap();
        asset
    }

    #[tokio::test]
    async fn requests_send_in_the_order_they_were_made() {
        let db = TestDatabase::new();
        let database = database(&db).await;
        let ids = [
            original(&db, "a.png", 'a').await,
            original(&db, "b.png", 'b').await,
            original(&db, "c.png", 'c').await,
        ];
        let (log, _) = kept_log();
        let announcer = Announcer::default();
        let mut receiver = announcer.subscribe();
        // Every request is queued before the task starts, so it finds them
        // all waiting together. Asked in an order other than the inserts'.
        let order = [ids[2], ids[0], ids[1]];
        for id in order {
            announcer.request("processed", id);
        }
        announcer.start(database, log, READ_LIMIT);
        for id in order {
            let notice = timeout_at(Instant::now() + READ_LIMIT, receiver.recv())
                .await
                .expect("no notice in time")
                .unwrap();
            let Notice::Asset(text) = notice else {
                panic!("{notice:?}");
            };
            let message: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(message["asset"]["id"], id.to_string());
        }
    }

    #[tokio::test]
    async fn a_failed_read_sends_lost_and_logs_one_line() {
        let db = TestDatabase::new();
        let database = database(&db).await;
        database.close().await;
        let (log, lines) = kept_log();
        let announcer = Announcer::default();
        let mut receiver = announcer.subscribe();
        announcer.start(database, log, READ_LIMIT);
        let id = Uuid::new_v4();
        announcer.request("processed", id);
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(5), receiver.recv())
                .await
                .expect("no notice in time")
                .unwrap(),
            Notice::Lost
        );
        let lines = lines.lock().unwrap().clone();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with(&format!(
                "the Asset message for asset {id} could not be built: "
            )),
            "{}",
            lines[0]
        );
    }

    #[tokio::test]
    async fn a_read_that_does_not_finish_sends_one_lost_within_the_limit() {
        let db = TestDatabase::new();
        let database = database(&db).await;
        let mut locker = PgConnection::connect_with(&db.options).await.unwrap();
        let mut held = locker.begin().await.unwrap();
        sqlx::query("LOCK TABLE public.assets IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *held)
            .await
            .unwrap();
        let (log, lines) = kept_log();
        let announcer = Announcer::default();
        let mut receiver = announcer.subscribe();
        announcer.start(database, log, Duration::from_secs(1));
        let (first, second) = (Uuid::new_v4(), Uuid::new_v4());
        let asked = Instant::now();
        announcer.request("processed", first);
        announcer.request("processed", second);
        assert!(asked.elapsed() < Duration::from_millis(100));
        let notice = timeout_at(asked + Duration::from_secs(2), receiver.recv())
            .await
            .expect("no notice within 2 seconds of the first request")
            .unwrap();
        assert_eq!(notice, Notice::Lost);
        tokio::time::sleep_until(asked + Duration::from_secs(2)).await;
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
        let lines = lines.lock().unwrap().clone();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains(&first.to_string()), "{}", lines[0]);
        held.rollback().await.unwrap();
    }

    #[test]
    fn a_request_made_while_lost_is_sent_survives() {
        let announcer = Announcer::default();
        let mut queue = announcer.queue.lock().unwrap().take().unwrap();
        let mut receiver = announcer.subscribe();
        let (stale, fresh) = (Uuid::new_v4(), Uuid::new_v4());
        announcer.request("processed", stale);
        give_up(&mut queue, || {
            announcer.request("processed", fresh);
            announcer.send(Notice::Lost);
        });
        assert_eq!(receiver.try_recv(), Ok(Notice::Lost));
        let left = queue
            .try_recv()
            .expect("the request made while Lost was sent");
        assert_eq!(left.asset, fresh);
        assert!(queue.try_recv().is_err());
    }
}
