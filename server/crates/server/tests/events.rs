//! The events socket, served on a real port: an upgrade needs a connection,
//! which `oneshot` cannot give it.
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use sidereal_core::{
    database::{initialize, initialize_with_storage, Database},
    storage::{objects::ObjectStore, StorageRoot},
};
use sidereal_pack_image::{ImagePack, FILE_SIZE, MAKE_PREVIEW, READ_HEADER};
use sidereal_plugin_abi::{
    AssetContext, FacetSchema, FacetScope, FacetType, FacetValue, Operator, OperatorError, Pack,
    Registry,
};
use sidereal_server::{
    announce::Notice,
    app_with_library,
    config::AllowedOrigins,
    preview::{WorkerCommand, WorkerRunner},
    processing, with_trusted_proxies, EventTiming, Library, Log, Tuning,
};
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::Semaphore,
    time::Instant,
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{
        client::IntoClientRequest, handshake::client::Response, protocol::frame::coding::CloseCode,
        Error, Message,
    },
    MaybeTlsStream, WebSocketStream,
};
use tower::ServiceExt;

#[path = "../../core/src/database/test_support.rs"]
mod test_support;
#[path = "../../packs/image/tests/common/tiff.rs"]
mod tiff;
use test_support::TestDatabase;

const PASSWORD: &str = "correct-horse-battery";
const SECONDS: Duration = Duration::from_secs(10);
const PNG: &[u8] = include_bytes!("fixtures/nebula.png");
const JPEG: &[u8] = include_bytes!("fixtures/nebula.jpg");
const BOUNDARY: &str = "sidereal-test-boundary";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Short enough that a test waits well under a second for a tick. The
/// silence window is long, so a test that stops reading for a while, as
/// while a password is hashed, is not dropped for it.
const FAST: EventTiming = EventTiming {
    heartbeat: Duration::from_millis(200),
    silence: Duration::from_secs(10),
    check: Duration::from_secs(5),
};

/// A silence window a test can wait out.
const QUIET: EventTiming = EventTiming {
    heartbeat: Duration::from_millis(200),
    silence: Duration::from_millis(600),
    check: Duration::from_secs(5),
};

/// Long enough that a close within a second came from a client message,
/// not from a tick.
const SLOW: EventTiming = EventTiming {
    heartbeat: Duration::from_secs(10),
    silence: Duration::from_secs(20),
    check: Duration::from_secs(5),
};

/// A heartbeat longer than any test's wait, so no heartbeat check is what
/// closes a socket.
const STILL: EventTiming = EventTiming {
    heartbeat: Duration::from_secs(60),
    silence: Duration::from_secs(120),
    check: Duration::from_secs(5),
};

/// A short heartbeat and a long silence window, so a test that reads
/// nothing sees the send deadline end the connection, not the silence.
const BUSY: EventTiming = EventTiming {
    heartbeat: Duration::from_secs(3),
    silence: Duration::from_secs(60),
    check: Duration::from_secs(5),
};

/// A short session check, so a stalled check ends within a test.
const STALL: EventTiming = EventTiming {
    heartbeat: Duration::from_secs(10),
    silence: Duration::from_secs(60),
    check: Duration::from_secs(1),
};

/// A throwaway storage folder under the target tree.
struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "events-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A claimed instance served on `127.0.0.1:0`, the cookie Sam got by
/// signing in, the server's own database handle, its router and library,
/// and every line it logged.
struct Served {
    addr: SocketAddr,
    cookie: String,
    database: Database,
    app: Router,
    library: Library,
    lines: Arc<Mutex<Vec<String>>>,
    options: sqlx::postgres::PgConnectOptions,
    _storage: Option<Dir>,
}

/// A served instance with no managed storage.
async fn served(db: &TestDatabase, timing: EventTiming) -> Served {
    serve(db, timing, None, None, |library| library).await
}

/// A served instance with no managed storage whose socket tasks each wait
/// for a permit from `gate`.
async fn gated(db: &TestDatabase, timing: EventTiming, gate: &Arc<Semaphore>) -> Served {
    serve(db, timing, Some(gate.clone()), None, |library| library).await
}

/// A served instance with managed storage, whose production library
/// `change` changes first, started as `main` starts one.
async fn stored(
    db: &TestDatabase,
    timing: EventTiming,
    change: impl FnOnce(Library) -> Library,
) -> Served {
    serve(db, timing, None, Some(Dir::new()), change).await
}

async fn serve(
    db: &TestDatabase,
    timing: EventTiming,
    gate: Option<Arc<Semaphore>>,
    storage: Option<Dir>,
    change: impl FnOnce(Library) -> Library,
) -> Served {
    let (database, objects) = match &storage {
        Some(storage) => {
            let root = StorageRoot::new(&storage.0).unwrap();
            let (database, paired, _) =
                initialize_with_storage(db.options.clone(), SECONDS, SECONDS, &root)
                    .await
                    .unwrap();
            (database, Some(ObjectStore::open(&root, paired).unwrap()))
        }
        None => (
            initialize(db.options.clone(), SECONDS, SECONDS)
                .await
                .unwrap(),
            None,
        ),
    };
    let lines = Arc::new(Mutex::new(Vec::new()));
    let written = lines.clone();
    let log = Log::new(move |line| written.lock().unwrap().push(line.to_owned()));
    let library = change(Library::new(objects).with_previews(helper()));
    processing::recover(&database, &library, &log)
        .await
        .unwrap();
    let app = with_trusted_proxies(
        app_with_library(
            database.clone(),
            AllowedOrigins::default(),
            Tuning {
                events: timing,
                log,
                socket_gate: gate,
                ..Tuning::default()
            },
            library.clone(),
        ),
        Default::default(),
    );
    let credentials = serde_json::json!({ "username": "sam", "password": PASSWORD }).to_string();
    let claimed = post(&app, "/api/claim", &credentials).await;
    assert_eq!(claimed.status(), StatusCode::CREATED);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let served_app = app.clone();
    tokio::spawn(async move {
        axum::serve(
            listener,
            served_app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
    });
    let mut served = Served {
        addr,
        cookie: String::new(),
        database,
        app,
        library,
        lines,
        options: db.options.clone(),
        _storage: storage,
    };
    served.cookie = served.sign_in().await;
    served
}

/// A preview runner over the helper built with this server.
fn helper() -> Arc<WorkerRunner> {
    Arc::new(WorkerRunner::new(WorkerCommand {
        program: env!("CARGO_BIN_EXE_sidereal-preview-worker").into(),
        args: Vec::new(),
    }))
}

async fn post(app: &Router, uri: &str, body: &str) -> axum::response::Response {
    let request = Request::post(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap();
    app.clone().oneshot(request).await.unwrap()
}

impl Served {
    async fn open(&self) -> Result<Socket, Error> {
        self.open_with(Some(&self.cookie)).await
    }

    async fn open_with(&self, cookie: Option<&str>) -> Result<Socket, Error> {
        self.handshake(cookie).await.map(|(socket, _)| socket)
    }

    async fn handshake(&self, cookie: Option<&str>) -> Result<(Socket, Response), Error> {
        let mut request = format!("ws://{}/api/events", self.addr)
            .into_client_request()
            .unwrap();
        if let Some(cookie) = cookie {
            request
                .headers_mut()
                .insert(header::COOKIE, cookie.parse().unwrap());
        }
        connect_async(request).await
    }

    /// Sign Sam in again, and answer the new session's cookie.
    async fn sign_in(&self) -> String {
        let credentials =
            serde_json::json!({ "username": "sam", "password": PASSWORD }).to_string();
        let signed_in = post(&self.app, "/api/session", &credentials).await;
        assert_eq!(signed_in.status(), StatusCode::OK);
        signed_in.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned()
    }

    /// Upload `bytes` as `name` with `cookie`, and answer the status and
    /// the body.
    async fn upload_as(&self, cookie: &str, name: &str, bytes: &[u8]) -> (StatusCode, Value) {
        let response = self
            .app
            .clone()
            .oneshot(upload_request(cookie, name, bytes))
            .await
            .unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    async fn upload(&self, name: &str, bytes: &[u8]) -> (StatusCode, Value) {
        self.upload_as(&self.cookie, name, bytes).await
    }

    /// The library's list, as `GET /api/assets` answers it.
    async fn list(&self) -> Vec<Value> {
        let request = Request::get("/api/assets")
            .header(header::COOKIE, &self.cookie)
            .body(Body::empty())
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let list: Value = serde_json::from_slice(&body).unwrap();
        list["assets"].as_array().unwrap().clone()
    }

    fn logged(&self) -> Vec<String> {
        self.lines.lock().unwrap().clone()
    }

    /// Wait, at most ten seconds, until `sql`, a boolean query, is true.
    async fn eventually(&self, sql: &str) {
        let mut conn = PgConnection::connect_with(&self.options).await.unwrap();
        let deadline = Instant::now() + SECONDS;
        loop {
            let done: bool = sqlx::query_scalar(AssertSqlSafe(sql.to_owned()))
                .fetch_one(&mut conn)
                .await
                .unwrap();
            if done {
                return;
            }
            assert!(Instant::now() < deadline, "never true: {sql}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

/// A multipart upload of `bytes` as `name`, signed in with `cookie`.
fn upload_request(cookie: &str, name: &str, bytes: &[u8]) -> Request<Body> {
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n\
         Content-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    Request::post("/api/assets")
        .header(header::COOKIE, cookie)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))
        .unwrap()
}

async fn execute(db: &TestDatabase, sql: &'static str) {
    let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
    sqlx::query(AssertSqlSafe(sql))
        .execute(&mut conn)
        .await
        .unwrap();
}

/// The refused upgrade's status and body.
fn refusal(result: Result<Socket, Error>) -> (StatusCode, String) {
    match result {
        Err(Error::Http(response)) => (
            response.status(),
            String::from_utf8(response.body().clone().unwrap_or_default()).unwrap(),
        ),
        Err(error) => panic!("not an HTTP refusal: {error}"),
        Ok(_) => panic!("the socket opened"),
    }
}

const UNAUTHENTICATED: &str = r#"{"error":"unauthenticated"}"#;

#[tokio::test]
async fn upgrade_with_a_session_opens_the_socket() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let (_, response) = served.handshake(Some(&served.cookie)).await.unwrap();
    assert_eq!(response.status(), StatusCode::SWITCHING_PROTOCOLS);
}

#[tokio::test]
async fn upgrade_from_the_same_origin_opens_the_socket() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let mut request = format!("ws://{}/api/events", served.addr)
        .into_client_request()
        .unwrap();
    let headers = request.headers_mut();
    headers.insert(header::HOST, "localhost:5000".parse().unwrap());
    headers.insert(header::ORIGIN, "http://localhost:5000".parse().unwrap());
    headers.insert(header::COOKIE, served.cookie.parse().unwrap());
    let (_, response) = connect_async(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::SWITCHING_PROTOCOLS);
}

#[tokio::test]
async fn upgrade_from_another_origin_is_forbidden() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let mut request = format!("ws://{}/api/events", served.addr)
        .into_client_request()
        .unwrap();
    let headers = request.headers_mut();
    headers.insert(header::HOST, "localhost:5000".parse().unwrap());
    headers.insert(header::ORIGIN, "http://evil.example".parse().unwrap());
    headers.insert(header::COOKIE, served.cookie.parse().unwrap());
    let (status, body) = refusal(connect_async(request).await.map(|(socket, _)| socket));
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body, r#"{"error":"forbidden"}"#);
}

#[tokio::test]
async fn upgrade_without_a_cookie_is_unauthenticated() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let (status, body) = refusal(served.open_with(None).await);
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body, UNAUTHENTICATED);
}

#[tokio::test]
async fn upgrade_with_a_revoked_session_is_unauthenticated() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    execute(&db, "DELETE FROM public.sessions").await;
    let (status, body) = refusal(served.open().await);
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body, UNAUTHENTICATED);
}

#[tokio::test]
async fn upgrade_missing_from_a_plain_get_is_a_client_error() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let mut conn = TcpStream::connect(served.addr).await.unwrap();
    let request = format!(
        "GET /api/events HTTP/1.1\r\nHost: {}\r\nCookie: {}\r\nConnection: close\r\n\r\n",
        served.addr, served.cookie
    );
    tokio::io::AsyncWriteExt::write_all(&mut conn, request.as_bytes())
        .await
        .unwrap();
    let mut response = String::new();
    tokio::io::AsyncReadExt::read_to_string(&mut conn, &mut response)
        .await
        .unwrap();
    let status: u16 = response.split(' ').nth(1).unwrap().parse().unwrap();
    assert!((400..500).contains(&status), "{response}");
}

/// The next frame, or `None` when the connection ends first. Fails the test
/// if nothing arrives within `within`.
async fn next(socket: &mut Socket, within: Duration) -> Option<Message> {
    tokio::time::timeout(within, socket.next())
        .await
        .expect("no frame arrived in time")
        .and_then(Result::ok)
}

fn heartbeat() -> Message {
    Message::text(r#"{"type":"heartbeat"}"#)
}

#[tokio::test]
async fn heartbeat_text_and_a_ping_arrive_each_period() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let mut socket = served.open().await.unwrap();
    for _ in 0..2 {
        assert_eq!(
            next(&mut socket, FAST.heartbeat * 2).await,
            Some(heartbeat())
        );
        assert!(matches!(
            next(&mut socket, FAST.heartbeat).await,
            Some(Message::Ping(_))
        ));
    }
}

#[tokio::test]
async fn heartbeat_is_the_only_answer_to_a_client_message() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let mut socket = served.open().await.unwrap();
    socket.send(Message::text("hello")).await.unwrap();
    assert_eq!(
        next(&mut socket, FAST.heartbeat * 2).await,
        Some(heartbeat())
    );
}

/// Read until the server's close frame, which must come within `within`,
/// and answer its code. The client's reply is sent on the next read, which
/// also sees the connection end.
async fn close_code(socket: &mut Socket, within: Duration) -> CloseCode {
    let code = tokio::time::timeout(within, async {
        loop {
            match socket.next().await.and_then(Result::ok) {
                Some(Message::Close(Some(frame))) => return frame.code,
                Some(Message::Close(None)) => panic!("a close frame with no code"),
                Some(_) => {}
                None => panic!("the connection ended without a close frame"),
            }
        }
    })
    .await
    .expect("no close frame arrived in time");
    assert_eq!(next(socket, Duration::from_secs(1)).await, None);
    code
}

const PROMPTLY: Duration = Duration::from_secs(1);

#[tokio::test]
async fn recheck_on_a_message_after_revocation_closes_with_1008() {
    let db = TestDatabase::new();
    let served = served(&db, SLOW).await;
    let mut socket = served.open().await.unwrap();
    execute(&db, "DELETE FROM public.sessions").await;
    socket.send(Message::text("anything")).await.unwrap();
    assert_eq!(close_code(&mut socket, PROMPTLY).await, CloseCode::Policy);
}

#[tokio::test]
async fn recheck_on_a_binary_message_after_revocation_closes_with_1008() {
    let db = TestDatabase::new();
    let served = served(&db, SLOW).await;
    let mut socket = served.open().await.unwrap();
    execute(&db, "DELETE FROM public.sessions").await;
    socket.send(Message::binary(vec![1, 2, 3])).await.unwrap();
    assert_eq!(close_code(&mut socket, PROMPTLY).await, CloseCode::Policy);
}

#[tokio::test]
async fn recheck_on_a_tick_after_revocation_closes_a_silent_client_with_1008() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let mut socket = served.open().await.unwrap();
    execute(&db, "DELETE FROM public.sessions").await;
    assert_eq!(
        close_code(&mut socket, FAST.heartbeat * 2).await,
        CloseCode::Policy
    );
}

#[tokio::test]
async fn recheck_after_expiry_closes_with_1008() {
    let db = TestDatabase::new();
    let served = served(&db, SLOW).await;
    let mut socket = served.open().await.unwrap();
    execute(
        &db,
        "UPDATE public.sessions SET expires_at = now() - interval '1 minute'",
    )
    .await;
    socket.send(Message::text("anything")).await.unwrap();
    assert_eq!(close_code(&mut socket, PROMPTLY).await, CloseCode::Policy);
}

#[tokio::test]
async fn recheck_after_access_recovery_closes_with_1008() {
    let db = TestDatabase::new();
    let served = served(&db, FAST).await;
    let mut socket = served.open().await.unwrap();
    served
        .database
        .reset_admin_password("another-horse-battery")
        .await
        .unwrap();
    assert_eq!(
        close_code(&mut socket, FAST.heartbeat * 2).await,
        CloseCode::Policy
    );
}

#[tokio::test]
async fn recheck_without_the_database_closes_with_1011() {
    let db = TestDatabase::new();
    let served = served(&db, SLOW).await;
    let mut socket = served.open().await.unwrap();
    served.database.close().await;
    socket.send(Message::text("anything")).await.unwrap();
    assert_eq!(close_code(&mut socket, PROMPTLY).await, CloseCode::Error);
}

#[tokio::test]
async fn recheck_of_a_live_session_keeps_the_socket() {
    let db = TestDatabase::new();
    let served = served(&db, SLOW).await;
    let mut socket = served.open().await.unwrap();
    socket.send(Message::text("anything")).await.unwrap();
    assert!(tokio::time::timeout(PROMPTLY, socket.next()).await.is_err());
}

#[tokio::test]
async fn recheck_is_not_a_use_of_the_session() {
    let db = TestDatabase::new();
    let served = served(&db, SLOW).await;
    let mut socket = served.open().await.unwrap();
    execute(
        &db,
        "UPDATE public.sessions SET last_used_at = now() - interval '2 days', \
         expires_at = now() - interval '2 days' + interval '30 days'",
    )
    .await;
    let expiry = "SELECT expires_at::text FROM public.sessions";
    let before = scalar(&db, expiry).await;
    socket.send(Message::text("anything")).await.unwrap();
    assert!(tokio::time::timeout(PROMPTLY, socket.next()).await.is_err());
    assert_eq!(scalar(&db, expiry).await, before);
}

async fn scalar(db: &TestDatabase, sql: &'static str) -> String {
    let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
    sqlx::query_scalar(AssertSqlSafe(sql))
        .fetch_one(&mut conn)
        .await
        .unwrap()
}

/// Whether the connection ends within `within`, reading every frame on the
/// way. Reading answers the server's pings.
async fn ends_within(socket: &mut Socket, within: Duration) -> bool {
    tokio::time::timeout(within, async {
        while let Some(Ok(_)) = socket.next().await {}
    })
    .await
    .is_ok()
}

#[tokio::test]
async fn silent_client_is_dropped_after_the_silence_window() {
    let db = TestDatabase::new();
    let served = served(&db, QUIET).await;
    let mut socket = served.open().await.unwrap();
    // Not reading means the client answers no ping.
    tokio::time::sleep(QUIET.silence + QUIET.heartbeat).await;
    assert!(ends_within(&mut socket, QUIET.silence).await);
}

#[tokio::test]
async fn silent_client_that_answers_pings_stays_open() {
    let db = TestDatabase::new();
    let served = served(&db, QUIET).await;
    let mut socket = served.open().await.unwrap();
    assert!(!ends_within(&mut socket, QUIET.silence * 3).await);
}

#[tokio::test]
async fn closing_by_the_client_gets_the_server_reply() {
    let db = TestDatabase::new();
    let served = served(&db, SLOW).await;
    let mut socket = served.open().await.unwrap();
    socket.close(None).await.unwrap();
    assert!(matches!(
        next(&mut socket, PROMPTLY).await,
        Some(Message::Close(_))
    ));
}

#[tokio::test]
async fn oversized_client_message_ends_the_connection() {
    let db = TestDatabase::new();
    let served = served(&db, SLOW).await;
    let mut socket = served.open().await.unwrap();
    socket
        .send(Message::text("x".repeat(64 * 1024)))
        .await
        .unwrap();
    assert!(ends_within(&mut socket, PROMPTLY).await);
}

#[tokio::test]
async fn recheck_that_stalls_past_the_silence_window_closes_with_1011() {
    let db = TestDatabase::new();
    let served = served(&db, QUIET).await;
    let mut socket = served.open().await.unwrap();
    let mut locker = PgConnection::connect_with(&db.options).await.unwrap();
    let mut held = locker.begin().await.unwrap();
    sqlx::query("LOCK TABLE public.sessions IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .unwrap();
    assert_eq!(
        close_code(&mut socket, QUIET.silence * 2).await,
        CloseCode::Error
    );
    held.rollback().await.unwrap();
}

/// An Asset notice whose text is `text`.
fn notice(text: &str) -> Notice {
    Notice::Asset(text.into())
}

/// Whether `message` is an Asset message.
fn is_asset(message: &Message) -> bool {
    match message {
        Message::Text(text) => {
            serde_json::from_str::<Value>(text).is_ok_and(|value| value["type"] == "asset")
        }
        _ => false,
    }
}

/// How a connection's frames ended.
#[derive(Debug, PartialEq)]
enum Ending {
    /// The server's close frame, with its code.
    Closed(CloseCode),
    /// The end of the connection, with no close frame before it.
    Dropped,
}

/// Every frame up to and including the end of the connection, which must
/// come within `within`, and how it ended. Unlike [`close_code`], it keeps
/// the text frames.
async fn frames_to_end(socket: &mut Socket, within: Duration) -> (Vec<Message>, Ending) {
    tokio::time::timeout(within, async {
        let mut frames = Vec::new();
        loop {
            match socket.next().await {
                Some(Ok(Message::Close(Some(frame)))) => {
                    return (frames, Ending::Closed(frame.code))
                }
                Some(Ok(Message::Close(None))) => panic!("a close frame with no code"),
                Some(Ok(frame)) => frames.push(frame),
                Some(Err(_)) | None => return (frames, Ending::Dropped),
            }
        }
    })
    .await
    .expect("the connection did not end in time")
}

mod asset_messages {
    use super::*;

    /// instance-access "A message sent at once after the 101".
    #[tokio::test]
    async fn a_message_sent_at_once_after_the_101_reaches_the_client() {
        let db = TestDatabase::new();
        let gate = Arc::new(Semaphore::new(0));
        let served = gated(&db, SLOW, &gate).await;
        let mut socket = served.open().await.unwrap();
        // The client has the 101; the socket's task waits at the gate.
        served.library.announcer().send(notice("first"));
        gate.add_permits(1);
        assert_eq!(
            next(&mut socket, PROMPTLY).await,
            Some(Message::text("first"))
        );
    }

    /// instance-access "A socket that falls behind".
    #[tokio::test]
    async fn a_socket_that_falls_behind_closes_with_1011_and_the_other_stays() {
        let db = TestDatabase::new();
        let gate = Arc::new(Semaphore::new(0));
        let served = gated(&db, SLOW, &gate).await;
        let announcer = served.library.announcer();
        let mut b = served.open().await.unwrap();
        gate.add_permits(1);
        announcer.send(notice("probe"));
        assert_eq!(next(&mut b, PROMPTLY).await, Some(Message::text("probe")));
        // A is subscribed, and its task waits at the gate.
        let mut a = served.open().await.unwrap();
        for n in 0..300 {
            let text = format!("notice {n}");
            announcer.send(notice(&text));
            assert_eq!(next(&mut b, PROMPTLY).await, Some(Message::text(text)));
        }
        gate.add_permits(1);
        assert_eq!(close_code(&mut a, PROMPTLY).await, CloseCode::Error);
        announcer.send(notice("after"));
        assert_eq!(next(&mut b, PROMPTLY).await, Some(Message::text("after")));
    }

    /// instance-access "An idle library sends only heartbeats".
    #[tokio::test]
    async fn an_idle_library_sends_only_heartbeats() {
        let db = TestDatabase::new();
        let served = served(&db, FAST).await;
        let mut socket = served.open().await.unwrap();
        let mut texts = 0;
        let until = Instant::now() + FAST.heartbeat * 5;
        while let Ok(frame) = tokio::time::timeout_at(until, socket.next()).await {
            match frame.unwrap().unwrap() {
                Message::Text(text) => {
                    assert_eq!(text.as_str(), r#"{"type":"heartbeat"}"#);
                    texts += 1;
                }
                Message::Binary(_) => panic!("a binary message"),
                _ => {}
            }
        }
        assert!(texts >= 3, "{texts} heartbeats");
    }

    /// Send 64 notices of 1 MiB each, so the connection cannot carry them
    /// all and a send waits.
    fn flood(served: &Served) {
        let announcer = served.library.announcer();
        let big = format!(r#"{{"type":"asset","asset":"{}"}}"#, "x".repeat(1 << 20));
        for _ in 0..64 {
            announcer.send(notice(&big));
        }
    }

    /// The client then reads Asset messages and the end of the connection,
    /// with no close frame.
    async fn assert_dropped_after_messages(socket: &mut Socket) {
        let (frames, ending) = frames_to_end(socket, SECONDS).await;
        assert_eq!(ending, Ending::Dropped);
        assert!(frames.iter().any(is_asset), "no Asset message");
        assert!(frames.len() < 64, "every notice arrived");
    }

    /// instance-access "A client that reads nothing".
    #[tokio::test]
    async fn a_client_that_reads_nothing_is_dropped_at_the_next_check() {
        let db = TestDatabase::new();
        let served = served(&db, BUSY).await;
        let mut socket = served.open().await.unwrap();
        let opened = Instant::now();
        flood(&served);
        tokio::time::sleep_until(opened + BUSY.heartbeat + PROMPTLY).await;
        assert_dropped_after_messages(&mut socket).await;
    }

    /// instance-access "Revocation while a send waits".
    #[tokio::test]
    async fn revocation_while_a_send_waits_ends_the_connection() {
        let db = TestDatabase::new();
        let served = served(&db, BUSY).await;
        let mut socket = served.open().await.unwrap();
        let opened = Instant::now();
        flood(&served);
        tokio::time::sleep(PROMPTLY).await;
        execute(&db, "DELETE FROM public.sessions").await;
        tokio::time::sleep_until(opened + BUSY.heartbeat + PROMPTLY).await;
        assert_dropped_after_messages(&mut socket).await;
    }

    /// Hold `LOCK TABLE public.sessions IN ACCESS EXCLUSIVE MODE` in another
    /// transaction until the connection drops.
    async fn lock_sessions(db: &TestDatabase) -> PgConnection {
        let mut locker = PgConnection::connect_with(&db.options).await.unwrap();
        sqlx::raw_sql("BEGIN; LOCK TABLE public.sessions IN ACCESS EXCLUSIVE MODE")
            .execute(&mut locker)
            .await
            .unwrap();
        locker
    }

    /// instance-access "A session check that stalls".
    #[tokio::test]
    async fn a_session_check_that_stalls_before_a_message_closes_with_1011() {
        let db = TestDatabase::new();
        let served = served(&db, STALL).await;
        let mut socket = served.open().await.unwrap();
        let _locker = lock_sessions(&db).await;
        served.library.announcer().send(notice("held"));
        let (frames, ending) = frames_to_end(&mut socket, Duration::from_secs(3)).await;
        assert_eq!(ending, Ending::Closed(CloseCode::Error));
        assert!(!frames.iter().any(|frame| frame == &Message::text("held")));
    }

    /// instance-access "Revocation while PostgreSQL stalls".
    #[tokio::test]
    async fn revocation_while_postgresql_stalls_closes_with_1011_after_the_tick() {
        let db = TestDatabase::new();
        let served = served(&db, STALL).await;
        let mut socket = served.open().await.unwrap();
        let opened = Instant::now();
        execute(&db, "DELETE FROM public.sessions").await;
        let _locker = lock_sessions(&db).await;
        let within = (opened + STALL.heartbeat + Duration::from_secs(2)) - Instant::now();
        let (_, ending) = frames_to_end(&mut socket, within).await;
        assert_eq!(ending, Ending::Closed(CloseCode::Error));
    }
}
