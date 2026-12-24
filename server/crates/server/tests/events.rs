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
    announce::{Notice, READ_LIMIT},
    app_with_library,
    config::AllowedOrigins,
    preview::{WorkerCommand, WorkerRunner},
    processing, with_trusted_proxies, EventTiming, Library, Log, Tuning,
};
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use std::{
    net::SocketAddr,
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

mod common;
use common::Dir;
#[path = "../../core/src/database/test_support.rs"]
mod test_support;
#[path = "../../packs/image/tests/common/tiff.rs"]
mod tiff;
use test_support::TestDatabase;

const PASSWORD: &str = "correct-horse-battery";
const SECONDS: Duration = Duration::from_secs(10);
const PNG: &[u8] = include_bytes!("fixtures/nebula.png");
/// The astro pack's sample frame.
const FRAME: &[u8] = include_bytes!("../../packs/astro/tests/fixtures/mono-16-8x8.fits");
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

/// A served instance with no managed storage whose reading task allows
/// `read_limit` for each Asset read.
async fn reading(db: &TestDatabase, timing: EventTiming, read_limit: Duration) -> Served {
    serve_with(db, timing, read_limit, None, None, |library| library).await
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
    serve_with(db, timing, READ_LIMIT, gate, storage, change).await
}

async fn serve_with(
    db: &TestDatabase,
    timing: EventTiming,
    read_limit: Duration,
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
                announce_read: read_limit,
                ..Tuning::default()
            },
            library.clone(),
        ),
        Default::default(),
    );
    let credentials = serde_json::json!({ "username": "sam", "password": PASSWORD }).to_string();
    // A second server over the same database finds the instance claimed.
    let claimed = post(&app, "/api/claim", &credentials).await;
    assert!(!claimed.status().is_server_error(), "{}", claimed.status());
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

    /// Wait, at most a minute, until no goal is `pending` and the worker
    /// holds no goal, so the test ends with no preview in flight.
    async fn settle(&self) {
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut conn = PgConnection::connect_with(&self.options).await.unwrap();
        loop {
            let pending: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM public.processing_goals WHERE state = 'pending'",
            )
            .fetch_one(&mut conn)
            .await
            .unwrap();
            if pending == 0 && !self.library.holds_goal() {
                return;
            }
            assert!(Instant::now() < deadline, "the goals never settled");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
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
    sqlx::raw_sql(AssertSqlSafe(sql))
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

    /// Hold `LOCK TABLE <table> IN ACCESS EXCLUSIVE MODE` in another
    /// transaction until the connection drops.
    async fn lock(db: &TestDatabase, table: &str) -> PgConnection {
        let mut locker = PgConnection::connect_with(&db.options).await.unwrap();
        sqlx::raw_sql(AssertSqlSafe(format!(
            "BEGIN; LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"
        )))
        .execute(&mut locker)
        .await
        .unwrap();
        locker
    }

    /// Hold `LOCK TABLE public.sessions IN ACCESS EXCLUSIVE MODE` in another
    /// transaction until the connection drops.
    async fn lock_sessions(db: &TestDatabase) -> PgConnection {
        lock(db, "public.sessions").await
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

    /// How many lock requests on `table`, such as `public.assets`, wait now.
    async fn waiting_on(db: &TestDatabase, table: &str) -> i64 {
        let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
        sqlx::query_scalar(
            "SELECT count(*) FROM pg_locks WHERE relation = $1::regclass AND NOT granted",
        )
        .bind(table)
        .fetch_one(&mut conn)
        .await
        .unwrap()
    }

    /// Wait, at most ten seconds, until `count` lock requests on `table`
    /// wait.
    async fn until_waiting_on(db: &TestDatabase, table: &str, count: i64) {
        let deadline = Instant::now() + SECONDS;
        while waiting_on(db, table).await < count {
            assert!(
                Instant::now() < deadline,
                "no lock request waits on {table}"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Wait, at most ten seconds, until `count` lock requests on
    /// `public.sessions` wait.
    async fn until_waiting(db: &TestDatabase, count: i64) {
        until_waiting_on(db, "public.sessions", count).await;
    }

    /// instance-access "The open socket closes when its session is gone":
    /// the close is held to the heartbeat tick plus the check limit, even
    /// when a check before an Asset message runs past the tick.
    #[tokio::test]
    async fn a_check_past_the_tick_does_not_delay_the_heartbeat_check() {
        // A heartbeat of 4 seconds and a check limit of 3 seconds.
        const LATE: EventTiming = EventTiming {
            heartbeat: Duration::from_secs(4),
            silence: Duration::from_secs(60),
            check: Duration::from_secs(3),
        };
        let db = TestDatabase::new();
        let served = served(&db, LATE).await;
        let mut socket = served.open().await.unwrap();
        let opened = Instant::now();
        // The order of the two session checks comes from the operational
        // pool, which holds five connections and hands them out first come,
        // first served. PostgreSQL's lock queue cannot give it: a waiting
        // statement whose cached plan goes stale lets its lock go and asks
        // again, behind whoever came later.
        //
        // Four reads of the library wait behind a lock on public.assets and
        // hold four of the five connections until the test ends.
        let _assets = lock(&db, "public.assets").await;
        let mut reads: Vec<_> = (0..4).map(|_| read_assets(&served)).collect();
        until_waiting_on(&db, "public.assets", 4).await;
        // The check before the Asset message takes the fifth connection. It
        // starts a second before the tick and waits behind the lock on
        // public.sessions.
        tokio::time::sleep_until(opened + Duration::from_secs(3)).await;
        let mut sessions = lock_sessions(&db).await;
        served.library.announcer().send(notice("held"));
        until_waiting(&db, 1).await;
        // A fifth read queues for a connection. The heartbeat's check, which
        // starts only once the check before the message ends, queues behind
        // it.
        reads.push(read_assets(&served));
        // The check before the message ends past the tick, which was due 4
        // seconds after the open, and finds the session alive. Its
        // connection goes to the fifth read, which waits on public.assets,
        // so the heartbeat's check waits for a connection until its limit.
        tokio::time::sleep_until(opened + Duration::from_millis(5500)).await;
        sqlx::raw_sql("ROLLBACK")
            .execute(&mut sessions)
            .await
            .unwrap();
        let (frames, ending) = frames_to_end(&mut socket, Duration::from_secs(5)).await;
        let ended = Instant::now();
        assert!(
            frames.contains(&Message::text("held")),
            "{frames:?} {ending:?}"
        );
        assert_eq!(ending, Ending::Closed(CloseCode::Error));
        // Due at 4 seconds, held to 3 more: the close starts by 7 seconds,
        // not 3 seconds after the earlier check ended, at 8.5.
        assert!(
            ended < opened + Duration::from_millis(7800),
            "closed {:?} after the open",
            ended - opened
        );
        for read in reads {
            read.abort();
        }
    }

    /// Read the library through the server's operational pool, in a task of
    /// its own.
    fn read_assets(served: &Served) -> tokio::task::JoinHandle<()> {
        let database = served.database.clone();
        tokio::spawn(async move {
            let _ = database.assets("preview").await;
        })
    }
}

/// A test Operator's runs, each held until the test releases it. Goals run
/// one at a time, so the n-th release ends the n-th run.
#[derive(Clone, Default)]
struct Hold {
    started: Arc<AtomicUsize>,
    released: Arc<AtomicUsize>,
}

impl Hold {
    /// Wait, at most ten seconds, until `runs` runs have started.
    async fn started(&self, runs: usize) {
        let deadline = Instant::now() + SECONDS;
        while self.started.load(Ordering::SeqCst) < runs {
            assert!(Instant::now() < deadline, "the run never started");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Let the next held run end.
    fn release(&self) {
        self.released.fetch_add(1, Ordering::SeqCst);
    }

    /// Run the held Operator first, then the production ones.
    fn first(&self) -> impl FnOnce(Library) -> Library {
        let hold = self.clone();
        move |library| {
            let mut registry = Registry::new();
            registry
                .register_pack(&ImagePack::new(library.previews()))
                .unwrap();
            registry.register_pack(&HoldPack(hold)).unwrap();
            library.with_registry(registry).with_goal_operators(vec![
                HELD.to_owned(),
                FILE_SIZE.to_owned(),
                READ_HEADER.to_owned(),
                MAKE_PREVIEW.to_owned(),
            ])
        }
    }
}

const HELD: &str = "test.hold";

/// A pack `test` with one Operator, which waits for its release and then
/// proposes the version's size as `test.size`.
struct HoldPack(Hold);
impl Pack for HoldPack {
    fn id(&self) -> &str {
        "test"
    }
    fn register(&self, registry: &mut Registry) {
        registry.declare_facet(FacetSchema {
            name: "test.size".into(),
            label: "Size".into(),
            value_type: FacetType::Count,
            unit: "bytes".into(),
            version: 1,
            scope: FacetScope::AssetVersion,
        });
        registry.register_operator(Box::new(Held(self.0.clone())));
    }
}

struct Held(Hold);
impl Operator for Held {
    fn id(&self) -> &str {
        HELD
    }
    fn version(&self) -> &str {
        "1"
    }
    fn writes(&self) -> &[&str] {
        &["test.size"]
    }
    fn accepts(&self) -> &[&str] {
        &["image/png", "image/jpeg", "image/tiff"]
    }
    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        let run = self.0.started.fetch_add(1, Ordering::SeqCst) + 1;
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while self.0.released.load(Ordering::SeqCst) < run && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let size = context.candidate_size() as i64;
        context
            .propose_facet("test.size", FacetValue::Integer(size))
            .map_err(|_| OperatorError::Failed("proposal".into()))
    }
}

/// The Asset messages a socket receives, kept in arrival order.
struct Feed {
    socket: Socket,
    seen: Vec<Value>,
}

impl Feed {
    async fn open(served: &Served) -> Self {
        Self {
            socket: served.open().await.unwrap(),
            seen: Vec::new(),
        }
    }

    /// Read until an Asset message whose `asset` matches `wanted` arrives,
    /// which must happen within `within`, and answer its `asset`.
    async fn until(&mut self, within: Duration, wanted: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + within;
        loop {
            let asset = tokio::time::timeout_at(deadline, self.next_asset())
                .await
                .unwrap_or_else(|_| panic!("no such Asset message in time; seen {:?}", self.seen));
            if wanted(&asset) {
                return asset;
            }
        }
    }

    /// Read for `within`, and answer the `asset` of each Asset message that
    /// arrives meanwhile.
    async fn during(&mut self, within: Duration) -> Vec<Value> {
        let deadline = Instant::now() + within;
        let mut arrived = Vec::new();
        while let Ok(asset) = tokio::time::timeout_at(deadline, self.next_asset()).await {
            arrived.push(asset);
        }
        arrived
    }

    /// The `asset` of the next Asset message, skipping heartbeats.
    async fn next_asset(&mut self) -> Value {
        loop {
            match self.socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    let message: Value = serde_json::from_str(&text).unwrap();
                    if message["type"] == "asset" {
                        self.seen.push(message["asset"].clone());
                        return message["asset"].clone();
                    }
                    assert_eq!(message["type"], "heartbeat", "{message}");
                }
                Some(Ok(Message::Binary(_))) => panic!("a binary message"),
                Some(Ok(_)) => {}
                other => panic!("the socket ended: {other:?}"),
            }
        }
    }

    /// The Asset messages received so far for the Asset named `name`.
    fn of(&self, name: &str) -> Vec<Value> {
        self.seen
            .iter()
            .filter(|asset| asset["name"] == name)
            .cloned()
            .collect()
    }
}

/// Matches the `asset` of a message for `name` in the state `processing`.
fn state_of(name: &'static str, processing: &'static str) -> impl Fn(&Value) -> bool {
    move |asset| asset["name"] == name && asset["processing"] == processing
}

/// The fields of a list entry, in order.
const ENTRY_FIELDS: [&str; 8] = [
    "current_version_id",
    "id",
    "kind",
    "media_type",
    "name",
    "original_url",
    "preview_url",
    "processing",
];

/// asset-library "A new original is announced on the events socket".
mod upload_messages {
    use super::*;

    /// asset-library "A first upload" and "A message holds the list's
    /// fields".
    #[tokio::test]
    async fn a_first_upload_sends_its_entry() {
        let db = TestDatabase::new();
        let served = stored(&db, SLOW, |library| library).await;
        let mut feed = Feed::open(&served).await;
        let (status, body) = served.upload("nebula.png", PNG).await;
        assert_eq!(status, StatusCode::CREATED);
        let asset = feed.until(SECONDS, |_| true).await;
        let mut fields: Vec<&str> = asset
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        fields.sort_unstable();
        assert_eq!(fields, ENTRY_FIELDS);
        assert_eq!(asset["name"], "nebula.png");
        assert_eq!(asset["media_type"], "image/png");
        assert_eq!(asset["id"], body["asset"]["id"]);
        served.settle().await;
    }

    /// asset-library "A frame's message".
    #[tokio::test]
    async fn a_frames_upload_sends_its_media_type() {
        let db = TestDatabase::new();
        let served = stored(&db, SLOW, |library| library).await;
        let mut feed = Feed::open(&served).await;
        let (status, _) = served.upload("m42.fits", FRAME).await;
        assert_eq!(status, StatusCode::CREATED);
        let asset = feed.until(SECONDS, |_| true).await;
        assert_eq!(asset["name"], "m42.fits");
        assert_eq!(asset["media_type"], "image/fits");
        served.settle().await;
    }

    /// asset-library "Two sockets get the same message".
    #[tokio::test]
    async fn two_sockets_get_the_same_message() {
        let db = TestDatabase::new();
        let served = stored(&db, SLOW, |library| library).await;
        let mut first = Feed::open(&served).await;
        let mut second = Feed::open(&served).await;
        let (status, _) = served.upload("nebula.png", PNG).await;
        assert_eq!(status, StatusCode::CREATED);
        for feed in [&mut first, &mut second] {
            let asset = feed.until(SECONDS, |_| true).await;
            assert_eq!(asset["name"], "nebula.png");
        }
        served.settle().await;
    }

    /// asset-library "A refused upload".
    #[tokio::test]
    async fn a_refused_upload_sends_nothing() {
        let db = TestDatabase::new();
        let served = stored(&db, SLOW, |library| library).await;
        let mut feed = Feed::open(&served).await;
        let (status, _) = served.upload("notes.txt", b"just some text").await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(
            feed.during(Duration::from_secs(2)).await,
            Vec::<Value>::new()
        );
    }

    /// asset-library "The client that uploads goes away".
    #[tokio::test]
    async fn an_upload_whose_client_goes_away_still_sends_its_message() {
        let db = TestDatabase::new();
        let hold = Hold::default();
        let served = stored(&db, SLOW, hold.first()).await;
        let mut feed = Feed::open(&served).await;
        let (status, _) = served.upload("m31.jpg", JPEG).await;
        assert_eq!(status, StatusCode::CREATED);
        hold.started(1).await;
        let mut locker = PgConnection::connect_with(&db.options).await.unwrap();
        sqlx::raw_sql("BEGIN; LOCK TABLE public.assets IN SHARE MODE")
            .execute(&mut locker)
            .await
            .unwrap();
        let request = upload_request(&served.cookie, "nebula.png", PNG);
        let app = served.app.clone();
        let upload = tokio::spawn(async move { app.oneshot(request).await.unwrap() });
        served
            .eventually(
                "SELECT count(*) > 0 FROM pg_locks \
                 WHERE relation = 'public.assets'::regclass \
                 AND mode = 'RowExclusiveLock' AND NOT granted",
            )
            .await;
        upload.abort();
        assert!(upload.await.unwrap_err().is_cancelled());
        sqlx::raw_sql("ROLLBACK")
            .execute(&mut locker)
            .await
            .unwrap();
        feed.until(Duration::from_secs(5), state_of("nebula.png", "pending"))
            .await;
        hold.release();
        hold.release();
        served.settle().await;
    }

    /// instance-access "A revoked session gets no Asset message".
    #[tokio::test]
    async fn a_revoked_session_gets_no_asset_message() {
        let db = TestDatabase::new();
        let served = stored(&db, STILL, |library| library).await;
        let mut socket = served.open().await.unwrap();
        execute(&db, "DELETE FROM public.sessions").await;
        let nova = served.sign_in().await;
        let (status, _) = served.upload_as(&nova, "nebula.png", PNG).await;
        assert_eq!(status, StatusCode::CREATED);
        let (frames, ending) = frames_to_end(&mut socket, SECONDS).await;
        assert_eq!(ending, Ending::Closed(CloseCode::Policy));
        assert!(!frames.iter().any(is_asset), "{frames:?}");
        served.settle().await;
    }
}

/// An RGB TIFF of 64 by 48, whose preview run succeeds.
fn rgb_tiff() -> Vec<u8> {
    tiff::Tiff::classic(vec![tiff::Image::rgb8(64, 48, |x, y| {
        [(x * 4) as u8, (y * 5) as u8, 60]
    })])
    .bytes()
}

/// An 8-bit CMYK TIFF of 64 by 48, whose preview run fails.
fn cmyk_tiff() -> Vec<u8> {
    tiff::Tiff::classic(vec![tiff::Image::chunky(
        64,
        48,
        8,
        4,
        5,
        vec![9; 64 * 48 * 4],
    )])
    .bytes()
}

/// How long a test waits for a goal that makes a preview.
const PREVIEWED: Duration = Duration::from_secs(30);

/// The preview address of the Asset whose message is `asset`.
fn preview_of(asset: &Value) -> Value {
    Value::from(format!(
        "/api/assets/{}/preview",
        asset["id"].as_str().unwrap()
    ))
}

/// processing-goals "The worker announces each state it sets", and the
/// asset-library scenarios that wait for the worker's messages.
mod worker_messages {
    use super::*;

    /// processing-goals "Running, then done".
    #[tokio::test]
    async fn the_worker_announces_running_then_done() {
        let db = TestDatabase::new();
        let hold = Hold::default();
        let served = stored(&db, SLOW, hold.first()).await;
        let mut feed = Feed::open(&served).await;
        assert_eq!(served.upload("m31.jpg", JPEG).await.0, StatusCode::CREATED);
        hold.started(1).await;
        assert_eq!(
            served.upload("nebula.png", PNG).await.0,
            StatusCode::CREATED
        );
        feed.until(SECONDS, state_of("nebula.png", "pending")).await;
        hold.release();
        // The worker is still held on `nebula.png`, so this can only be the
        // claim's message.
        feed.until(SECONDS, state_of("nebula.png", "running")).await;
        hold.release();
        feed.until(PREVIEWED, state_of("nebula.png", "satisfied"))
            .await;
        feed.during(PROMPTLY).await;
        let messages = feed.of("nebula.png");
        let first_done = messages
            .iter()
            .position(|asset| asset["processing"] == "satisfied")
            .unwrap();
        assert!(
            messages[first_done..]
                .iter()
                .all(|asset| asset["processing"] == "satisfied"),
            "{messages:?}"
        );
        served.settle().await;
    }

    /// processing-goals "The final state cannot be recorded".
    #[tokio::test]
    async fn a_final_state_that_cannot_be_recorded_announces_running_with_the_preview() {
        let db = TestDatabase::new();
        let hold = Hold::default();
        let served = stored(&db, SLOW, hold.first()).await;
        execute(
            &db,
            "CREATE FUNCTION public.refuse_goal() RETURNS trigger LANGUAGE plpgsql \
             AS $$ BEGIN IF NEW.state <> 'running' THEN RAISE EXCEPTION 'refused'; END IF; \
             RETURN NEW; END $$; \
             CREATE TRIGGER refuse_goal BEFORE UPDATE ON public.processing_goals \
             FOR EACH ROW EXECUTE FUNCTION public.refuse_goal();",
        )
        .await;
        let mut feed = Feed::open(&served).await;
        assert_eq!(served.upload("m31.jpg", JPEG).await.0, StatusCode::CREATED);
        hold.started(1).await;
        assert_eq!(
            served.upload("m42.tif", &rgb_tiff()).await.0,
            StatusCode::CREATED
        );
        feed.until(SECONDS, state_of("m42.tif", "pending")).await;
        hold.release();
        let running = feed.until(SECONDS, state_of("m42.tif", "running")).await;
        assert_eq!(running["preview_url"], Value::Null);
        hold.release();
        // Only the request after the goal's task returns can show the
        // preview its run committed.
        let last = feed
            .until(PREVIEWED, |asset| {
                asset["name"] == "m42.tif" && !asset["preview_url"].is_null()
            })
            .await;
        feed.during(PROMPTLY).await;
        assert_eq!(feed.of("m42.tif").last(), Some(&last));
        assert_eq!(last["processing"], "running");
        assert_eq!(last["preview_url"], preview_of(&last));
        served.settle().await;
    }

    /// processing-goals "A goal that needs attention".
    #[tokio::test]
    async fn a_goal_that_needs_attention_is_announced() {
        let db = TestDatabase::new();
        let served = stored(&db, SLOW, |library| library).await;
        let mut feed = Feed::open(&served).await;
        assert_eq!(
            served.upload("cmyk.tif", &cmyk_tiff()).await.0,
            StatusCode::CREATED
        );
        feed.until(PREVIEWED, state_of("cmyk.tif", "needs_attention"))
            .await;
        feed.during(PROMPTLY).await;
        let last = feed.of("cmyk.tif").pop().unwrap();
        assert_eq!(last["processing"], "needs_attention");
        assert_eq!(last["preview_url"], Value::Null);
        served.settle().await;
    }

    /// processing-goals "The preview arrives with the final state", and
    /// asset-library "No message names a preview".
    #[tokio::test]
    async fn the_preview_arrives_with_the_final_state_and_no_message_names_it() {
        let db = TestDatabase::new();
        let served = stored(&db, SLOW, |library| library).await;
        let mut feed = Feed::open(&served).await;
        let (status, body) = served.upload("m42.tif", &rgb_tiff()).await;
        assert_eq!(status, StatusCode::CREATED);
        feed.until(PREVIEWED, state_of("m42.tif", "satisfied"))
            .await;
        feed.during(PROMPTLY).await;
        let last = feed.seen.last().unwrap();
        assert_eq!(last["processing"], "satisfied");
        assert_eq!(last["preview_url"], preview_of(last));
        assert!(
            feed.seen
                .iter()
                .all(|asset| asset["id"] == body["asset"]["id"]),
            "{:?}",
            feed.seen
        );
        served.settle().await;
    }

    /// asset-library "The last message matches the list".
    #[tokio::test]
    async fn the_last_message_matches_the_list() {
        let db = TestDatabase::new();
        let served = stored(&db, SLOW, |library| library).await;
        let mut feed = Feed::open(&served).await;
        assert_eq!(
            served.upload("nebula.png", PNG).await.0,
            StatusCode::CREATED
        );
        feed.until(Duration::from_secs(5), state_of("nebula.png", "satisfied"))
            .await;
        feed.during(PROMPTLY).await;
        let listed = served.list().await;
        let entry = listed
            .iter()
            .find(|asset| asset["name"] == "nebula.png")
            .unwrap();
        assert_eq!(feed.of("nebula.png").last(), Some(entry));
        assert_eq!(entry["processing"], "satisfied");
        assert_eq!(entry["preview_url"], preview_of(entry));
        served.settle().await;
    }

    /// asset-library "A repeat upload".
    #[tokio::test]
    async fn a_repeat_upload_sends_nothing() {
        let db = TestDatabase::new();
        let hold = Hold::default();
        let served = stored(&db, SLOW, hold.first()).await;
        let mut feed = Feed::open(&served).await;
        assert_eq!(served.upload("m31.jpg", JPEG).await.0, StatusCode::CREATED);
        hold.started(1).await;
        assert_eq!(
            served.upload("nebula.png", PNG).await.0,
            StatusCode::CREATED
        );
        feed.until(SECONDS, state_of("nebula.png", "pending")).await;
        hold.release();
        feed.until(SECONDS, state_of("nebula.png", "running")).await;
        hold.release();
        feed.until(PREVIEWED, state_of("nebula.png", "satisfied"))
            .await;
        served.settle().await;
        assert_eq!(
            served.upload("nebula.png", PNG).await.0,
            StatusCode::CONFLICT
        );
        assert_eq!(
            feed.during(Duration::from_secs(2)).await,
            Vec::<Value>::new()
        );
    }

    /// processing-goals "A start sends nothing".
    #[tokio::test]
    async fn a_start_sends_nothing() {
        let db = TestDatabase::new();
        let before = stored(&db, SLOW, |library| library).await;
        // With the worker stopped, the upload's goal stays `pending`.
        before.library.stop_worker();
        assert_eq!(
            before.upload("nebula.png", PNG).await.0,
            StatusCode::CREATED
        );
        // Subscribed before recovery runs, so a notice the start sends
        // before any socket opens is still seen.
        let mut notices = None;
        let served = serve(&db, FAST, None, None, |library| {
            notices = Some(library.announcer().subscribe());
            library
        })
        .await;
        let mut notices = notices.unwrap();
        served
            .eventually("SELECT state = 'blocked' FROM public.processing_goals")
            .await;
        let mut socket = served.open().await.unwrap();
        let mut texts = 0;
        let until = Instant::now() + FAST.heartbeat * 5;
        while let Ok(frame) = tokio::time::timeout_at(until, socket.next()).await {
            if let Message::Text(text) = frame.unwrap().unwrap() {
                assert_eq!(text.as_str(), r#"{"type":"heartbeat"}"#);
                texts += 1;
            }
        }
        assert!(texts >= 3, "{texts} heartbeats");
        assert_eq!(
            notices.try_recv(),
            Err(tokio::sync::broadcast::error::TryRecvError::Empty)
        );
    }
}

/// instance-access "A socket that misses an Asset message closes with 1011".
mod lost_messages {
    use super::*;

    /// instance-access "The entry cannot be read".
    #[tokio::test]
    async fn lost_closes_every_socket_with_1011() {
        let db = TestDatabase::new();
        let served = served(&db, SLOW).await;
        let mut first = served.open().await.unwrap();
        let mut second = served.open().await.unwrap();
        served.library.announcer().send(Notice::Lost);
        for socket in [&mut first, &mut second] {
            assert_eq!(close_code(socket, PROMPTLY).await, CloseCode::Error);
        }
    }

    /// instance-access "A read that does not finish".
    #[tokio::test]
    async fn a_read_that_does_not_finish_closes_every_socket_with_1011() {
        let db = TestDatabase::new();
        let read_limit = Duration::from_secs(1);
        let served = reading(&db, SLOW, read_limit).await;
        let mut first = served.open().await.unwrap();
        let mut second = served.open().await.unwrap();
        let mut locker = PgConnection::connect_with(&db.options).await.unwrap();
        sqlx::raw_sql("BEGIN; LOCK TABLE public.assets IN ACCESS EXCLUSIVE MODE")
            .execute(&mut locker)
            .await
            .unwrap();
        let announcer = served.library.announcer();
        let (one, two) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        let asked = Instant::now();
        announcer.request("processed", one);
        announcer.request("processed", two);
        assert!(asked.elapsed() < Duration::from_millis(100));
        for socket in [&mut first, &mut second] {
            let within = (asked + read_limit + PROMPTLY).saturating_duration_since(Instant::now());
            let (_, ending) = frames_to_end(socket, within).await;
            assert_eq!(ending, Ending::Closed(CloseCode::Error));
        }
        let logged: Vec<String> = served
            .logged()
            .into_iter()
            .filter(|line| line.starts_with("the Asset message for asset "))
            .collect();
        assert_eq!(logged.len(), 1, "{logged:?}");
        assert!(logged[0].contains(&one.to_string()), "{}", logged[0]);
    }
}
