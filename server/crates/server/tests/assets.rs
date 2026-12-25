//! The Asset routes, in process, against a fresh database and a fresh paired
//! storage folder per test, with the production Registry.
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    response::Response,
    Router,
};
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
use sidereal_server::preview::{WorkerCommand, WorkerRunner};
use sidereal_server::{
    app_with_database, app_with_library, config::AllowedOrigins, processing, Library, Log, Tuning,
};
use sqlx::{Connection, PgConnection};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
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
/// The astro pack's sample frame: 5,760 bytes of FITS.
const FRAME: &[u8] = include_bytes!("../../packs/astro/tests/fixtures/mono-16-8x8.fits");
const JPEG: &[u8] = include_bytes!("fixtures/nebula.jpg");
const LIMIT: usize = 104_857_600;
const BOUNDARY: &str = "sidereal-test-boundary";

/// Every file under `path`, sorted, with its bytes.
fn files(path: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(path: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                walk(&entry.path(), out);
            } else {
                out.push((entry.path(), std::fs::read(entry.path()).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(path, &mut out);
    out.sort();
    out
}

/// A signed-in administrator on a server with paired storage.
struct Instance {
    db: TestDatabase,
    storage: Option<Dir>,
    app: Router,
    cookie: String,
    /// Every line the server wrote to its operational log.
    lines: Arc<Mutex<Vec<String>>>,
    /// The library the app serves, whose worker carries out goals.
    library: Option<Library>,
}

impl Instance {
    async fn new() -> Self {
        Self::with_library(|library| library).await
    }

    /// A server whose production `Library` the test changes first.
    async fn with_library(change: impl FnOnce(Library) -> Library) -> Self {
        let db = TestDatabase::new();
        let storage = Dir::new();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let (app, library) = start(&db, Some(&storage), &lines, change).await;
        let mut instance = Self::signed_in(db, Some(storage), app).await;
        instance.lines = lines;
        instance.library = Some(library);
        instance
    }

    /// Stop this server's worker at once, as a stopped process would, then
    /// start the server again over the same database and storage: the
    /// start recovery runs, a new app is built with the production library
    /// that `change` changes, and the session cookie still holds.
    async fn restart(&mut self, change: impl FnOnce(Library) -> Library) {
        if let Some(library) = self.library.take() {
            library.stop_worker();
        }
        let (app, library) = start(&self.db, self.storage.as_ref(), &self.lines, change).await;
        self.app = app;
        self.library = Some(library);
    }

    /// Start the server again with no `storage.root`, over the same
    /// database.
    async fn restart_without_storage(&mut self) {
        if let Some(library) = self.library.take() {
            library.stop_worker();
        }
        let (app, library) = start(&self.db, None, &self.lines, |library| library).await;
        self.app = app;
        self.library = Some(library);
    }

    /// Wait, at most a minute, until no goal is `pending` and the worker
    /// holds no goal. A goal left `running` after a run that could not be
    /// recorded does not hold it up.
    async fn settle(&self) {
        let library = self.library.as_ref().expect("a server with a worker");
        let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
        loop {
            // The queue first: the worker holds a goal from before its claim
            // until the goal ends.
            let pending = self
                .count("SELECT count(*) FROM public.processing_goals WHERE state = 'pending'")
                .await;
            if pending == 0 && !library.holds_goal() {
                return;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "the goals never settled"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    fn logged(&self) -> Vec<String> {
        self.lines.lock().unwrap().clone()
    }

    /// A server started without `storage.root`.
    async fn without_storage() -> Self {
        let db = TestDatabase::new();
        let database = initialize(db.options.clone(), SECONDS, SECONDS)
            .await
            .unwrap();
        let app = app_with_database(database.clone(), AllowedOrigins::default());
        Self::signed_in(db, None, app).await
    }

    async fn signed_in(db: TestDatabase, storage: Option<Dir>, app: Router) -> Self {
        let credentials =
            serde_json::json!({ "username": "sam", "password": PASSWORD }).to_string();
        for uri in ["/api/claim", "/api/session"] {
            let response = app
                .clone()
                .oneshot(
                    Request::post(uri)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(credentials.clone()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert!(
                response.status().is_success(),
                "{uri}: {}",
                response.status()
            );
            if uri == "/api/session" {
                let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
                let cookie = cookie.split(';').next().unwrap().to_owned();
                return Self {
                    db,
                    storage,
                    app,
                    cookie,
                    lines: Arc::default(),
                    library: None,
                };
            }
        }
        unreachable!()
    }

    fn storage(&self) -> &Path {
        &self.storage.as_ref().unwrap().0
    }

    async fn send(&self, request: Request<Body>) -> Response {
        self.app.clone().oneshot(request).await.unwrap()
    }

    fn upload_request(&self) -> axum::http::request::Builder {
        Request::post("/api/assets")
            .header(header::COOKIE, &self.cookie)
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={BOUNDARY}"),
            )
    }

    async fn upload_body(&self, body: Vec<u8>) -> Response {
        let request = self.upload_request();
        self.send(request.body(Body::from(body)).unwrap()).await
    }

    async fn upload(&self, name: &str, bytes: &[u8]) -> Response {
        self.upload_body(multipart(
            &[Part::file("file", name, "image/png", bytes)],
            true,
            b"",
        ))
        .await
    }

    /// Original Asset rows plus their version rows.
    async fn rows(&self) -> i64 {
        self.count(
            "SELECT (SELECT count(*) FROM public.assets WHERE origin = 'source') + \
             (SELECT count(*) FROM public.asset_versions v JOIN public.assets a \
              ON a.id = v.asset_id WHERE a.origin = 'source')",
        )
        .await
    }

    /// Derived Asset rows, their version rows and lineage rows.
    async fn derived_rows(&self) -> i64 {
        self.count(
            "SELECT (SELECT count(*) FROM public.assets WHERE origin = 'derived') + \
             (SELECT count(*) FROM public.asset_versions v JOIN public.assets a \
              ON a.id = v.asset_id WHERE a.origin = 'derived') + \
             (SELECT count(*) FROM public.asset_lineage)",
        )
        .await
    }

    async fn count(&self, sql: &str) -> i64 {
        let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
            .fetch_one(&mut conn)
            .await
            .unwrap()
    }

    fn store_files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        files(&self.storage().join("store"))
    }

    /// The stored object that holds exactly `bytes`.
    fn object_holding(&self, bytes: &[u8]) -> PathBuf {
        let mut matching: Vec<_> = self
            .store_files()
            .into_iter()
            .filter(|(_, stored)| stored == bytes)
            .collect();
        assert_eq!(matching.len(), 1, "one stored object holds those bytes");
        matching.remove(0).0
    }

    /// The media type of the one original's version.
    async fn original_media_type(&self) -> String {
        let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
        sqlx::query_scalar(
            "SELECT v.media_type FROM public.asset_versions v \
             JOIN public.assets a ON a.id = v.asset_id WHERE a.origin = 'source'",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap()
    }
}

struct Part<'a> {
    name: &'a str,
    filename: Option<&'a str>,
    content_type: &'a str,
    bytes: &'a [u8],
}

impl<'a> Part<'a> {
    fn file(name: &'a str, filename: &'a str, content_type: &'a str, bytes: &'a [u8]) -> Self {
        Self {
            name,
            filename: Some(filename),
            content_type,
            bytes,
        }
    }
}

/// A body whose chunks arrive one at a time, as from a network: each chunk
/// is ready only after the reader has once found nothing to read.
fn arriving<T: Send + 'static>(
    chunks: impl IntoIterator<Item = T>,
) -> impl futures_util::Stream<Item = T> + Send + 'static {
    use futures_util::StreamExt;
    let chunks: Vec<T> = chunks.into_iter().collect();
    futures_util::stream::iter(chunks).then(|chunk| async move {
        tokio::task::yield_now().await;
        chunk
    })
}

/// A multipart body. Without `closing`, it ends after the last part's bytes.
fn multipart(parts: &[Part], closing: bool, epilogue: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    for part in parts {
        body.extend_from_slice(format!("--{BOUNDARY}\r\n").as_bytes());
        let disposition = match part.filename {
            Some(filename) => format!(
                "Content-Disposition: form-data; name=\"{}\"; filename=\"{filename}\"\r\n",
                part.name
            ),
            None => format!("Content-Disposition: form-data; name=\"{}\"\r\n", part.name),
        };
        body.extend_from_slice(disposition.as_bytes());
        body.extend_from_slice(format!("Content-Type: {}\r\n\r\n", part.content_type).as_bytes());
        body.extend_from_slice(part.bytes);
        body.extend_from_slice(b"\r\n");
    }
    if closing {
        body.extend_from_slice(format!("--{BOUNDARY}--\r\n").as_bytes());
        body.extend_from_slice(epilogue);
    }
    body
}

async fn json(response: Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// The three facets upload records for a 32 by 24 PNG or JPEG of `size`
/// bytes, as the API returns them.
fn upload_facets(size: usize) -> Value {
    serde_json::json!([
        {"name": "image.file-size", "label": "File size", "type": "count", "value": size, "unit": "bytes"},
        {"name": "image.height", "label": "Height", "type": "count", "value": 24, "unit": "pixels"},
        {"name": "image.width", "label": "Width", "type": "count", "value": 32, "unit": "pixels"},
    ])
}

impl Instance {
    /// Upload `bytes` as `name`, which must make a new Asset, and wait for
    /// its goal to be carried out; its id and its version's id.
    async fn uploaded_ids(&self, name: &str, bytes: &[u8]) -> (String, String) {
        let response = self.upload(name, bytes).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let asset = &json(response).await["asset"];
        self.settle().await;
        (
            asset["id"].as_str().unwrap().to_owned(),
            asset["current_version_id"].as_str().unwrap().to_owned(),
        )
    }

    /// Upload `bytes` as `name`, then wait for the goals to settle.
    async fn upload_settled(&self, name: &str, bytes: &[u8]) -> Response {
        let response = self.upload(name, bytes).await;
        self.settle().await;
        response
    }

    /// The facets `GET /api/assets/{id}` returns.
    async fn facets_of(&self, id: &str) -> Value {
        let response = self
            .get(&format!("/api/assets/{id}"), Some(&self.cookie))
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        json(response).await["asset"]["facets"].clone()
    }
}

/// `PNG` padded with zero bytes to `size`; its signature still says PNG.
fn png_of_size(size: usize) -> Vec<u8> {
    let mut bytes = PNG.to_vec();
    bytes.resize(size, 0);
    bytes
}

mod upload {
    use super::*;

    #[tokio::test]
    async fn upload_of_one_png_answers_201_with_its_entry() {
        let instance = Instance::new().await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let asset = &json(response).await["asset"];
        let id = asset["id"].as_str().unwrap();
        assert_eq!(asset["kind"], "image");
        assert_eq!(asset["name"], "nebula.png");
        assert!(asset["current_version_id"].as_str().is_some());
        assert_eq!(asset["original_url"], format!("/api/assets/{id}/original"));
        // The answer does not wait for the preview run.
        assert_eq!(asset["preview_url"], Value::Null);
        assert_eq!(instance.rows().await, 2);
        instance.settle().await;
        // The preview: a derived Asset, its version and its lineage row.
        assert_eq!(instance.derived_rows().await, 3);
    }

    #[tokio::test]
    async fn upload_records_the_file_size_of_a_png_of_known_size() {
        let instance = Instance::new().await;
        let response = instance
            .upload_settled("nebula.png", &png_of_size(1_234_567))
            .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let asset = &json(response).await["asset"];
        let version = asset["current_version_id"].as_str().unwrap();
        let mut conn = PgConnection::connect_with(&instance.db.options)
            .await
            .unwrap();
        let (facet, value, on_version, on_asset, producer, producer_version): (
            String,
            Value,
            Option<String>,
            Option<String>,
            String,
            String,
        ) = sqlx::query_as(
            "SELECT facet, value, asset_version_id::text, asset_id::text, producer_id, producer_version \
             FROM public.facet_values WHERE facet = 'image.file-size'",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap();
        assert_eq!(facet, "image.file-size");
        assert_eq!(value, serde_json::json!(1_234_567));
        assert_eq!(on_version.as_deref(), Some(version));
        assert_eq!(on_asset, None);
        assert_eq!(producer, "image.measure-file-size");
        assert_eq!(producer_version, env!("CARGO_PKG_VERSION"));
        let (operator, status, actor): (String, String, String) = sqlx::query_as(
            "SELECT r.operator_id, r.status, u.username FROM public.operation_runs r \
             JOIN public.users u ON u.id = r.actor_user_id \
             WHERE r.asset_version_id = $1::uuid AND r.operator_id = 'image.measure-file-size'",
        )
        .bind(version)
        .fetch_one(&mut conn)
        .await
        .unwrap();
        assert_eq!(
            (operator.as_str(), status.as_str(), actor.as_str()),
            ("image.measure-file-size", "succeeded", "sam")
        );
    }

    #[tokio::test]
    async fn upload_of_a_png_records_its_dimensions() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded_ids("nebula.png", PNG).await;
        assert_eq!(instance.facets_of(&id).await, upload_facets(PNG.len()));
    }

    #[tokio::test]
    async fn upload_records_the_header_values_with_their_producer_and_run() {
        let instance = Instance::new().await;
        let (_, version) = instance.uploaded_ids("nebula.png", PNG).await;
        let mut conn = PgConnection::connect_with(&instance.db.options)
            .await
            .unwrap();
        let runs: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT r.id::text, r.status, u.username FROM public.operation_runs r \
             JOIN public.users u ON u.id = r.actor_user_id \
             WHERE r.asset_version_id = $1::uuid AND r.operator_id = 'image.read-header'",
        )
        .bind(&version)
        .fetch_all(&mut conn)
        .await
        .unwrap();
        assert_eq!(runs.len(), 1, "{runs:?}");
        let (run, status, actor) = &runs[0];
        assert_eq!((status.as_str(), actor.as_str()), ("succeeded", "sam"));
        let values: Vec<(String, String, String, String)> = sqlx::query_as(
            "SELECT facet, producer_id, producer_version, run_id::text FROM public.facet_values \
             WHERE asset_version_id = $1::uuid AND facet <> 'image.file-size' ORDER BY facet",
        )
        .bind(&version)
        .fetch_all(&mut conn)
        .await
        .unwrap();
        let expected: Vec<_> = ["image.height", "image.width"]
            .into_iter()
            .map(|facet| {
                (
                    facet.to_owned(),
                    "image.read-header".to_owned(),
                    env!("CARGO_PKG_VERSION").to_owned(),
                    run.clone(),
                )
            })
            .collect();
        assert_eq!(values, expected);
    }

    #[tokio::test]
    async fn upload_of_a_jpeg_records_its_dimensions() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded_ids("nebula.jpg", JPEG).await;
        assert_eq!(instance.facets_of(&id).await, upload_facets(JPEG.len()));
    }

    #[tokio::test]
    async fn upload_of_png_bytes_named_jpg_records_their_png_dimensions() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded_ids("m31.jpg", PNG).await;
        assert_eq!(instance.facets_of(&id).await, upload_facets(PNG.len()));
    }

    /// A goal whose plan holds only the file-size Operator records only the
    /// file size, and runs no header Operator.
    #[tokio::test]
    async fn upload_from_before_the_header_operator_keeps_only_its_file_size() {
        let instance = Instance::with_library(|library| {
            library.with_goal_operators(vec![FILE_SIZE.to_owned()])
        })
        .await;
        let (id, version) = instance.uploaded_ids("nebula.png", PNG).await;
        assert_eq!(
            instance.facets_of(&id).await,
            serde_json::json!([upload_facets(PNG.len())[0]])
        );
        let header_runs: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM public.operation_runs \
             WHERE asset_version_id = $1::uuid AND operator_id = 'image.read-header'",
        )
        .bind(&version)
        .fetch_one(
            &mut PgConnection::connect_with(&instance.db.options)
                .await
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(header_runs, 0);
    }

    #[tokio::test]
    async fn upload_publishes_the_original_bytes() {
        let instance = Instance::new().await;
        instance.upload_settled("nebula.png", PNG).await;
        let stored = instance.store_files();
        // The original, and its preview.
        assert_eq!(stored.len(), 2);
        instance.object_holding(PNG);
    }

    #[tokio::test]
    async fn upload_accepts_png_bytes_named_txt_with_a_text_plain_type() {
        let instance = Instance::new().await;
        let body = multipart(
            &[Part::file("file", "nebula.txt", "text/plain", PNG)],
            true,
            b"",
        );
        let response = instance.upload_body(body).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(json(response).await["asset"]["name"], "nebula.txt");
        assert_eq!(instance.original_media_type().await, "image/png");
    }

    #[tokio::test]
    async fn upload_of_a_jpeg_records_its_format() {
        let instance = Instance::new().await;
        let response = instance.upload("nebula.jpg", JPEG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(instance.original_media_type().await, "image/jpeg");
    }

    #[tokio::test]
    async fn upload_of_exactly_100_mib_is_accepted() {
        let instance = Instance::new().await;
        let response = instance.upload("big.png", &png_of_size(LIMIT)).await;
        assert_eq!(response.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn upload_one_byte_over_100_mib_streamed_without_a_length_answers_413() {
        let instance = Instance::new().await;
        let body = multipart(
            &[Part::file(
                "file",
                "big.png",
                "image/png",
                &png_of_size(LIMIT + 1),
            )],
            true,
            b"",
        );
        // A stream of chunks has no Content-Length.
        let chunks: Vec<Result<Vec<u8>, std::io::Error>> =
            body.chunks(64 * 1024).map(|c| Ok(c.to_vec())).collect();
        let request = instance
            .upload_request()
            .body(Body::from_stream(futures_util::stream::iter(chunks)))
            .unwrap();
        assert!(request.headers().get(header::CONTENT_LENGTH).is_none());
        let response = instance.send(request).await;
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert!(json(response).await["error"]
            .as_str()
            .unwrap()
            .contains("100 MiB"));
        assert_eq!(instance.rows().await, 0);
        assert!(instance.store_files().is_empty());
    }

    #[tokio::test]
    async fn upload_with_two_file_fields_answers_400_and_commits_nothing() {
        let instance = Instance::new().await;
        let body = multipart(
            &[
                Part::file("file", "a.png", "image/png", PNG),
                Part::file("file", "b.jpg", "image/jpeg", JPEG),
            ],
            true,
            b"",
        );
        assert_eq!(
            instance.upload_body(body).await.status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(instance.rows().await, 0);
        assert!(instance.store_files().is_empty());
    }

    #[tokio::test]
    async fn upload_with_an_extra_field_answers_400() {
        let instance = Instance::new().await;
        let body = multipart(
            &[
                Part::file("file", "a.png", "image/png", PNG),
                Part {
                    name: "note",
                    filename: None,
                    content_type: "text/plain",
                    bytes: b"hello",
                },
            ],
            true,
            b"",
        );
        assert_eq!(
            instance.upload_body(body).await.status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(instance.rows().await, 0);
    }

    #[tokio::test]
    async fn upload_with_no_field_named_file_answers_400() {
        let instance = Instance::new().await;
        let body = multipart(&[Part::file("image", "a.png", "image/png", PNG)], true, b"");
        assert_eq!(
            instance.upload_body(body).await.status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn upload_with_an_empty_filename_answers_400() {
        let instance = Instance::new().await;
        let body = multipart(&[Part::file("file", "", "image/png", PNG)], true, b"");
        assert_eq!(
            instance.upload_body(body).await.status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(instance.rows().await, 0);
    }

    #[tokio::test]
    async fn upload_with_no_parts_answers_400() {
        let instance = Instance::new().await;
        assert_eq!(
            instance
                .upload_body(multipart(&[], true, b""))
                .await
                .status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn upload_cut_off_before_the_closing_delimiter_answers_400_and_commits_nothing() {
        let instance = Instance::new().await;
        let body = multipart(
            &[Part::file("file", "nebula.png", "image/png", PNG)],
            false,
            b"",
        );
        assert_eq!(
            instance.upload_body(body).await.status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(instance.rows().await, 0);
        assert!(instance.store_files().is_empty());
    }

    #[tokio::test]
    async fn upload_ignores_an_epilogue_after_the_closing_delimiter() {
        let instance = Instance::new().await;
        let body = multipart(
            &[Part::file("file", "nebula.png", "image/png", PNG)],
            true,
            b"an epilogue the server ignores",
        );
        assert_eq!(
            instance.upload_body(body).await.status(),
            StatusCode::CREATED
        );
        instance.object_holding(PNG);
    }

    #[tokio::test]
    async fn upload_whose_epilogue_passes_the_transport_limit_answers_413() {
        let instance = Instance::new().await;
        let epilogue = vec![b'x'; 105_906_176];
        let body = multipart(
            &[Part::file("file", "nebula.png", "image/png", PNG)],
            true,
            &epilogue,
        );
        let request = instance
            .upload_request()
            .header(header::CONTENT_LENGTH, body.len())
            .body(Body::from(body))
            .unwrap();
        assert_eq!(
            instance.send(request).await.status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(instance.rows().await, 0);
        assert!(instance.store_files().is_empty());
    }

    #[tokio::test]
    async fn streamed_upload_whose_epilogue_passes_the_transport_limit_answers_413() {
        let instance = Instance::new().await;
        let head = multipart(
            &[Part::file("file", "nebula.png", "image/png", PNG)],
            true,
            b"",
        );
        // 102 chunks of 1 MiB after the closing delimiter, with no
        // Content-Length, so only reading the epilogue finds the excess.
        let filler = axum::body::Bytes::from(vec![b'x'; 1024 * 1024]);
        let chunks = std::iter::once(axum::body::Bytes::from(head))
            .chain(std::iter::repeat_n(filler, 102))
            .map(Ok::<_, std::io::Error>);
        let request = instance
            .upload_request()
            .body(Body::from_stream(arriving(chunks)))
            .unwrap();
        assert!(request.headers().get(header::CONTENT_LENGTH).is_none());
        assert_eq!(
            instance.send(request).await.status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(instance.rows().await, 0);
        assert!(instance.store_files().is_empty());
    }

    #[tokio::test]
    async fn streamed_upload_with_a_small_epilogue_answers_201() {
        let instance = Instance::new().await;
        let body = multipart(
            &[Part::file("file", "nebula.png", "image/png", PNG)],
            true,
            b"",
        );
        let chunks = [
            axum::body::Bytes::from(body),
            axum::body::Bytes::from_static(b"an epilogue in its own chunk"),
        ]
        .map(Ok::<_, std::io::Error>);
        let request = instance
            .upload_request()
            .body(Body::from_stream(arriving(chunks)))
            .unwrap();
        assert_eq!(instance.send(request).await.status(), StatusCode::CREATED);
        instance.object_holding(PNG);
    }

    #[tokio::test]
    async fn upload_of_the_same_bytes_again_answers_409_with_the_existing_entry() {
        let instance = Instance::new().await;
        let response = instance.upload_settled("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let first = json(response).await["asset"].clone();
        let listed = json(instance.list().await).await["assets"][0].clone();
        for field in ["id", "current_version_id", "original_url"] {
            assert_eq!(listed[field], first[field], "{field}");
        }
        let id = first["id"].as_str().unwrap();
        assert_eq!(listed["preview_url"], format!("/api/assets/{id}/preview"));
        for name in ["nebula.png", "m31-final.png"] {
            let response = instance.upload(name, PNG).await;
            assert_eq!(response.status(), StatusCode::CONFLICT, "{name}");
            let found = json(response).await;
            assert_eq!(found, serde_json::json!({ "asset": listed }), "{name}");
            assert_eq!(found["asset"]["name"], "nebula.png");
        }
        instance.settle().await;
        assert_eq!(
            json(instance.list().await).await["assets"],
            serde_json::json!([listed])
        );
        assert_eq!(instance.rows().await, 2);
        assert_eq!(instance.derived_rows().await, 3);
        assert_eq!(instance.store_files().len(), 2);
    }

    #[tokio::test]
    async fn plain_text_named_like_an_existing_image_still_answers_415() {
        let instance = Instance::new().await;
        assert_eq!(
            instance.upload("nebula.png", PNG).await.status(),
            StatusCode::CREATED
        );
        let response = instance
            .upload("nebula.png", b"plain text, not a PNG")
            .await;
        assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(instance.rows().await, 2);
    }

    #[tokio::test]
    async fn upload_onto_an_object_whose_bytes_changed_answers_503() {
        let instance = Instance::new().await;
        instance.upload_settled("first.png", PNG).await;
        let path = instance.object_holding(PNG);
        let damaged = vec![0u8; PNG.len()];
        std::fs::write(&path, &damaged).unwrap();
        let response = instance.upload("second.png", PNG).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(instance.rows().await, 2);
        assert_eq!(std::fs::read(&path).unwrap(), damaged);
    }

    #[tokio::test]
    async fn upload_onto_a_much_larger_object_answers_503_and_leaves_it_unchanged() {
        let instance = Instance::new().await;
        instance.upload_settled("first.png", PNG).await;
        let path = instance.object_holding(PNG);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(1 << 40)
            .unwrap();
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        let response = instance.upload("second.png", PNG).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(instance.rows().await, 2);
        let metadata = std::fs::metadata(&path).unwrap();
        assert_eq!(
            (metadata.len(), metadata.modified().unwrap()),
            (1 << 40, modified)
        );
    }

    #[tokio::test]
    async fn upload_without_storage_answers_503_and_leaves_health_and_readiness_alone() {
        let instance = Instance::without_storage().await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(json(response).await["error"]
            .as_str()
            .unwrap()
            .contains("storage"));
        assert_eq!(instance.rows().await, 0);
        for (uri, body) in [
            ("/healthz", r#"{"status":"ok"}"#),
            ("/readyz", r#"{"status":"ready"}"#),
        ] {
            let response = instance
                .send(Request::get(uri).body(Body::empty()).unwrap())
                .await;
            assert_eq!(response.status(), StatusCode::OK, "{uri}");
            let bytes = axum::body::to_bytes(response.into_body(), 1024)
                .await
                .unwrap();
            assert_eq!(bytes, body.as_bytes(), "{uri}");
        }
    }

    #[tokio::test]
    async fn upload_without_a_session_answers_401_and_stores_nothing() {
        let instance = Instance::new().await;
        let body = multipart(
            &[Part::file("file", "nebula.png", "image/png", PNG)],
            true,
            b"",
        );
        let before = files(instance.storage());
        for cookie in [None, Some("sidereal_session=not-a-session")] {
            let mut request = Request::post("/api/assets").header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={BOUNDARY}"),
            );
            if let Some(cookie) = cookie {
                request = request.header(header::COOKIE, cookie);
            }
            let response = instance
                .send(request.body(Body::from(body.clone())).unwrap())
                .await;
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
        assert_eq!(instance.rows().await, 0);
        assert_eq!(files(instance.storage()), before);
        assert!(!instance.storage().join("tmp").exists());
    }

    #[tokio::test]
    async fn upload_from_a_forbidden_origin_answers_403_and_stores_nothing() {
        let instance = Instance::new().await;
        let body = multipart(
            &[Part::file("file", "nebula.png", "image/png", PNG)],
            true,
            b"",
        );
        let before = files(instance.storage());
        let request = instance
            .upload_request()
            .header(header::HOST, "photos.example")
            .header(header::ORIGIN, "https://elsewhere.example")
            .body(Body::from(body))
            .unwrap();
        assert_eq!(instance.send(request).await.status(), StatusCode::FORBIDDEN);
        assert_eq!(instance.rows().await, 0);
        assert_eq!(files(instance.storage()), before);
        assert!(!instance.storage().join("tmp").exists());
    }
}

/// A pack `test` whose Operators upload runs in place of the file-size
/// Operator. It declares the facet `test.size`, a count in bytes.
struct UploadPack(Mutex<Vec<Box<dyn Operator>>>);
impl Pack for UploadPack {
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
        for operator in self.0.lock().unwrap().drain(..) {
            registry.register_operator(operator);
        }
    }
}

/// Start a server over `db` and `storage`, as `main` does: open the
/// database, pair the storage, run the start recovery, then build the app,
/// which starts the worker. Its log lines go to `lines`.
async fn start(
    db: &TestDatabase,
    storage: Option<&Dir>,
    lines: &Arc<Mutex<Vec<String>>>,
    change: impl FnOnce(Library) -> Library,
) -> (Router, Library) {
    let (database, objects): (Database, _) = match storage {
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
    let written = lines.clone();
    let log = Log::new(move |line| written.lock().unwrap().push(line.to_owned()));
    let library = change(Library::new(objects).with_previews(helper()));
    processing::recover(&database, &library, &log)
        .await
        .unwrap();
    let app = app_with_library(
        database,
        AllowedOrigins::default(),
        Tuning {
            log,
            ..Tuning::default()
        },
        library.clone(),
    );
    (app, library)
}

/// A preview runner over the helper built with this server.
fn helper() -> Arc<WorkerRunner> {
    Arc::new(WorkerRunner::new(WorkerCommand {
        program: env!("CARGO_BIN_EXE_sidereal-preview-worker").into(),
        args: Vec::new(),
    }))
}

/// Make upload run `operator`, registered beside the image pack.
fn running(operator: impl Operator + 'static) -> impl FnOnce(Library) -> Library {
    move |library| {
        let id = operator.id().to_owned();
        let mut registry = Registry::new();
        registry
            .register_pack(&ImagePack::new(library.previews()))
            .unwrap();
        registry
            .register_pack(&UploadPack(Mutex::new(vec![Box::new(operator)])))
            .unwrap();
        library
            .with_registry(registry)
            .with_goal_operators(vec![id])
    }
}

/// Make upload run `operator` first, registered beside the image pack, then
/// the file-size and header Operators.
fn running_first(operator: impl Operator + 'static) -> impl FnOnce(Library) -> Library {
    move |library| {
        let id = operator.id().to_owned();
        let mut registry = Registry::new();
        registry
            .register_pack(&ImagePack::new(library.previews()))
            .unwrap();
        registry
            .register_pack(&UploadPack(Mutex::new(vec![Box::new(operator)])))
            .unwrap();
        library.with_registry(registry).with_goal_operators(vec![
            id,
            FILE_SIZE.to_owned(),
            READ_HEADER.to_owned(),
            MAKE_PREVIEW.to_owned(),
        ])
    }
}

impl Instance {
    /// Wait until the Asset's version has a `succeeded` run of each Operator
    /// in `operators`, and holds its file size, width and height.
    async fn eventually_has_every_upload_fact(&self, operators: &[&str]) {
        for operator in operators {
            self.eventually(&format!(
                "SELECT count(*) = 1 FROM public.operation_runs \
                 WHERE operator_id = '{operator}' AND status = 'succeeded'"
            ))
            .await;
        }
        for (facet, value) in [
            ("image.file-size", PNG.len().to_string()),
            ("image.width", "32".to_owned()),
            ("image.height", "24".to_owned()),
        ] {
            self.eventually(&format!(
                "SELECT count(*) = 1 FROM public.facet_values \
                 WHERE facet = '{facet}' AND value = '{value}'::jsonb"
            ))
            .await;
        }
    }
}

/// Proposes the version's size as `test.size`, once `release` is set.
struct Blocking {
    started: Arc<AtomicBool>,
    release: Arc<AtomicBool>,
}
impl Operator for Blocking {
    fn id(&self) -> &str {
        "test.block"
    }
    fn version(&self) -> &str {
        "1"
    }
    fn writes(&self) -> &[&str] {
        &["test.size"]
    }
    fn accepts(&self) -> &[&str] {
        &["image/png", "image/jpeg"]
    }
    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        self.started.store(true, Ordering::SeqCst);
        let deadline = std::time::Instant::now() + SECONDS;
        while !self.release.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let size = context.candidate_size() as i64;
        context
            .propose_facet("test.size", FacetValue::Integer(size))
            .map_err(|_| OperatorError::Failed("proposal".into()))
    }
}

impl Instance {
    /// The answer to `sql`, a boolean query, once it is true, or a panic
    /// after ten seconds.
    async fn eventually(&self, sql: &str) {
        let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
        let deadline = tokio::time::Instant::now() + SECONDS;
        loop {
            let done: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
                .fetch_one(&mut conn)
                .await
                .unwrap();
            if done {
                return;
            }
            assert!(tokio::time::Instant::now() < deadline, "never true: {sql}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Start uploading `bytes` as `nebula.png` in its own task.
    fn start_upload(&self, bytes: &[u8]) -> tokio::task::JoinHandle<Response> {
        let request = self
            .upload_request()
            .body(Body::from(multipart(
                &[Part::file("file", "nebula.png", "image/png", bytes)],
                true,
                b"",
            )))
            .unwrap();
        let app = self.app.clone();
        tokio::spawn(async move { app.oneshot(request).await.unwrap() })
    }
}

/// Wait, at most ten seconds, until `flag` is set.
async fn wait_for(flag: &AtomicBool) {
    let deadline = tokio::time::Instant::now() + SECONDS;
    while !flag.load(Ordering::SeqCst) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the run never started"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The upload answers once the Asset and its goal commit; the worker
/// carries the goal out afterwards.
mod goal_worker {
    use super::*;

    impl Instance {
        /// The state of the goal of the version `version`.
        async fn goal_state(&self, version: &str) -> String {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            sqlx::query_scalar(
                "SELECT state FROM public.processing_goals WHERE asset_version_id = $1::uuid",
            )
            .bind(version)
            .fetch_one(&mut conn)
            .await
            .unwrap()
        }
    }

    fn blocking() -> (Blocking, Arc<AtomicBool>, Arc<AtomicBool>) {
        let (started, release) = (Arc::default(), Arc::<AtomicBool>::default());
        let operator = Blocking {
            started: Arc::clone(&started),
            release: Arc::clone(&release),
        };
        (operator, started, release)
    }

    #[tokio::test]
    async fn goal_worker_the_upload_answers_while_its_first_run_has_not_ended() {
        let (operator, started, release) = blocking();
        let instance = Instance::with_library(running_first(operator)).await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        assert!(!release.load(Ordering::SeqCst));
        let asset = json(response).await["asset"].clone();
        assert_eq!(asset["preview_url"], Value::Null);
        assert_eq!(asset["processing"], "pending");
        wait_for(&started).await;
        instance
            .eventually(
                "SELECT count(*) = 1 FROM public.operation_runs \
                 WHERE operator_id = 'test.block' AND status = 'running'",
            )
            .await;
        release.store(true, Ordering::SeqCst);
        instance.settle().await;
        let version = asset["current_version_id"].as_str().unwrap();
        assert_eq!(instance.goal_state(version).await, "satisfied");
        let id = asset["id"].as_str().unwrap();
        let mut facets = instance.facets_of(id).await;
        // The test Operator's own value follows the image pack's.
        let own = facets.as_array_mut().unwrap().pop().unwrap();
        assert_eq!(own["name"], "test.size");
        assert_eq!(facets, upload_facets(PNG.len()));
    }

    #[tokio::test]
    async fn goal_worker_a_goal_waits_while_another_runs_and_is_read_with_no_facets() {
        let (operator, started, release) = blocking();
        let instance = Instance::with_library(running_first(operator)).await;
        let (_, first) = {
            let response = instance.upload("nebula.png", PNG).await;
            let asset = json(response).await["asset"].clone();
            (asset["id"].clone(), asset["current_version_id"].clone())
        };
        wait_for(&started).await;
        let response = instance.upload("m42.jpg", JPEG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let asset = json(response).await["asset"].clone();
        let (id, second) = (
            asset["id"].as_str().unwrap(),
            asset["current_version_id"].as_str().unwrap(),
        );
        assert_eq!(asset["processing"], "pending");
        assert_eq!(instance.goal_state(second).await, "pending");
        let read = instance
            .get(&format!("/api/assets/{id}"), Some(&instance.cookie))
            .await;
        let read = json(read).await["asset"].clone();
        assert_eq!(read["facets"], serde_json::json!([]));
        assert_eq!(read["preview_url"], Value::Null);
        assert_eq!(read["processing"], "pending");
        release.store(true, Ordering::SeqCst);
        instance.settle().await;
        let first = first.as_str().unwrap();
        assert_eq!(instance.goal_state(first).await, "satisfied");
        assert_eq!(instance.goal_state(second).await, "satisfied");
        // The second goal's first run started once the first goal ended.
        instance
            .eventually(&format!(
                "SELECT (SELECT min(started_at) FROM public.operation_runs \
                         WHERE asset_version_id = '{second}') >= \
                        (SELECT max(ended_at) FROM public.operation_runs \
                         WHERE asset_version_id = '{first}')"
            ))
            .await;
    }

    #[tokio::test]
    async fn goal_worker_carries_out_a_goal_with_three_runs_each_for_the_goal_and_its_user() {
        let instance = Instance::new().await;
        let (id, version) = instance.uploaded_ids("nebula.png", PNG).await;
        assert_eq!(instance.goal_state(&version).await, "satisfied");
        let mut conn = PgConnection::connect_with(&instance.db.options)
            .await
            .unwrap();
        let runs: Vec<(String, String, String, bool)> = sqlx::query_as(
            "SELECT r.operator_id, r.status, u.username, r.goal_id = g.id \
             FROM public.operation_runs r \
             JOIN public.users u ON u.id = r.actor_user_id \
             JOIN public.processing_goals g ON g.asset_version_id = r.asset_version_id \
             WHERE r.asset_version_id = $1::uuid ORDER BY r.started_at",
        )
        .bind(&version)
        .fetch_all(&mut conn)
        .await
        .unwrap();
        let expected: Vec<_> = [FILE_SIZE, READ_HEADER, MAKE_PREVIEW]
            .into_iter()
            .map(|operator| {
                (
                    operator.to_owned(),
                    "succeeded".to_owned(),
                    "sam".to_owned(),
                    true,
                )
            })
            .collect();
        assert_eq!(runs, expected);
        let read = instance
            .get(&format!("/api/assets/{id}"), Some(&instance.cookie))
            .await;
        let read = json(read).await["asset"].clone();
        assert_eq!(read["facets"], upload_facets(PNG.len()));
        assert_eq!(read["preview_url"], format!("/api/assets/{id}/preview"));
    }
}

/// The processing state in every Asset answer.
mod processing_state {
    use super::*;
    use tiff::{Image, Tiff};

    /// An 8-bit CMYK TIFF of 800 by 600, whose preview run fails.
    fn cmyk_tiff() -> Vec<u8> {
        Tiff::classic(vec![Image::chunky(
            800,
            600,
            8,
            4,
            5,
            vec![40; 800 * 600 * 4],
        )])
        .bytes()
    }

    /// 1,000 bytes that start with the JPEG signature and hold no readable
    /// frame header.
    fn start_of_a_jpeg() -> Vec<u8> {
        let mut bytes =
            b"\xff\xd8\xff\xe0\x00\x10JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00".to_vec();
        bytes.resize(1_000, 0);
        bytes
    }

    impl Instance {
        pub(super) async fn read_asset(&self, id: &str) -> Value {
            let response = self
                .get(&format!("/api/assets/{id}"), Some(&self.cookie))
                .await;
            assert_eq!(response.status(), StatusCode::OK);
            json(response).await["asset"].clone()
        }
    }

    #[tokio::test]
    async fn processing_the_201_body_is_pending_and_the_list_and_read_follow_the_goal() {
        let instance = Instance::new().await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let uploaded = json(response).await["asset"].clone();
        assert_eq!(uploaded["processing"], "pending");
        assert_eq!(uploaded["preview_url"], Value::Null);
        assert!(uploaded.get("processing_messages").is_none(), "{uploaded}");
        instance.settle().await;
        let listed = json(instance.list().await).await["assets"][0].clone();
        assert_eq!(listed["processing"], "satisfied");
        assert!(listed.get("processing_messages").is_none(), "{listed}");
        let id = uploaded["id"].as_str().unwrap();
        let read = instance.read_asset(id).await;
        assert_eq!(read["processing"], "satisfied");
        assert_eq!(read["processing_messages"], serde_json::json!([]));
    }

    #[tokio::test]
    async fn processing_a_failed_preview_run_reads_needs_attention_with_its_reason() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded_ids("cmyk.tif", &cmyk_tiff()).await;
        let read = instance.read_asset(&id).await;
        assert_eq!(read["processing"], "needs_attention");
        assert_eq!(
            read["processing_messages"],
            serde_json::json!(["the TIFF image type is not supported"])
        );
        assert_eq!(read["preview_url"], Value::Null);
        let facts: Vec<_> = read["facets"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|facet| facet["name"] != "image.file-size")
            .map(|facet| (facet["name"].clone(), facet["value"].clone()))
            .collect();
        assert_eq!(
            facts,
            [
                (serde_json::json!("image.height"), serde_json::json!(600)),
                (serde_json::json!("image.width"), serde_json::json!(800)),
            ]
        );
        let listed = json(instance.list().await).await["assets"][0].clone();
        assert_eq!(listed["processing"], "needs_attention");
        assert_eq!(listed["preview_url"], Value::Null);
        assert!(listed.get("processing_messages").is_none(), "{listed}");
    }

    #[tokio::test]
    async fn processing_two_failed_runs_read_both_messages_in_run_order() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded_ids("m31.jpg", &start_of_a_jpeg()).await;
        let read = instance.read_asset(&id).await;
        assert_eq!(read["processing"], "needs_attention");
        assert_eq!(
            read["processing_messages"],
            serde_json::json!([
                "the JPEG header could not be read",
                "the JPEG image could not be decoded"
            ])
        );
    }

    #[tokio::test]
    async fn processing_a_repeat_upload_answers_409_with_the_goals_state_and_changes_no_goal() {
        let instance = Instance::new().await;
        let (id, version) = instance.uploaded_ids("nebula.png", PNG).await;
        let response = instance.upload("m31-final.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let found = json(response).await["asset"].clone();
        assert_eq!(found["id"], id);
        assert_eq!(found["name"], "nebula.png");
        assert_eq!(found["preview_url"], format!("/api/assets/{id}/preview"));
        assert_eq!(found["processing"], "satisfied");

        let (cmyk, cmyk_version) = instance.uploaded_ids("cmyk.tif", &cmyk_tiff()).await;
        let runs = |version: &str| {
            format!(
                "SELECT count(*) FROM public.operation_runs WHERE asset_version_id = '{version}'"
            )
        };
        let before = instance.count(&runs(&cmyk_version)).await;
        let response = instance.upload("again.tif", &cmyk_tiff()).await;
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let found = json(response).await["asset"].clone();
        assert_eq!(found["id"], cmyk);
        assert_eq!(found["preview_url"], Value::Null);
        assert_eq!(found["processing"], "needs_attention");
        instance.settle().await;
        assert_eq!(instance.count(&runs(&cmyk_version)).await, before);
        assert_eq!(instance.count(&runs(&version)).await, 3);
        let goals = instance
            .count("SELECT count(*) FROM public.processing_goals")
            .await;
        assert_eq!(goals, 2);
        assert_eq!(
            instance.read_asset(&cmyk).await["processing"],
            "needs_attention"
        );
    }
}

/// What each start does with the goals and runs a stopped server left.
mod restart {
    use super::*;
    use tiff::{Image, Tiff};

    const STOPPED: &str = "the server stopped before the run ended";

    fn rgb_tiff() -> Vec<u8> {
        Tiff::classic(vec![Image::rgb8(800, 600, |x, y| {
            [(x % 256) as u8, (y % 256) as u8, 90]
        })])
        .bytes()
    }

    fn cmyk_tiff() -> Vec<u8> {
        Tiff::classic(vec![Image::chunky(
            800,
            600,
            8,
            4,
            5,
            vec![40; 800 * 600 * 4],
        )])
        .bytes()
    }

    /// One run of the version `version`: Operator, status, reason, whether
    /// it names a user, and whether it names the version's goal.
    type RunRow = (String, String, Option<String>, bool, bool);

    impl Instance {
        async fn runs_of(&self, version: &str) -> Vec<RunRow> {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            sqlx::query_as(
                "SELECT r.operator_id, r.status, r.reason, r.actor_user_id IS NOT NULL, \
                 r.goal_id IS NOT DISTINCT FROM g.id \
                 FROM public.operation_runs r \
                 LEFT JOIN public.processing_goals g ON g.asset_version_id = r.asset_version_id \
                 WHERE r.asset_version_id = $1::uuid ORDER BY r.started_at, r.id",
            )
            .bind(version)
            .fetch_all(&mut conn)
            .await
            .unwrap()
        }

        /// The state, messages and user of the version's goal.
        async fn goal_of(&self, version: &str) -> (String, Vec<String>, Option<i64>) {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            sqlx::query_as(
                "SELECT state, messages, actor_user_id FROM public.processing_goals \
                 WHERE asset_version_id = $1::uuid",
            )
            .bind(version)
            .fetch_one(&mut conn)
            .await
            .unwrap()
        }
    }

    fn ran(operator: &str, status: &str, reason: Option<&str>, user: bool) -> RunRow {
        (
            operator.to_owned(),
            status.to_owned(),
            reason.map(str::to_owned),
            user,
            true,
        )
    }

    #[tokio::test]
    async fn restart_a_run_a_stopped_server_left_running_fails_and_its_goal_runs_again() {
        let scratch = Dir::new();
        let (launches, release) = (scratch.0.join("launches"), scratch.0.join("release"));
        let script = format!(
            "echo launched >> '{}'; while [ ! -f '{}' ]; do sleep 0.05; done; exec cat",
            launches.display(),
            release.display()
        );
        let stalled = Arc::new(WorkerRunner::new(WorkerCommand {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into(), "worker".into()],
        }));
        let mut instance =
            Instance::with_library(move |library| library.with_previews(stalled)).await;
        let response = instance.upload("m42.tif", &rgb_tiff()).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let asset = json(response).await["asset"].clone();
        let (id, version) = (
            asset["id"].as_str().unwrap(),
            asset["current_version_id"].as_str().unwrap(),
        );
        instance
            .eventually(
                "SELECT count(*) = 1 FROM public.operation_runs \
                 WHERE operator_id = 'image.make-preview' AND status = 'running'",
            )
            .await;
        instance.restart(|library| library).await;
        // The stopped server's helper may now end: nothing records its run.
        std::fs::write(&release, b"").unwrap();
        instance.settle().await;
        assert_eq!(
            instance.runs_of(version).await,
            [
                ran(FILE_SIZE, "succeeded", None, true),
                ran(READ_HEADER, "succeeded", None, true),
                ran(MAKE_PREVIEW, "failed", Some(STOPPED), true),
                ran(MAKE_PREVIEW, "succeeded", None, true),
            ]
        );
        assert_eq!(instance.goal_of(version).await.0, "satisfied");
        let read = instance.read_asset(id).await;
        assert_eq!(read["processing"], "satisfied");
        assert_eq!(read["preview_url"], format!("/api/assets/{id}/preview"));
    }

    #[tokio::test]
    async fn restart_runs_a_goal_that_needs_attention_again() {
        let mut instance = Instance::new().await;
        let (id, version) = instance.uploaded_ids("cmyk.tif", &cmyk_tiff()).await;
        assert_eq!(instance.goal_of(&version).await.0, "needs_attention");
        instance.restart(|library| library).await;
        instance.settle().await;
        let previews: Vec<_> = instance
            .runs_of(&version)
            .await
            .into_iter()
            .filter(|run| run.0 == MAKE_PREVIEW)
            .collect();
        let unsupported = Some("the TIFF image type is not supported");
        assert_eq!(
            previews,
            [
                ran(MAKE_PREVIEW, "failed", unsupported, true),
                ran(MAKE_PREVIEW, "failed", unsupported, true),
            ]
        );
        assert_eq!(instance.runs_of(&version).await.len(), 4);
        let read = instance.read_asset(&id).await;
        assert_eq!(read["processing"], "needs_attention");
        assert_eq!(
            read["processing_messages"],
            serde_json::json!(["the TIFF image type is not supported"])
        );
    }

    #[tokio::test]
    async fn restart_leaves_a_satisfied_goal_and_repeats_none_of_its_runs() {
        let mut instance = Instance::new().await;
        let (_, version) = instance.uploaded_ids("nebula.png", PNG).await;
        let before = instance.runs_of(&version).await;
        assert_eq!(before.len(), 3);
        instance.restart(|library| library).await;
        instance.settle().await;
        assert_eq!(instance.runs_of(&version).await, before);
        assert_eq!(instance.goal_of(&version).await.0, "satisfied");
    }

    #[tokio::test]
    async fn restart_gives_an_image_saved_before_goals_a_goal_that_reuses_its_file_size() {
        let mut instance = Instance::with_library(|library| {
            library.with_goal_operators(vec![FILE_SIZE.to_owned()])
        })
        .await;
        let (id, version) = instance.uploaded_ids("nebula.png", PNG).await;
        // As a database from before goals: the run names no goal, and the
        // version has none.
        instance
            .execute(
                "UPDATE public.operation_runs SET goal_id = NULL; \
                 DELETE FROM public.processing_goals;",
            )
            .await;
        instance.restart(|library| library).await;
        instance.settle().await;
        let (state, messages, user) = instance.goal_of(&version).await;
        assert_eq!(
            (state.as_str(), messages, user),
            ("satisfied", vec![], None)
        );
        let runs = instance.runs_of(&version).await;
        let file_size = (
            FILE_SIZE.to_owned(),
            "succeeded".to_owned(),
            None,
            true,
            false,
        );
        assert_eq!(
            runs,
            [
                file_size,
                ran(READ_HEADER, "succeeded", None, false),
                ran(MAKE_PREVIEW, "succeeded", None, false),
            ]
        );
        let read = instance.read_asset(&id).await;
        assert_eq!(read["facets"], upload_facets(PNG.len()));
        assert_eq!(read["preview_url"], format!("/api/assets/{id}/preview"));
        assert_eq!(read["processing"], "satisfied");
    }

    #[tokio::test]
    async fn restart_without_storage_blocks_a_pending_goal_until_storage_returns() {
        let mut instance = Instance::new().await;
        // The worker stops before it takes the goal, so it stays pending.
        instance.library.as_ref().unwrap().stop_worker();
        let response = instance.upload("nebula.png", PNG).await;
        let asset = json(response).await["asset"].clone();
        let (id, version) = (
            asset["id"].as_str().unwrap().to_owned(),
            asset["current_version_id"].as_str().unwrap().to_owned(),
        );
        assert_eq!(instance.goal_of(&version).await.0, "pending");
        instance.restart_without_storage().await;
        instance.settle().await;
        assert_eq!(instance.goal_of(&version).await.0, "blocked");
        assert!(instance.runs_of(&version).await.is_empty());
        assert_eq!(instance.read_asset(&id).await["processing"], "blocked");
        assert!(
            instance.logged().contains(
                &"1 processing goals are blocked: this server has no managed storage".to_owned()
            ),
            "{:?}",
            instance.logged()
        );
        instance.restart(|library| library).await;
        instance.settle().await;
        assert_eq!(instance.goal_of(&version).await.0, "satisfied");
        assert_eq!(instance.runs_of(&version).await.len(), 3);
    }

    #[tokio::test]
    async fn restart_a_goal_whose_runs_could_not_be_recorded_ends_satisfied_at_the_next_start() {
        let mut instance = Instance::new().await;
        instance
            .execute(
                "CREATE FUNCTION public.refuse() RETURNS trigger LANGUAGE plpgsql \
                 AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$; \
                 CREATE TRIGGER refuse BEFORE INSERT ON public.operation_runs \
                 FOR EACH ROW EXECUTE FUNCTION public.refuse();",
            )
            .await;
        let (id, version) = instance.uploaded_ids("nebula.png", PNG).await;
        assert_eq!(instance.goal_of(&version).await.0, "running");
        for operator in [FILE_SIZE, READ_HEADER, MAKE_PREVIEW] {
            let prefix = format!("{operator} run not recorded for asset {id}:");
            assert!(
                instance
                    .logged()
                    .iter()
                    .any(|line| line.starts_with(&prefix)),
                "{prefix} {:?}",
                instance.logged()
            );
        }
        assert_eq!(instance.list().await.status(), StatusCode::OK);
        assert_eq!(instance.read_asset(&id).await["processing"], "running");
        instance
            .execute("DROP TRIGGER refuse ON public.operation_runs; DROP FUNCTION public.refuse();")
            .await;
        instance.restart(|library| library).await;
        instance.settle().await;
        assert_eq!(instance.goal_of(&version).await.0, "satisfied");
        assert_eq!(instance.runs_of(&version).await.len(), 3);
    }
}

mod upload_disconnect {
    use super::*;

    #[tokio::test]
    async fn upload_disconnect_while_the_asset_commits_still_saves_and_runs() {
        let instance = Instance::new().await;
        let mut locker = PgConnection::connect_with(&instance.db.options)
            .await
            .unwrap();
        sqlx::raw_sql("BEGIN; LOCK TABLE public.assets IN ACCESS EXCLUSIVE MODE")
            .execute(&mut locker)
            .await
            .unwrap();
        let upload = instance.start_upload(PNG);
        // The upload's insert waits on the lock: ingest has passed its last
        // cancellation check.
        instance
            .eventually(
                "SELECT count(*) > 0 FROM pg_locks \
                 WHERE relation = 'public.assets'::regclass AND NOT granted",
            )
            .await;
        upload.abort();
        assert!(upload.await.unwrap_err().is_cancelled());
        sqlx::raw_sql("ROLLBACK")
            .execute(&mut locker)
            .await
            .unwrap();
        instance
            .eventually_has_every_upload_fact(&[
                "image.measure-file-size",
                "image.read-header",
                "image.make-preview",
            ])
            .await;
        assert_eq!(instance.rows().await, 2);
        let listed = json(instance.list().await).await;
        let id = listed["assets"][0]["id"].as_str().unwrap();
        assert_eq!(
            listed["assets"][0]["preview_url"],
            format!("/api/assets/{id}/preview")
        );
    }

    #[tokio::test]
    async fn upload_disconnect_during_the_run_still_ends_it_succeeded() {
        let started = Arc::new(AtomicBool::new(false));
        let release = Arc::new(AtomicBool::new(false));
        let instance = Instance::with_library(running_first(Blocking {
            started: started.clone(),
            release: release.clone(),
        }))
        .await;
        let upload = instance.start_upload(PNG);
        wait_for(&started).await;
        // The upload answered without waiting for the run; then the client
        // goes away.
        let response = upload.await.unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        drop(response);
        let later_runs: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM public.operation_runs \
             WHERE operator_id IN ('image.measure-file-size', 'image.read-header')",
        )
        .fetch_one(
            &mut PgConnection::connect_with(&instance.db.options)
                .await
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(later_runs, 0);
        release.store(true, Ordering::SeqCst);
        instance
            .eventually_has_every_upload_fact(&[
                "test.block",
                "image.measure-file-size",
                "image.read-header",
                "image.make-preview",
            ])
            .await;
        let listed = json(instance.list().await).await;
        let id = listed["assets"][0]["id"].as_str().unwrap();
        assert_eq!(
            listed["assets"][0]["preview_url"],
            format!("/api/assets/{id}/preview")
        );
        instance
            .eventually(&format!(
                "SELECT count(*) = 1 FROM public.facet_values \
                 WHERE facet = 'test.size' AND value = '{}'::jsonb",
                PNG.len()
            ))
            .await;
    }
}

impl Instance {
    async fn get(&self, uri: &str, cookie: Option<&str>) -> Response {
        let mut request = Request::get(uri);
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        self.send(request.body(Body::empty()).unwrap()).await
    }

    async fn list(&self) -> Response {
        self.get("/api/assets", Some(&self.cookie)).await
    }

    async fn execute(&self, sql: &str) {
        let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_owned()))
            .execute(&mut conn)
            .await
            .unwrap();
    }

    /// The administrator's cookie, after `sql` changed its session.
    async fn with_session(&self, sql: &str) -> &str {
        self.execute(sql).await;
        &self.cookie
    }
}

async fn body_text(response: Response) -> String {
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// Ways a request can lack a valid session: none, expired, revoked.
const INVALID_SESSIONS: [(&str, Option<&str>); 3] = [
    ("absent", None),
    (
        "expired",
        Some("UPDATE public.sessions SET expires_at = now() - interval '1 second'"),
    ),
    ("revoked", Some("DELETE FROM public.sessions")),
];

mod list {
    use super::*;

    #[tokio::test]
    async fn list_of_an_empty_library_is_an_empty_array() {
        let instance = Instance::new().await;
        let response = instance.list().await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_text(response).await, r#"{"assets":[]}"#);
    }

    #[tokio::test]
    async fn list_after_upload_shows_the_committed_entry() {
        let instance = Instance::new().await;
        let mut expected = json(instance.upload("nebula.jpg", JPEG).await).await["asset"].clone();
        assert_eq!(expected["media_type"], "image/jpeg");
        // The list follows the goal, which the worker may take at any time
        // after the answer: list it once the goal is satisfied.
        instance.settle().await;
        let id = expected["id"].as_str().unwrap().to_owned();
        expected["preview_url"] = serde_json::json!(format!("/api/assets/{id}/preview"));
        expected["processing"] = serde_json::json!("satisfied");
        let response = instance.list().await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            json(response).await["assets"],
            serde_json::json!([expected])
        );
    }

    #[tokio::test]
    async fn list_puts_older_uploads_first() {
        let instance = Instance::new().await;
        instance.upload("first.png", PNG).await;
        instance.upload("second.jpg", JPEG).await;
        let names: Vec<_> = json(instance.list().await).await["assets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["first.png", "second.jpg"]);
    }

    #[tokio::test]
    async fn list_ignores_staging_files_and_unreferenced_objects() {
        let instance = Instance::new().await;
        instance.upload("nebula.png", PNG).await;
        let stray = instance
            .storage()
            .join("tmp/00000000-0000-4000-8000-000000000000");
        std::fs::write(&stray, b"left by a crash").unwrap();
        let hash = "0".repeat(64);
        let orphan = instance.storage().join(format!("store/00/00/{hash}"));
        std::fs::create_dir_all(orphan.parent().unwrap()).unwrap();
        std::fs::write(&orphan, b"published, never committed").unwrap();
        let assets = json(instance.list().await).await["assets"].clone();
        assert_eq!(assets.as_array().unwrap().len(), 1);
        assert_eq!(assets[0]["name"], "nebula.png");
    }

    #[tokio::test]
    async fn list_answers_503_when_the_database_fails_after_the_session_check() {
        let instance = Instance::new().await;
        instance
            .execute("ALTER TABLE public.assets RENAME TO assets_moved")
            .await;
        let response = instance.list().await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(!body_text(response).await.contains("assets"));
    }

    #[tokio::test]
    async fn list_without_a_valid_session_answers_401_with_no_metadata() {
        for (case, sql) in INVALID_SESSIONS {
            let instance = Instance::new().await;
            instance.upload("nebula.png", PNG).await;
            let cookie = match sql {
                Some(sql) => Some(instance.with_session(sql).await),
                None => None,
            };
            let response = instance.get("/api/assets", cookie).await;
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{case}");
            let body = body_text(response).await;
            assert!(!body.contains("nebula"), "{case}: {body}");
        }
    }
}

mod original {
    use super::*;
    use std::{
        io::Read,
        os::unix::fs::{symlink, PermissionsExt},
        sync::Arc,
        time::Instant,
    };

    impl Instance {
        /// Upload `bytes`, wait for its goal to be carried out, and answer
        /// the new Asset's id and object path.
        async fn uploaded(&self, name: &str, bytes: &[u8]) -> (String, PathBuf) {
            let response = self.upload_settled(name, bytes).await;
            assert_eq!(response.status(), StatusCode::CREATED);
            let id = json(response).await["asset"]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            let path = self
                .store_files()
                .into_iter()
                .find(|(_, stored)| stored == bytes)
                .unwrap()
                .0;
            (id, path)
        }

        async fn original(&self, id: &str) -> Response {
            self.get(&format!("/api/assets/{id}/original"), Some(&self.cookie))
                .await
        }

        async fn library_rows(&self) -> String {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            sqlx::query_scalar(
                "SELECT (SELECT coalesce(jsonb_agg(to_jsonb(a) ORDER BY id), '[]') FROM public.assets a)::text \
                 || (SELECT coalesce(jsonb_agg(to_jsonb(v) ORDER BY id), '[]') FROM public.asset_versions v)::text",
            )
            .fetch_one(&mut conn)
            .await
            .unwrap()
        }
    }

    async fn bytes(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap()
            .to_vec()
    }

    /// Answer 503 with no file bytes, and change no library row.
    async fn assert_unavailable(instance: &Instance, id: &str) {
        let before = instance.library_rows().await;
        let start = Instant::now();
        let response = instance.original(id).await;
        assert!(start.elapsed() < Duration::from_secs(5));
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = bytes(response).await;
        assert!(
            !body.windows(4).any(|w| w == &PNG[..4]),
            "file bytes in the body"
        );
        assert_eq!(instance.library_rows().await, before);
    }

    #[tokio::test]
    async fn original_of_a_png_returns_its_exact_bytes_as_image_png() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        let response = instance.original(&id).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(bytes(response).await, PNG);
    }

    #[tokio::test]
    async fn original_responses_are_private_and_never_sniffed() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        let response = instance.original(&id).await;
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    }

    #[tokio::test]
    async fn original_of_a_jpeg_named_png_is_image_jpeg() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("nebula.png", JPEG).await;
        let response = instance.original(&id).await;
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(bytes(response).await, JPEG);
    }

    #[tokio::test]
    async fn original_of_an_unknown_id_answers_404_with_no_bytes() {
        let instance = Instance::new().await;
        instance.uploaded("nebula.png", PNG).await;
        for id in ["00000000-0000-4000-8000-000000000000", "not-an-id"] {
            let response = instance.original(id).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{id}");
            let body = bytes(response).await;
            assert!(!body.windows(4).any(|w| w == &PNG[..4]), "{id}");
        }
    }

    #[tokio::test]
    async fn original_of_a_missing_object_answers_503() {
        let instance = Instance::new().await;
        let (id, path) = instance.uploaded("nebula.png", PNG).await;
        std::fs::remove_file(path).unwrap();
        assert_unavailable(&instance, &id).await;
    }

    #[tokio::test]
    async fn original_of_an_unopenable_object_answers_503() {
        // SAFETY: geteuid has no preconditions and cannot fail.
        if unsafe { libc::geteuid() } == 0 {
            return; // root reads files whatever their mode
        }
        let instance = Instance::new().await;
        let (id, path) = instance.uploaded("nebula.png", PNG).await;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
        assert_unavailable(&instance, &id).await;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }

    #[tokio::test]
    async fn original_of_a_folder_at_the_object_path_answers_503() {
        let instance = Instance::new().await;
        let (id, path) = instance.uploaded("nebula.png", PNG).await;
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert_unavailable(&instance, &id).await;
    }

    #[tokio::test]
    async fn original_of_a_fifo_with_no_writer_answers_503_promptly() {
        let instance = Instance::new().await;
        let (id, path) = instance.uploaded("nebula.png", PNG).await;
        std::fs::remove_file(&path).unwrap();
        let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: `c` is a NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o644) }, 0);
        assert_unavailable(&instance, &id).await;
    }

    #[tokio::test]
    async fn original_through_a_symlinked_object_answers_503() {
        let instance = Instance::new().await;
        let (id, path) = instance.uploaded("nebula.png", PNG).await;
        let outside = Dir::new();
        std::fs::write(outside.0.join("copy"), PNG).unwrap();
        std::fs::remove_file(&path).unwrap();
        symlink(outside.0.join("copy"), &path).unwrap();
        assert_unavailable(&instance, &id).await;
    }

    #[tokio::test]
    async fn original_through_a_symlinked_prefix_folder_answers_503() {
        let instance = Instance::new().await;
        let (id, path) = instance.uploaded("nebula.png", PNG).await;
        let prefix = path.parent().unwrap().to_owned();
        let outside = Dir::new();
        std::fs::rename(&prefix, outside.0.join("moved")).unwrap();
        symlink(outside.0.join("moved"), &prefix).unwrap();
        assert_unavailable(&instance, &id).await;
    }

    #[tokio::test]
    async fn original_of_an_unknown_asset_without_storage_answers_404() {
        let instance = Instance::without_storage().await;
        let response = instance
            .original("00000000-0000-4000-8000-000000000000")
            .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn original_of_an_asset_on_a_server_without_storage_answers_503() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        // The same database and session, served by a server started
        // without storage.root.
        let database =
            sidereal_core::database::Database::open(instance.db.options.clone(), SECONDS)
                .await
                .unwrap();
        let app = app_with_database(database, AllowedOrigins::default());
        let response = app
            .oneshot(
                Request::get(format!("/api/assets/{id}/original"))
                    .header(header::COOKIE, &instance.cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    /// A reader that gives its first bytes, then fails.
    struct FailsAfter(Vec<u8>);
    impl Read for FailsAfter {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.0.is_empty() {
                return Err(std::io::Error::other("injected read failure"));
            }
            let n = buf.len().min(self.0.len());
            buf[..n].copy_from_slice(&self.0[..n]);
            self.0.drain(..n);
            Ok(n)
        }
    }

    #[tokio::test]
    async fn original_whose_read_fails_midway_is_a_failed_transfer() {
        let instance = Instance::with_library(|library| {
            library.with_original_reader(Arc::new(|_file| {
                Box::new(FailsAfter(PNG[..20].to_vec())) as Box<dyn Read + Send>
            }))
        })
        .await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        let before = instance.library_rows().await;
        let response = instance.original(&id).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .is_err());
        assert_eq!(instance.library_rows().await, before);
    }

    #[tokio::test]
    async fn original_without_a_valid_session_answers_the_guards_401() {
        for (case, sql) in INVALID_SESSIONS {
            let instance = Instance::new().await;
            let (id, _) = instance.uploaded("nebula.png", PNG).await;
            let cookie = match sql {
                Some(sql) => Some(instance.with_session(sql).await.to_owned()),
                None => None,
            };
            let original = instance
                .get(&format!("/api/assets/{id}/original"), cookie.as_deref())
                .await;
            let session = instance.get("/api/session", cookie.as_deref()).await;
            assert_eq!(original.status(), StatusCode::UNAUTHORIZED, "{case}");
            let names = |response: &Response| {
                let mut names: Vec<_> = response.headers().keys().map(|k| k.to_string()).collect();
                names.sort();
                names
            };
            assert_eq!(names(&original), names(&session), "{case}");
            assert!(original.headers().get("x-content-type-options").is_none());
            assert_eq!(bytes(original).await, bytes(session).await, "{case}");
        }
    }

    // ---- the preview route, and originals only ----

    impl Instance {
        async fn preview(&self, id: &str) -> Response {
            self.get(&format!("/api/assets/{id}/preview"), Some(&self.cookie))
                .await
        }

        /// The derived Asset id, the media type and the stored path of the
        /// one preview of the original `id`.
        async fn preview_record(&self, id: &str) -> (String, String, PathBuf) {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            let (derived, media_type, hash): (String, String, String) = sqlx::query_as(
                "SELECT p.id::text, v.media_type, v.content_hash FROM public.assets o \
                 JOIN public.asset_lineage l ON l.input_version_id = o.current_version_id \
                 JOIN public.asset_versions v ON v.id = l.output_version_id \
                 JOIN public.assets p ON p.id = v.asset_id WHERE o.id = $1::uuid",
            )
            .bind(id)
            .fetch_one(&mut conn)
            .await
            .unwrap();
            let path = self
                .storage()
                .join("store")
                .join(&hash[..2])
                .join(&hash[2..4])
                .join(&hash);
            (derived, media_type, path)
        }
    }

    fn rgb_tiff() -> Vec<u8> {
        tiff::Tiff::classic(vec![tiff::Image::rgb8(64, 48, |x, y| {
            [(x * 4) as u8, (y * 5) as u8, 60]
        })])
        .bytes()
    }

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

    #[tokio::test]
    async fn preview_route_of_a_tiff_returns_the_bytes_the_run_wrote_as_a_private_jpeg() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("m42.tif", &rgb_tiff()).await;
        let (_, media_type, path) = instance.preview_record(&id).await;
        assert_eq!(media_type, "image/jpeg");
        let response = instance.preview(&id).await;
        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers();
        assert_eq!(headers[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        assert_eq!(bytes(response).await, std::fs::read(path).unwrap());
    }

    /// Makes a PNG preview: a few bytes the host stores as they are.
    struct PngPreviews;
    impl Operator for PngPreviews {
        fn id(&self) -> &str {
            "test.png-previews"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn writes(&self) -> &[&str] {
            &[]
        }
        fn accepts(&self) -> &[&str] {
            &["image/png"]
        }
        fn makes_previews(&self) -> bool {
            true
        }
        fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
            context.propose_preview(sidereal_plugin_abi::AssetProposal::new(
                "image",
                "image/png",
            ))?;
            context.write_preview(b"a png preview")?;
            Ok(())
        }
    }

    #[tokio::test]
    async fn preview_route_of_a_generic_png_preview_streams_it_as_image_png() {
        let instance = Instance::with_library(running(PngPreviews)).await;
        let response = instance.upload_settled("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let id = json(response).await["asset"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let response = instance.preview(&id).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(bytes(response).await, b"a png preview");
    }

    async fn assert_not_found(response: Response) {
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let body = bytes(response).await;
        assert_eq!(body, br#"{"error":"not found"}"#);
    }

    #[tokio::test]
    async fn preview_route_of_an_original_with_no_preview_is_404() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("m31.tif", &cmyk_tiff()).await;
        assert_not_found(instance.preview(&id).await).await;
    }

    #[tokio::test]
    async fn preview_route_of_an_unknown_malformed_or_derived_id_is_404() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        let (derived, _, _) = instance.preview_record(&id).await;
        for asked in [
            uuid::Uuid::new_v4().to_string(),
            "not-an-id".to_owned(),
            derived,
        ] {
            assert_not_found(instance.preview(&asked).await).await;
        }
    }

    #[tokio::test]
    async fn preview_route_of_a_missing_object_answers_503_and_changes_nothing() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        let (_, _, path) = instance.preview_record(&id).await;
        std::fs::remove_file(path).unwrap();
        let before = instance.library_rows().await;
        let response = instance.preview(&id).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            bytes(response).await,
            br#"{"error":"the library is unavailable; try again later"}"#
        );
        assert_eq!(instance.library_rows().await, before);
    }

    #[tokio::test]
    async fn preview_route_whose_read_fails_midway_is_a_failed_transfer() {
        let instance = Instance::with_library(|library| {
            library.with_original_reader(Arc::new(|_file| {
                Box::new(FailsAfter(b"\xff\xd8\xff partial".to_vec())) as Box<dyn Read + Send>
            }))
        })
        .await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        let response = instance.preview(&id).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .is_err());
        assert!(
            instance
                .logged()
                .iter()
                .any(|line| line.starts_with(&format!("preview read failed for asset {id}"))),
            "{:?}",
            instance.logged()
        );
    }

    #[tokio::test]
    async fn preview_route_without_a_valid_session_answers_the_guards_401() {
        for (case, sql) in INVALID_SESSIONS {
            let instance = Instance::new().await;
            let (id, _) = instance.uploaded("nebula.png", PNG).await;
            let cookie = match sql {
                Some(sql) => Some(instance.with_session(sql).await.to_owned()),
                None => None,
            };
            let preview = instance
                .get(&format!("/api/assets/{id}/preview"), cookie.as_deref())
                .await;
            let session = instance.get("/api/session", cookie.as_deref()).await;
            assert_eq!(preview.status(), StatusCode::UNAUTHORIZED, "{case}");
            assert!(preview.headers().get("x-content-type-options").is_none());
            assert_eq!(bytes(preview).await, bytes(session).await, "{case}");
        }
    }

    #[tokio::test]
    async fn originals_are_all_the_list_holds() {
        let instance = Instance::new().await;
        instance.uploaded("nebula.png", PNG).await;
        instance.uploaded("m42.tif", &rgb_tiff()).await;
        let listed = json(instance.list().await).await;
        let names: Vec<_> = listed["assets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["nebula.png", "m42.tif"]);
        for entry in listed["assets"].as_array().unwrap() {
            let id = entry["id"].as_str().unwrap();
            assert_eq!(entry["preview_url"], format!("/api/assets/{id}/preview"));
        }
    }

    #[tokio::test]
    async fn originals_an_asset_saved_before_previews_has_a_null_preview_url() {
        let instance = Instance::new().await;
        let (asset, version) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        instance
            .execute(&format!(
                "BEGIN; \
                 INSERT INTO public.assets (id, kind, name, current_version_id, origin) \
                 VALUES ('{asset}', 'image', 'm31.png', '{version}', 'source'); \
                 INSERT INTO public.asset_versions (id, asset_id, content_hash, byte_size, \
                 media_type, source_id, source_version, ingested_at) VALUES ('{version}', \
                 '{asset}', '{}', 4, 'image/png', 'image.manual-upload', '0.1.0', now()); \
                 INSERT INTO public.processing_goals (id, asset_version_id, goal, state, \
                 queued_at, updated_at) VALUES (gen_random_uuid(), '{version}', 'processed', \
                 'pending', now(), now()); \
                 COMMIT;",
                "a".repeat(64)
            ))
            .await;
        let listed = json(instance.list().await).await;
        assert_eq!(listed["assets"][0]["name"], "m31.png");
        assert_eq!(listed["assets"][0]["preview_url"], Value::Null);
        assert_not_found(instance.preview(&asset.to_string()).await).await;
    }

    #[tokio::test]
    async fn originals_a_previews_id_is_404_on_every_asset_route() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        let (derived, _, _) = instance.preview_record(&id).await;
        for uri in [
            format!("/api/assets/{derived}"),
            format!("/api/assets/{derived}/original"),
            format!("/api/assets/{derived}/preview"),
        ] {
            assert_not_found(instance.get(&uri, Some(&instance.cookie)).await).await;
        }
    }

    #[tokio::test]
    async fn originals_of_a_tiff_read_and_stream_as_image_tiff() {
        let instance = Instance::new().await;
        let bytes_of_tiff = rgb_tiff();
        let (id, _) = instance.uploaded("m42.tif", &bytes_of_tiff).await;
        let read = json(
            instance
                .get(&format!("/api/assets/{id}"), Some(&instance.cookie))
                .await,
        )
        .await;
        assert_eq!(read["asset"]["media_type"], "image/tiff");
        let response = instance.original(&id).await;
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/tiff");
        assert_eq!(bytes(response).await, bytes_of_tiff);
    }

    #[tokio::test]
    async fn originals_an_upload_of_a_previews_bytes_makes_a_new_original() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("m42.tif", &rgb_tiff()).await;
        let (_, _, path) = instance.preview_record(&id).await;
        let preview_bytes = std::fs::read(&path).unwrap();
        let response = instance.upload("m42-preview.jpg", &preview_bytes).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let new = json(response).await["asset"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_ne!(new, id);
        let names: Vec<_> = json(instance.list().await).await["assets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["m42.tif", "m42-preview.jpg"]);
        let (derived, _, _) = instance.preview_record(&id).await;
        let shared = instance
            .count(&format!(
                "SELECT count(*) FROM public.asset_versions n \
                 JOIN public.asset_versions p ON p.content_hash = n.content_hash \
                 WHERE n.asset_id = '{new}'::uuid AND p.asset_id = '{derived}'::uuid"
            ))
            .await;
        assert_eq!(shared, 1, "the new original shares the preview's object");
    }

    #[tokio::test]
    async fn originals_a_first_image_is_one_original_with_one_version() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded("nebula.png", PNG).await;
        let (name, origin, versions): (String, String, i64) = sqlx::query_as(
            "SELECT a.name, a.origin, (SELECT count(*) FROM public.asset_versions v \
             WHERE v.asset_id = a.id) FROM public.assets a WHERE a.id = $1::uuid",
        )
        .bind(&id)
        .fetch_one(
            &mut PgConnection::connect_with(&instance.db.options)
                .await
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(
            (name.as_str(), origin.as_str(), versions),
            ("nebula.png", "source", 1)
        );
        assert_eq!(instance.original_media_type().await, "image/png");
    }
}

mod web_fallback {
    use super::*;
    use sidereal_server::{config::web_root, with_web_root};

    const INDEX: &str = "<!doctype html><title>first build</title>";

    /// A signed-in instance whose storage is `storage` and whose web shell
    /// is served from `web`, resolved as startup resolves `http.web_root`.
    async fn serving(storage: &Path, web: &Path) -> Instance {
        let db = TestDatabase::new();
        let root = StorageRoot::new(storage).unwrap();
        let web = web_root(Some(web.as_os_str())).unwrap().unwrap();
        sidereal_server::config::check_overlap(&root, &web).unwrap();
        let (database, paired, _) =
            initialize_with_storage(db.options.clone(), SECONDS, SECONDS, &root)
                .await
                .unwrap();
        let objects = ObjectStore::open(&root, paired).unwrap();
        let app = with_web_root(
            app_with_library(
                database,
                AllowedOrigins::default(),
                Tuning::default(),
                Library::new(Some(objects)),
            ),
            Some(&web),
        );
        Instance::signed_in(db, None, app).await
    }

    fn holds_png(body: &[u8]) -> bool {
        body.windows(PNG.len()).any(|w| w == PNG)
    }

    #[tokio::test]
    async fn web_fallback_serves_no_stored_object_without_a_session() {
        let parent = Dir::new();
        let (web, storage) = (parent.0.join("web"), parent.0.join("storage"));
        std::fs::create_dir_all(&web).unwrap();
        std::fs::write(web.join("index.html"), INDEX).unwrap();
        std::fs::create_dir_all(&storage).unwrap();
        let instance = serving(&storage, &web).await;
        assert_eq!(
            instance.upload("nebula.png", PNG).await.status(),
            StatusCode::CREATED
        );
        let (object, _) = files(&storage.join("store")).remove(0);
        let relative = object
            .strip_prefix(&storage)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        for uri in [format!("/{relative}"), format!("/../storage/{relative}")] {
            let response = instance.get(&uri, None).await;
            assert_ne!(response.status(), StatusCode::OK, "{uri}");
            let body = axum::body::to_bytes(response.into_body(), 1 << 20)
                .await
                .unwrap();
            assert!(!holds_png(&body), "{uri}");
        }
    }

    #[tokio::test]
    async fn web_fallback_keeps_serving_the_web_root_resolved_at_startup() {
        let parent = Dir::new();
        let (build, data) = (parent.0.join("build"), parent.0.join("data"));
        let storage = data.join("storage");
        std::fs::create_dir_all(&build).unwrap();
        std::fs::write(build.join("index.html"), INDEX).unwrap();
        std::fs::create_dir_all(&storage).unwrap();
        let link = parent.0.join("current");
        std::os::unix::fs::symlink(&build, &link).unwrap();
        let instance = serving(&storage, &link).await;
        assert_eq!(
            instance.upload("nebula.png", PNG).await.status(),
            StatusCode::CREATED
        );

        // Repoint the link at the folder that holds the store.
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(&data, &link).unwrap();

        let (object, _) = files(&storage.join("store")).remove(0);
        let relative = object
            .strip_prefix(&data)
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let response = instance.get(&format!("/{relative}"), None).await;
        let body = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        assert!(!holds_png(&body));
        let home = instance.get("/", None).await;
        assert_eq!(home.status(), StatusCode::OK);
        assert_eq!(body_text(home).await, INDEX);
    }
}

mod get_asset {
    use super::*;

    impl Instance {
        async fn read(&self, id: &str) -> Response {
            self.get(&format!("/api/assets/{id}"), Some(&self.cookie))
                .await
        }
    }

    #[tokio::test]
    async fn get_asset_wraps_the_list_entry_with_its_facets() {
        let instance = Instance::new().await;
        instance.upload_settled("nebula.png", PNG).await;
        let listed = json(instance.list().await).await["assets"][0].clone();
        let response = instance.read(listed["id"].as_str().unwrap()).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = json(response).await;
        let fields: Vec<_> = body.as_object().unwrap().keys().cloned().collect();
        assert_eq!(fields, ["asset"]);
        let mut asset = body["asset"].clone();
        assert!(asset["facets"].is_array());
        assert_eq!(asset["media_type"], "image/png");
        assert_eq!(asset["processing_messages"], serde_json::json!([]));
        for field in ["facets", "processing_messages"] {
            asset.as_object_mut().unwrap().remove(field);
        }
        assert_eq!(asset, listed);
        assert_eq!(listed["processing"], "satisfied");
    }

    impl Instance {
        /// The Asset `GET /api/assets/{id}` returns for a new upload of
        /// `bytes` as `name`.
        async fn read_upload(&self, name: &str, bytes: &[u8]) -> Value {
            let (id, _) = self.uploaded_ids(name, bytes).await;
            let response = self.read(&id).await;
            assert_eq!(response.status(), StatusCode::OK);
            json(response).await["asset"].clone()
        }
    }

    #[tokio::test]
    async fn get_asset_gives_a_png_its_media_type() {
        let instance = Instance::new().await;
        let asset = instance.read_upload("nebula.png", PNG).await;
        assert_eq!(asset["media_type"], "image/png");
    }

    #[tokio::test]
    async fn get_asset_gives_a_jpeg_its_media_type() {
        let instance = Instance::new().await;
        let asset = instance.read_upload("nebula.jpg", JPEG).await;
        assert_eq!(asset["media_type"], "image/jpeg");
    }

    #[tokio::test]
    async fn get_asset_gives_png_bytes_named_jpg_the_png_media_type() {
        let instance = Instance::new().await;
        let asset = instance.read_upload("m31.jpg", PNG).await;
        assert_eq!(asset["media_type"], "image/png");
        let dimensions: Vec<_> = asset["facets"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|facet| facet["name"] != "image.file-size")
            .map(|facet| (facet["name"].clone(), facet["value"].clone()))
            .collect();
        assert_eq!(
            dimensions,
            [
                (serde_json::json!("image.height"), serde_json::json!(24)),
                (serde_json::json!("image.width"), serde_json::json!(32)),
            ]
        );
    }

    #[tokio::test]
    async fn media_type_is_in_the_upload_body_and_the_list_without_facets_or_messages() {
        let instance = Instance::new().await;
        let uploaded = json(instance.upload("nebula.png", PNG).await).await;
        let listed = json(instance.list().await).await;
        assert_eq!(listed["assets"][0]["id"], uploaded["asset"]["id"]);
        for entry in [&uploaded["asset"], &listed["assets"][0]] {
            assert_eq!(entry["media_type"], "image/png", "{entry}");
            assert!(entry.get("facets").is_none(), "{entry}");
            assert!(entry.get("processing_messages").is_none(), "{entry}");
        }
    }

    #[tokio::test]
    async fn a_repeat_uploads_answer_carries_the_media_type() {
        let instance = Instance::new().await;
        instance.upload_settled("nebula.png", PNG).await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let found = json(response).await;
        assert_eq!(found["asset"]["media_type"], "image/png");
        assert!(found["asset"].get("facets").is_none());
    }

    #[tokio::test]
    async fn a_frame_in_the_list_has_its_media_type() {
        let instance = Instance::new().await;
        instance.upload_settled("m42.fits", FRAME).await;
        let listed = json(instance.list().await).await["assets"][0].clone();
        assert_eq!(listed["name"], "m42.fits");
        assert_eq!(listed["media_type"], "image/fits");
        assert_eq!(listed["preview_url"], Value::Null);
        assert_eq!(listed["processing"], "satisfied");
    }

    #[tokio::test]
    async fn get_asset_returns_the_file_size_without_provenance() {
        let instance = Instance::new().await;
        let uploaded = json(
            instance
                .upload_settled("nebula.png", &png_of_size(1_234_567))
                .await,
        )
        .await;
        let response = instance
            .read(uploaded["asset"]["id"].as_str().unwrap())
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            json(response).await["asset"]["facets"],
            upload_facets(1_234_567)
        );
    }

    #[tokio::test]
    async fn get_asset_with_no_facets_has_an_empty_list() {
        let instance = Instance::with_library(|library| library.with_goal_operators(vec![])).await;
        let uploaded = json(instance.upload_settled("nebula.png", PNG).await).await;
        let response = instance
            .read(uploaded["asset"]["id"].as_str().unwrap())
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            json(response).await["asset"]["facets"],
            serde_json::json!([])
        );
    }

    /// Values of the Asset and its current version are listed by name, then
    /// write time, then id, each with its own schema version's label and
    /// unit; a value of another version is not.
    #[tokio::test]
    async fn get_asset_orders_facets_and_reads_each_with_its_own_schema() {
        let instance = Instance::with_library(|library| library.with_goal_operators(vec![])).await;
        let uploaded = json(instance.upload_settled("nebula.png", PNG).await).await;
        let asset = uploaded["asset"]["id"].as_str().unwrap().to_owned();
        let version = uploaded["asset"]["current_version_id"]
            .as_str()
            .unwrap()
            .to_owned();
        instance
            .execute(&format!(
                "INSERT INTO public.asset_versions (id, asset_id, content_hash, byte_size, media_type, source_id, source_version, ingested_at) \
                 SELECT '00000000-0000-4000-8000-0000000000f1', asset_id, content_hash, byte_size, media_type, source_id, source_version, ingested_at \
                 FROM public.asset_versions WHERE id = '{version}';
                 INSERT INTO public.operation_runs (id, operator_id, operator_version, asset_version_id, actor_user_id, status, started_at, ended_at) \
                 SELECT '00000000-0000-4000-8000-0000000000e1', 'test.op', '1', '{version}', id, 'succeeded', now(), now() FROM public.users;
                 INSERT INTO public.operation_runs (id, operator_id, operator_version, asset_version_id, actor_user_id, status, started_at, ended_at) \
                 SELECT '00000000-0000-4000-8000-0000000000e2', 'test.op', '1', '00000000-0000-4000-8000-0000000000f1', id, 'succeeded', now(), now() FROM public.users;
                 INSERT INTO public.facet_schemas VALUES \
                   ('test.b', 1, 'test', 'B one', 'count', 'px', 'asset_version'), \
                   ('test.b', 2, 'test', 'B two', 'count', 'mm', 'asset_version'), \
                   ('test.a', 1, 'test', 'A', 'count', '', 'asset');
                 INSERT INTO public.facet_values (id, facet, schema_version, asset_id, asset_version_id, value, producer_id, producer_version, run_id, written_at) VALUES \
                   ('00000000-0000-4000-8000-000000000003', 'test.b', 2, NULL, '{version}', '3', 'test.op', '1', '00000000-0000-4000-8000-0000000000e1', '2026-01-02T00:00:00Z'), \
                   ('00000000-0000-4000-8000-000000000002', 'test.b', 1, NULL, '{version}', '2', 'test.op', '1', '00000000-0000-4000-8000-0000000000e1', '2026-01-01T00:00:00Z'), \
                   ('00000000-0000-4000-8000-000000000005', 'test.b', 1, NULL, '{version}', '5', 'test.op', '1', '00000000-0000-4000-8000-0000000000e1', '2026-01-02T00:00:00Z'), \
                   ('00000000-0000-4000-8000-000000000001', 'test.a', 1, '{asset}', NULL, '1', 'test.op', '1', '00000000-0000-4000-8000-0000000000e1', '2026-01-03T00:00:00Z'), \
                   ('00000000-0000-4000-8000-000000000009', 'test.b', 1, NULL, '00000000-0000-4000-8000-0000000000f1', '9', 'test.op', '1', '00000000-0000-4000-8000-0000000000e2', '2026-01-01T00:00:00Z');"
            ))
            .await;
        let response = instance.read(&asset).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            json(response).await["asset"]["facets"],
            serde_json::json!([
                {"name": "test.a", "label": "A", "type": "count", "value": 1, "unit": ""},
                {"name": "test.b", "label": "B one", "type": "count", "value": 2, "unit": "px"},
                {"name": "test.b", "label": "B two", "type": "count", "value": 3, "unit": "mm"},
                {"name": "test.b", "label": "B one", "type": "count", "value": 5, "unit": "px"},
            ])
        );
    }

    #[tokio::test]
    async fn get_asset_of_an_unknown_or_malformed_id_is_404() {
        let instance = Instance::new().await;
        instance.upload("nebula.png", PNG).await;
        for id in ["00000000-0000-4000-8000-000000000000", "not-an-id"] {
            let response = instance.read(id).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{id}");
            let body = body_text(response).await;
            assert!(
                !body.contains("nebula") && !body.contains("facets"),
                "{id}: {body}"
            );
        }
    }

    #[tokio::test]
    async fn get_asset_answers_503_when_the_database_fails_after_the_session_check() {
        for broken in ["assets", "facet_values"] {
            let instance = Instance::new().await;
            let uploaded = json(instance.upload("nebula.png", PNG).await).await;
            instance
                .execute(&format!("ALTER TABLE public.{broken} RENAME TO moved_away"))
                .await;
            let response = instance
                .read(uploaded["asset"]["id"].as_str().unwrap())
                .await;
            assert_eq!(
                response.status(),
                StatusCode::SERVICE_UNAVAILABLE,
                "{broken}"
            );
            assert_eq!(
                body_text(response).await,
                r#"{"error":"the library is unavailable; try again later"}"#,
                "{broken}"
            );
        }
    }

    #[tokio::test]
    async fn get_asset_without_a_valid_session_answers_401_with_no_metadata() {
        for (case, sql) in INVALID_SESSIONS {
            let instance = Instance::new().await;
            let uploaded = json(instance.upload("nebula.png", PNG).await).await;
            let cookie = match sql {
                Some(sql) => Some(instance.with_session(sql).await),
                None => None,
            };
            let id = uploaded["asset"]["id"].as_str().unwrap();
            let response = instance.get(&format!("/api/assets/{id}"), cookie).await;
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{case}");
            let body = body_text(response).await;
            assert!(
                !body.contains("nebula") && !body.contains("facets"),
                "{case}: {body}"
            );
        }
    }

    #[tokio::test]
    async fn get_asset_from_another_origin_is_not_refused() {
        let instance = Instance::new().await;
        let uploaded = json(instance.upload("nebula.png", PNG).await).await;
        let id = uploaded["asset"]["id"].as_str().unwrap();
        let request = Request::get(format!("/api/assets/{id}"))
            .header(header::COOKIE, &instance.cookie)
            .header(header::HOST, "photos.example")
            .header(header::ORIGIN, "https://elsewhere.example")
            .body(Body::empty())
            .unwrap();
        assert_eq!(instance.send(request).await.status(), StatusCode::OK);
    }
}

mod upload_run {
    use super::*;

    /// An Operator `test.op` that writes `test.size`, run by `script`.
    struct Scripted(fn(&mut AssetContext<'_>) -> Result<(), OperatorError>);
    impl Operator for Scripted {
        fn id(&self) -> &str {
            "test.op"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn writes(&self) -> &[&str] {
            &["test.size"]
        }
        fn accepts(&self) -> &[&str] {
            &["image/png", "image/jpeg"]
        }
        fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
            (self.0)(context)
        }
    }

    /// Upload `nebula.png` to a server whose goal runs `script`; check the
    /// 201, wait for the goal, and check the body against the library
    /// list; answer the Asset's id.
    async fn uploaded(instance: &Instance) -> String {
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let mut body = json(response).await;
        assert_eq!(body["asset"]["processing"], "pending");
        instance.settle().await;
        let mut listed = json(instance.list().await).await["assets"].clone();
        // Only the goal's state moved on since the answer.
        listed[0].as_object_mut().unwrap().remove("processing");
        body["asset"].as_object_mut().unwrap().remove("processing");
        assert_eq!(listed, serde_json::json!([body["asset"]]));
        body["asset"]["id"].as_str().unwrap().to_owned()
    }

    async fn facets(instance: &Instance, id: &str) -> Value {
        let response = instance
            .get(&format!("/api/assets/{id}"), Some(&instance.cookie))
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        json(response).await["asset"]["facets"].clone()
    }

    /// The one run's status and reason.
    async fn run(instance: &Instance) -> (String, Option<String>) {
        let mut conn = PgConnection::connect_with(&instance.db.options)
            .await
            .unwrap();
        sqlx::query_as("SELECT status, reason FROM public.operation_runs")
            .fetch_one(&mut conn)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn upload_run_that_fails_still_answers_201() {
        let instance = Instance::with_library(running(Scripted(|_| {
            Err(OperatorError::Failed("could not read the header".into()))
        })))
        .await;
        let id = uploaded(&instance).await;
        assert_eq!(facets(&instance, &id).await, serde_json::json!([]));
        assert_eq!(
            run(&instance).await,
            ("failed".into(), Some("could not read the header".into()))
        );
        let line = format!("test.op run failed for asset {id}: could not read the header");
        assert!(instance.logged().contains(&line), "{:?}", instance.logged());
    }

    #[tokio::test]
    async fn upload_run_whose_operator_panics_still_answers_201() {
        let instance =
            Instance::with_library(running(Scripted(|_| panic!("the operator broke")))).await;
        let id = uploaded(&instance).await;
        assert_eq!(
            run(&instance).await,
            ("failed".into(), Some("the operator stopped".into()))
        );
        // The server answers the next request.
        assert_eq!(facets(&instance, &id).await, serde_json::json!([]));
        assert_eq!(instance.list().await.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn upload_run_whose_proposal_is_refused_still_answers_201() {
        let instance = Instance::with_library(running(Scripted(|context| {
            context
                .propose_facet("test.size", FacetValue::Integer(-1))
                .map_err(|_| OperatorError::Failed("proposal".into()))
        })))
        .await;
        let id = uploaded(&instance).await;
        assert_eq!(facets(&instance, &id).await, serde_json::json!([]));
        let (status, reason) = run(&instance).await;
        assert_eq!(status, "failed");
        assert!(reason.unwrap().contains("test.size"));
    }

    #[tokio::test]
    async fn upload_run_whose_first_insert_is_refused_still_answers_201() {
        let instance = Instance::new().await;
        instance
            .execute("ALTER TABLE public.operation_runs ADD CONSTRAINT refuse_all CHECK (false)")
            .await;
        let id = uploaded(&instance).await;
        assert_eq!(instance.rows().await, 2);
        assert_eq!(facets(&instance, &id).await, serde_json::json!([]));
        assert_not_recorded(
            &instance,
            &id,
            &["image.measure-file-size", "image.read-header"],
        );
    }

    /// Every update of a run is refused, so core cannot record or read back
    /// how it ended: the outcome is unknown, and only the answer and the log
    /// line are certain.
    #[tokio::test]
    async fn upload_run_whose_outcome_is_unknown_still_answers_201() {
        let instance = Instance::new().await;
        instance
            .execute(
                "CREATE FUNCTION public.refuse_update() RETURNS trigger LANGUAGE plpgsql \
                 AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$; \
                 CREATE TRIGGER refuse_update BEFORE UPDATE ON public.operation_runs \
                 FOR EACH ROW EXECUTE FUNCTION public.refuse_update();",
            )
            .await;
        let response = instance.upload_settled("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let id = json(response).await["asset"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(instance.rows().await, 2);
        assert_not_recorded(
            &instance,
            &id,
            &["image.measure-file-size", "image.read-header"],
        );
    }

    /// The log has a `<operator> run not recorded for asset <id>:` line for
    /// each of `operators`.
    fn assert_not_recorded(instance: &Instance, id: &str, operators: &[&str]) {
        let logged = instance.logged();
        for operator in operators {
            let prefix = format!("{operator} run not recorded for asset {id}:");
            assert!(
                logged.iter().any(|line| line.starts_with(&prefix)),
                "{prefix} {logged:?}"
            );
        }
    }

    /// 1,000 bytes that start with the JPEG signature: the Source accepts
    /// them, and the header Operator cannot read a frame header.
    fn start_of_a_jpeg() -> Vec<u8> {
        let mut bytes =
            b"\xff\xd8\xff\xe0\x00\x10JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00".to_vec();
        bytes.resize(1_000, 0);
        bytes
    }

    /// Every run of the Asset's version, by Operator id: its status and
    /// reason.
    async fn runs(instance: &Instance) -> Vec<(String, String, Option<String>)> {
        let mut conn = PgConnection::connect_with(&instance.db.options)
            .await
            .unwrap();
        sqlx::query_as(
            "SELECT operator_id, status, reason FROM public.operation_runs ORDER BY operator_id",
        )
        .fetch_all(&mut conn)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn upload_run_of_an_unreadable_header_still_records_the_file_size() {
        let instance = Instance::new().await;
        let (id, _) = instance.uploaded_ids("m31.jpg", &start_of_a_jpeg()).await;
        assert_eq!(
            instance.facets_of(&id).await,
            serde_json::json!([upload_facets(1_000)[0]])
        );
        assert_eq!(
            runs(&instance).await,
            [
                (
                    "image.make-preview".into(),
                    "failed".into(),
                    Some("the JPEG image could not be decoded".into())
                ),
                ("image.measure-file-size".into(), "succeeded".into(), None),
                (
                    "image.read-header".into(),
                    "failed".into(),
                    Some("the JPEG header could not be read".into())
                ),
            ]
        );
        let line = format!(
            "image.read-header run failed for asset {id}: the JPEG header could not be read"
        );
        assert!(instance.logged().contains(&line), "{:?}", instance.logged());
    }

    #[tokio::test]
    async fn upload_run_of_an_unreadable_header_whose_outcome_cannot_be_recorded_answers_201() {
        let instance = Instance::new().await;
        instance
            .execute(
                "CREATE FUNCTION public.refuse_update() RETURNS trigger LANGUAGE plpgsql \
                 AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$; \
                 CREATE TRIGGER refuse_update BEFORE UPDATE ON public.operation_runs \
                 FOR EACH ROW EXECUTE FUNCTION public.refuse_update();",
            )
            .await;
        let (id, _) = instance.uploaded_ids("m31.jpg", &start_of_a_jpeg()).await;
        assert_eq!(instance.rows().await, 2);
        let header_values: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM public.facet_values \
             WHERE facet IN ('image.width', 'image.height')",
        )
        .fetch_one(
            &mut PgConnection::connect_with(&instance.db.options)
                .await
                .unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(header_values, 0);
        let header_run = runs(&instance)
            .await
            .into_iter()
            .find(|run| run.0 == "image.read-header")
            .unwrap();
        assert_eq!((header_run.1.as_str(), header_run.2), ("running", None));
        assert_not_recorded(&instance, &id, &["image.read-header"]);
    }

    #[tokio::test]
    async fn upload_run_of_the_file_size_that_fails_still_records_the_header() {
        let instance = Instance::new().await;
        instance
            .execute(
                "CREATE FUNCTION public.refuse_file_size() RETURNS trigger LANGUAGE plpgsql \
                 AS $$ BEGIN \
                   IF NEW.facet = 'image.file-size' THEN RAISE EXCEPTION 'refused'; END IF; \
                   RETURN NEW; \
                 END $$; \
                 CREATE TRIGGER refuse_file_size BEFORE INSERT ON public.facet_values \
                 FOR EACH ROW EXECUTE FUNCTION public.refuse_file_size();",
            )
            .await;
        let (id, _) = instance.uploaded_ids("nebula.png", PNG).await;
        assert_eq!(
            instance.facets_of(&id).await,
            serde_json::json!(upload_facets(PNG.len()).as_array().unwrap()[1..])
        );
        assert_eq!(
            runs(&instance).await,
            [
                ("image.make-preview".into(), "succeeded".into(), None),
                (
                    "image.measure-file-size".into(),
                    "failed".into(),
                    Some("the values could not be stored".into())
                ),
                ("image.read-header".into(), "succeeded".into(), None),
            ]
        );
        let line = format!(
            "image.measure-file-size run failed for asset {id}: the values could not be stored"
        );
        assert!(instance.logged().contains(&line), "{:?}", instance.logged());
    }
}

mod preview_upload {
    use super::*;
    use tiff::{Image, Tiff};

    /// An 8-bit RGB TIFF of `width` by `height`.
    fn rgb_tiff(width: u64, height: u64) -> Vec<u8> {
        Tiff::classic(vec![Image::rgb8(width, height, |x, y| {
            [(x % 256) as u8, (y % 256) as u8, 90]
        })])
        .bytes()
    }

    /// An 8-bit CMYK TIFF of 800 by 600, which gets no preview.
    fn cmyk_tiff() -> Vec<u8> {
        Tiff::classic(vec![Image::chunky(
            800,
            600,
            8,
            4,
            5,
            vec![40; 800 * 600 * 4],
        )])
        .bytes()
    }

    /// Every run, in the order the runs started: its Operator, status,
    /// reason, actor and whether it ended no earlier than the run before.
    async fn runs_in_order(instance: &Instance) -> Vec<(String, String, Option<String>, i64)> {
        let mut conn = PgConnection::connect_with(&instance.db.options)
            .await
            .unwrap();
        let in_order: bool = sqlx::query_scalar(
            "SELECT coalesce(bool_and(ended_at >= previous), true) FROM ( \
             SELECT ended_at, lag(ended_at) OVER (ORDER BY started_at, ended_at) AS previous \
             FROM public.operation_runs) r WHERE previous IS NOT NULL",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap();
        assert!(in_order, "a run ended before the run started before it");
        sqlx::query_as(
            "SELECT operator_id, status, reason, actor_user_id FROM public.operation_runs \
             ORDER BY started_at, ended_at",
        )
        .fetch_all(&mut conn)
        .await
        .unwrap()
    }

    async fn uploader(instance: &Instance) -> i64 {
        instance
            .count("SELECT id FROM public.users WHERE username = 'sam'")
            .await
    }

    #[tokio::test]
    async fn upload_of_an_8_bit_rgb_tiff_gets_its_preview() {
        let instance = Instance::new().await;
        let response = instance.upload("m31.tif", &rgb_tiff(800, 600)).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let asset = json(response).await["asset"].clone();
        let id = asset["id"].as_str().unwrap();
        assert_eq!(asset["preview_url"], Value::Null);
        instance.settle().await;
        let sam = uploader(&instance).await;
        let previews: Vec<_> = runs_in_order(&instance)
            .await
            .into_iter()
            .filter(|run| run.0 == MAKE_PREVIEW)
            .collect();
        assert_eq!(
            previews,
            [(MAKE_PREVIEW.to_owned(), "succeeded".to_owned(), None, sam)]
        );
        let read = json(
            instance
                .get(&format!("/api/assets/{id}"), Some(&instance.cookie))
                .await,
        )
        .await;
        assert_eq!(read["asset"]["media_type"], "image/tiff");
        assert_eq!(
            read["asset"]["preview_url"],
            format!("/api/assets/{id}/preview")
        );
        let facts: Vec<(String, i64)> = read["asset"]["facets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["name"].as_str().unwrap().to_owned(),
                    f["value"].as_i64().unwrap(),
                )
            })
            .filter(|(name, _)| name != "image.file-size")
            .collect();
        assert_eq!(
            facts,
            [
                ("image.height".to_owned(), 600),
                ("image.width".to_owned(), 800)
            ]
        );
    }

    #[tokio::test]
    async fn upload_of_a_png_a_jpeg_and_a_tiff_runs_each_upload_operator_once_in_order() {
        for (name, bytes) in [
            ("nebula.png", PNG.to_vec()),
            ("nebula.jpg", JPEG.to_vec()),
            ("m31.tif", rgb_tiff(64, 48)),
        ] {
            let instance = Instance::new().await;
            assert_eq!(
                instance.upload_settled(name, &bytes).await.status(),
                StatusCode::CREATED
            );
            let operators: Vec<(String, String)> = runs_in_order(&instance)
                .await
                .into_iter()
                .map(|run| (run.0, run.1))
                .collect();
            assert_eq!(
                operators,
                [FILE_SIZE, READ_HEADER, MAKE_PREVIEW]
                    .map(|o| (o.to_owned(), "succeeded".to_owned())),
                "{name}"
            );
        }
    }

    #[tokio::test]
    async fn upload_of_nebula_png_gets_a_jpeg_preview_with_no_runs_of_its_own() {
        let instance = Instance::new().await;
        instance.upload_settled("nebula.png", PNG).await;
        let mut conn = PgConnection::connect_with(&instance.db.options)
            .await
            .unwrap();
        let (media_type, hash): (String, String) = sqlx::query_as(
            "SELECT v.media_type, v.content_hash FROM public.asset_lineage l \
             JOIN public.asset_versions v ON v.id = l.output_version_id",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap();
        assert_eq!(media_type, "image/jpeg");
        let path = instance
            .storage()
            .join("store")
            .join(&hash[..2])
            .join(&hash[2..4])
            .join(&hash);
        assert_eq!(&std::fs::read(path).unwrap()[..2], [0xff, 0xd8]);
        let preview_runs = instance
            .count(
                "SELECT count(*) FROM public.operation_runs r \
                 JOIN public.asset_lineage l ON l.output_version_id = r.asset_version_id",
            )
            .await;
        assert_eq!(preview_runs, 0);
        let preview_facts = instance
            .count(
                "SELECT count(*) FROM public.facet_values f \
                 JOIN public.asset_lineage l ON l.output_version_id = f.asset_version_id",
            )
            .await;
        assert_eq!(preview_facts, 0);
        let previews_of_previews = instance
            .count(
                "SELECT count(*) FROM public.asset_lineage a \
                 JOIN public.asset_lineage b ON b.input_version_id = a.output_version_id",
            )
            .await;
        assert_eq!(previews_of_previews, 0);
    }

    #[tokio::test]
    async fn upload_of_a_cmyk_tiff_answers_201_with_no_preview_and_a_failed_run() {
        let instance = Instance::new().await;
        let response = instance.upload("m31.tif", &cmyk_tiff()).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let first = json(response).await["asset"].clone();
        assert_eq!(first["preview_url"], Value::Null);
        instance.settle().await;
        let listed = json(instance.list().await).await["assets"][0].clone();
        assert_eq!(listed["preview_url"], Value::Null);
        let preview = runs_in_order(&instance)
            .await
            .into_iter()
            .find(|run| run.0 == MAKE_PREVIEW)
            .unwrap();
        assert_eq!(
            (preview.1.as_str(), preview.2.as_deref()),
            ("failed", Some("the TIFF image type is not supported"))
        );
        let again = instance.upload("again.tif", &cmyk_tiff()).await;
        assert_eq!(again.status(), StatusCode::CONFLICT);
        let found = json(again).await["asset"].clone();
        assert_eq!(found, listed);
        assert_eq!(found["id"], first["id"]);
        assert_eq!(found["preview_url"], Value::Null);
    }

    #[tokio::test]
    async fn upload_of_the_same_bytes_again_runs_nothing_and_answers_the_first_preview_url() {
        let instance = Instance::new().await;
        instance.upload_settled("nebula.png", PNG).await;
        let first = json(instance.list().await).await["assets"][0].clone();
        let runs = instance
            .count("SELECT count(*) FROM public.operation_runs")
            .await;
        let response = instance.upload("copy.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let found = json(response).await["asset"].clone();
        assert_eq!(found["preview_url"], first["preview_url"]);
        assert!(found["preview_url"].is_string());
        assert_eq!(
            instance
                .count("SELECT count(*) FROM public.operation_runs")
                .await,
            runs
        );
        assert_eq!(instance.derived_rows().await, 3);
    }

    const REFUSAL: &str = "only PNG, JPEG, TIFF and FITS files are supported";

    #[tokio::test]
    async fn refused_gif_svg_empty_and_text_answer_415_naming_every_format() {
        let instance = Instance::new().await;
        for (name, bytes) in [
            ("nebula.gif", &b"GIF89a\x01\x00\x01\x00\x00\x00\x00;"[..]),
            ("nebula.svg", b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
            ("empty.tif", b""),
            ("nebula.tif", b"plain text, not a TIFF"),
            ("m42.fits", b"plain text, not a FITS file"),
        ] {
            let response = instance.upload(name, bytes).await;
            assert_eq!(
                response.status(),
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "{name}"
            );
            assert_eq!(
                json(response).await,
                serde_json::json!({
                    "error": format!("unsupported format: {REFUSAL}"),
                    "reason": REFUSAL,
                }),
                "{name}"
            );
        }
        assert_eq!(instance.rows().await, 0);
        assert!(instance.store_files().is_empty());
    }

    /// The lines of `path`, or none before it exists.
    fn lines(path: &Path) -> usize {
        std::fs::read_to_string(path).map_or(0, |text| text.lines().count())
    }

    #[tokio::test]
    async fn upload_previews_run_one_at_a_time() {
        let scratch = Dir::new();
        let launches = scratch.0.join("launches");
        let release = scratch.0.join("release");
        // A helper that logs its launch, waits for `release`, then answers
        // its input as the preview's bytes.
        let script = format!(
            "echo launched >> '{}'; while [ ! -f '{}' ]; do sleep 0.05; done; exec cat",
            launches.display(),
            release.display()
        );
        let runner = Arc::new(WorkerRunner::new(WorkerCommand {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into(), "worker".into()],
        }));
        let shared = runner.clone();
        let instance = Instance::with_library(move |library| library.with_previews(shared)).await;
        // Neither upload waits for a preview.
        let first = instance.upload("nebula.png", PNG).await;
        assert_eq!(first.status(), StatusCode::CREATED);
        let deadline = tokio::time::Instant::now() + SECONDS;
        while lines(&launches) < 1 {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the first helper never started"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let second = instance.upload("nebula.jpg", JPEG).await;
        assert_eq!(second.status(), StatusCode::CREATED);
        // The second goal waits for the first: none of its runs starts.
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(
            instance
                .count("SELECT count(*) FROM public.operation_runs WHERE operator_id = 'image.read-header'")
                .await,
            1
        );
        assert_eq!(
            runner.copies_begun(),
            1,
            "the second preview copied its input"
        );
        assert_eq!(lines(&launches), 1, "the second helper launched");
        std::fs::write(&release, b"").unwrap();
        instance.settle().await;
        let listed = json(instance.list().await).await;
        for entry in listed["assets"].as_array().unwrap() {
            assert!(entry["preview_url"].is_string(), "{entry}");
        }
        assert_eq!(runner.copies_begun(), 2);
        assert_eq!(lines(&launches), 2);
    }
}

/// Upload offers each file to every registered Source in turn, and a
/// refusal names the formats of the Sources registered.
mod source_order {
    use super::*;
    use sidereal_plugin_abi::{AssetProposal, Source, SourceError};
    use std::sync::atomic::AtomicUsize;

    #[derive(Clone, Copy)]
    enum Does {
        Accept,
        Refuse,
        CannotRunYet,
        Fail,
    }

    /// A test Source that does the same with every file and counts its
    /// runs.
    struct Test {
        id: &'static str,
        formats: &'static [&'static str],
        does: Does,
        runs: Arc<AtomicUsize>,
    }
    impl Source for Test {
        fn id(&self) -> &str {
            self.id
        }
        fn version(&self) -> &str {
            "1"
        }
        fn formats(&self) -> &[&str] {
            self.formats
        }
        fn run(&self, context: &mut AssetContext<'_>) -> Result<(), SourceError> {
            self.runs.fetch_add(1, Ordering::SeqCst);
            match self.does {
                Does::Accept => context
                    .propose_asset(AssetProposal::new("image", "image/png"))
                    .map_err(|_| SourceError::Failed("proposal".into())),
                Does::Refuse => Err(SourceError::Refused("not today".into())),
                Does::CannotRunYet => Err(SourceError::Unsupported),
                Does::Fail => Err(SourceError::Failed("broke".into())),
            }
        }
    }

    /// A server whose Registry holds only `sources`, registered outside any
    /// pack in this order, and each Source's run count.
    async fn serving(
        sources: &[(&'static str, &'static [&'static str], Does)],
    ) -> (Instance, Vec<Arc<AtomicUsize>>) {
        let mut registry = Registry::new();
        let mut counts = Vec::new();
        for &(id, formats, does) in sources {
            let runs = Arc::new(AtomicUsize::new(0));
            counts.push(runs.clone());
            registry.register_source(Box::new(Test {
                id,
                formats,
                does,
                runs,
            }));
        }
        let instance = Instance::with_library(|library| {
            library
                .with_registry(registry)
                .with_goal_operators(Vec::new())
        })
        .await;
        (instance, counts)
    }

    fn runs(counts: &[Arc<AtomicUsize>]) -> Vec<usize> {
        counts.iter().map(|c| c.load(Ordering::SeqCst)).collect()
    }

    impl Instance {
        /// The Source the one original's version names.
        async fn provenance(&self) -> String {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            sqlx::query_scalar(
                "SELECT v.source_id FROM public.asset_versions v \
                 JOIN public.assets a ON a.id = v.asset_id WHERE a.origin = 'source'",
            )
            .fetch_one(&mut conn)
            .await
            .unwrap()
        }
    }

    #[tokio::test]
    async fn a_refusal_passes_the_file_on() {
        let (instance, counts) = serving(&[
            ("test.refuses", &[], Does::Refuse),
            ("test.accepts", &[], Does::Accept),
        ])
        .await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(instance.provenance().await, "test.accepts");
        assert_eq!(runs(&counts), [1, 1]);
    }

    #[tokio::test]
    async fn the_first_source_that_accepts_decides() {
        let (instance, counts) = serving(&[
            ("test.first", &[], Does::Accept),
            ("test.second", &[], Does::Accept),
        ])
        .await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(instance.provenance().await, "test.first");
        assert_eq!(runs(&counts), [1, 0]);
    }

    #[tokio::test]
    async fn a_source_that_fails_stops_the_upload_with_503() {
        let (instance, counts) = serving(&[
            ("test.fails", &[], Does::Fail),
            ("test.accepts", &[], Does::Accept),
        ])
        .await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            json(response).await,
            serde_json::json!({ "error": "the upload could not be saved; try again later" })
        );
        assert_eq!(runs(&counts), [1, 0]);
        assert_eq!(instance.rows().await, 0);
        assert!(instance.store_files().is_empty());
    }

    #[tokio::test]
    async fn a_source_that_cannot_run_yet_is_passed_over() {
        let (instance, counts) = serving(&[
            ("test.later", &[], Does::CannotRunYet),
            ("test.accepts", &[], Does::Accept),
        ])
        .await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        assert_eq!(instance.provenance().await, "test.accepts");
        assert_eq!(runs(&counts), [1, 1]);
    }

    /// Upload `nebula.png` to a server of `sources`, each of which refuses
    /// it, and check the 415 answer gives `reason`.
    async fn refused_with(sources: &[(&'static str, &'static [&'static str], Does)], reason: &str) {
        let (instance, counts) = serving(sources).await;
        let response = instance.upload("nebula.png", PNG).await;
        assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(
            json(response).await,
            serde_json::json!({
                "error": format!("unsupported format: {reason}"),
                "reason": reason,
            })
        );
        assert!(runs(&counts).iter().all(|&n| n == 1));
        assert_eq!(instance.rows().await, 0);
    }

    #[tokio::test]
    async fn a_refusal_names_the_one_format_of_the_one_source() {
        refused_with(
            &[("test.fits", &["FITS"], Does::Refuse)],
            "only FITS files are supported",
        )
        .await;
    }

    #[tokio::test]
    async fn a_refusal_names_no_format_when_no_source_names_one() {
        refused_with(
            &[("test.silent", &[], Does::Refuse)],
            "no file format is supported",
        )
        .await;
    }

    #[tokio::test]
    async fn a_refusal_names_each_format_of_a_source_registered_on_its_own() {
        refused_with(
            &[("test.both", &["PNG", "FITS"], Does::Refuse)],
            "only PNG and FITS files are supported",
        )
        .await;
    }

    #[tokio::test]
    async fn a_refusal_names_a_format_two_sources_give_once() {
        refused_with(
            &[
                ("test.images", &["PNG", "JPEG"], Does::Refuse),
                ("test.jpeg", &["JPEG"], Does::Refuse),
            ],
            "only PNG and JPEG files are supported",
        )
        .await;
    }

    #[tokio::test]
    async fn a_refusal_joins_three_names_with_commas_and_a_last_and() {
        refused_with(
            &[
                ("test.png", &["PNG"], Does::Refuse),
                ("test.more", &["JPEG", "FITS"], Does::CannotRunYet),
            ],
            "only PNG, JPEG and FITS files are supported",
        )
        .await;
    }
}

/// The production server sends each file to the pack that recognises it.
mod fits_upload {
    use super::*;

    impl Instance {
        /// The Source the version of the original named `name` names.
        async fn provenance_of(&self, name: &str) -> String {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            sqlx::query_scalar(
                "SELECT v.source_id FROM public.asset_versions v \
                 JOIN public.assets a ON a.id = v.asset_id \
                 WHERE a.origin = 'source' AND a.name = $1",
            )
            .bind(name)
            .fetch_one(&mut conn)
            .await
            .unwrap()
        }
    }

    #[tokio::test]
    async fn each_file_reaches_the_pack_that_recognises_it() {
        let instance = Instance::new().await;
        for (name, bytes) in [("nebula.png", PNG), ("m42.fits", FRAME)] {
            let response = instance.upload(name, bytes).await;
            assert_eq!(response.status(), StatusCode::CREATED, "{name}");
        }
        assert_eq!(
            instance.provenance_of("nebula.png").await,
            "image.manual-upload"
        );
        assert_eq!(instance.provenance_of("m42.fits").await, "astro.fits");
    }

    #[tokio::test]
    async fn a_frame_named_like_a_png_is_still_a_frame() {
        let instance = Instance::new().await;
        // `upload` sends the client type image/png.
        let (id, _) = instance.uploaded_ids("nebula.png", FRAME).await;
        assert_eq!(instance.read_asset(&id).await["media_type"], "image/fits");
        assert_eq!(instance.provenance_of("nebula.png").await, "astro.fits");
    }

    impl Instance {
        /// Each run over `version`: its Operator, outcome and user.
        async fn runs_over(&self, version: &str) -> Vec<(String, String, String)> {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            sqlx::query_as(
                "SELECT r.operator_id, r.status, u.username FROM public.operation_runs r \
                 JOIN public.users u ON u.id = r.actor_user_id \
                 WHERE r.asset_version_id = $1::uuid ORDER BY r.started_at, r.id",
            )
            .bind(version)
            .fetch_all(&mut conn)
            .await
            .unwrap()
        }

        /// The producer and its version of `version`'s value of `facet`.
        async fn producer_of(&self, version: &str, facet: &str) -> (String, String) {
            let mut conn = PgConnection::connect_with(&self.db.options).await.unwrap();
            sqlx::query_as(
                "SELECT producer_id, producer_version FROM public.facet_values \
                 WHERE asset_version_id = $1::uuid AND facet = $2",
            )
            .bind(version)
            .bind(facet)
            .fetch_one(&mut conn)
            .await
            .unwrap()
        }
    }

    /// The sample frame with its `NAXIS` value changed from 2 to 1, so its
    /// header cannot give a width and a height.
    fn one_axis_frame() -> Vec<u8> {
        let mut bytes = FRAME.to_vec();
        let naxis_value = 2 * 80 + 29;
        assert_eq!(&bytes[2 * 80..2 * 80 + 8], b"NAXIS   ");
        assert_eq!(bytes[naxis_value], b'2');
        bytes[naxis_value] = b'1';
        bytes
    }

    fn astro(operator: &str) -> (String, String) {
        (operator.to_owned(), env!("CARGO_PKG_VERSION").to_owned())
    }

    #[tokio::test]
    async fn a_frames_upload_records_its_file_size_through_the_astro_pack() {
        let instance = Instance::new().await;
        let (id, version) = instance.uploaded_ids("m42.fits", FRAME).await;
        let asset = instance.read_asset(&id).await;
        assert_eq!(asset["media_type"], "image/fits");
        assert_eq!(
            asset["facets"],
            serde_json::json!([
                {"name": "image.file-size", "label": "File size", "type": "count", "value": 5760, "unit": "bytes"},
                {"name": "image.height", "label": "Height", "type": "count", "value": 8, "unit": "pixels"},
                {"name": "image.width", "label": "Width", "type": "count", "value": 8, "unit": "pixels"}
            ])
        );
        assert_eq!(asset["preview_url"], Value::Null);
        assert_eq!(asset["processing"], "satisfied");
        assert_eq!(
            instance.producer_of(&version, "image.file-size").await,
            astro("astro.measure-file-size")
        );
        assert_eq!(
            instance.runs_over(&version).await,
            [
                (
                    "astro.measure-file-size".to_owned(),
                    "succeeded".to_owned(),
                    "sam".to_owned()
                ),
                (
                    "astro.read-header".to_owned(),
                    "succeeded".to_owned(),
                    "sam".to_owned()
                )
            ]
        );
    }

    #[tokio::test]
    async fn a_frames_upload_records_its_width_and_height_through_the_astro_pack() {
        let instance = Instance::new().await;
        let (_, version) = instance.uploaded_ids("m42.fits", FRAME).await;
        for facet in ["image.width", "image.height"] {
            assert_eq!(
                instance.producer_of(&version, facet).await,
                astro("astro.read-header"),
                "{facet}"
            );
        }
    }

    #[tokio::test]
    async fn a_frame_whose_header_cannot_be_read_needs_attention() {
        let instance = Instance::new().await;
        let response = instance.upload("bad.fits", &one_axis_frame()).await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let id = json(response).await["asset"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        instance.settle().await;
        let asset = instance.read_asset(&id).await;
        assert_eq!(asset["processing"], "needs_attention");
        assert_eq!(
            asset["processing_messages"],
            serde_json::json!(["the FITS header could not be read"])
        );
        assert_eq!(
            asset["facets"],
            serde_json::json!([
                {"name": "image.file-size", "label": "File size", "type": "count", "value": 5760, "unit": "bytes"}
            ])
        );
    }

    /// The sample frame with these fixed-format cards added after its axis
    /// cards, before its `END` card. Each card is 80 bytes, and the header
    /// keeps one block, so the frame is still 5,760 bytes.
    fn frame_with(cards: &[(&str, &str)]) -> Vec<u8> {
        let end = 5 * 80;
        assert_eq!(&FRAME[end..end + 8], b"END     ");
        let mut header = FRAME[..end].to_vec();
        for (keyword, value) in cards {
            let line = format!("{:<80}", format!("{keyword:<8}= {value:>20}"));
            assert_eq!(line.len(), 80, "{line}");
            header.extend(line.into_bytes());
        }
        header.extend(format!("{:<80}", "END").into_bytes());
        assert!(header.len() <= 2880);
        header.resize(2880, b' ');
        header.extend_from_slice(&FRAME[2880..]);
        header
    }

    /// The entry of `facets` named `name`, if there is one.
    fn entry<'a>(facets: &'a Value, name: &str) -> Option<&'a Value> {
        facets
            .as_array()
            .unwrap()
            .iter()
            .find(|facet| facet["name"] == name)
    }

    #[tokio::test]
    async fn a_frames_upload_records_its_exposure_facts() {
        let instance = Instance::new().await;
        let light = frame_with(&[
            ("EXPTIME", "300.0"),
            ("CCD-TEMP", "-9.899999618530273"),
            ("GAIN", "100"),
            ("OFFSET", "50"),
        ]);
        assert_eq!(light.len(), 5760);
        let (id, version) = instance.uploaded_ids("light.fits", &light).await;
        let asset = instance.read_asset(&id).await;
        assert_eq!(asset["processing"], "satisfied");
        let facets = &asset["facets"];
        let names: Vec<_> = facets
            .as_array()
            .unwrap()
            .iter()
            .map(|facet| facet["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "astro.fits.exposure-time",
                "astro.fits.gain",
                "astro.fits.offset",
                "astro.fits.sensor-temperature",
                "image.file-size",
                "image.height",
                "image.width"
            ]
        );
        assert_eq!(
            entry(facets, "astro.fits.sensor-temperature").unwrap(),
            &serde_json::json!({
                "name": "astro.fits.sensor-temperature",
                "label": "Sensor temperature",
                "type": "decimal",
                "value": -9.899999618530273,
                "unit": "°C"
            })
        );
        for (name, label, value, unit) in [
            (
                "astro.fits.exposure-time",
                "Exposure time",
                300.0,
                "seconds",
            ),
            ("astro.fits.gain", "Gain", 100.0, ""),
            ("astro.fits.offset", "Offset", 50.0, ""),
        ] {
            let facet = entry(facets, name).unwrap();
            assert_eq!(facet["label"], label, "{name}");
            assert_eq!(facet["type"], "decimal", "{name}");
            assert_eq!(facet["value"].as_f64(), Some(value), "{name}");
            assert_eq!(facet["unit"], unit, "{name}");
            assert_eq!(facet.as_object().unwrap().len(), 5, "{name}: {facet}");
        }
        for (name, value) in [("image.height", 8), ("image.width", 8)] {
            assert_eq!(entry(facets, name).unwrap()["value"], value, "{name}");
        }
        for facet in [
            "astro.fits.exposure-time",
            "astro.fits.sensor-temperature",
            "astro.fits.gain",
            "astro.fits.offset",
        ] {
            assert_eq!(
                instance.producer_of(&version, facet).await,
                astro("astro.read-header"),
                "{facet}"
            );
        }
    }

    #[tokio::test]
    async fn a_frame_with_an_unusable_exposure_value_is_still_satisfied() {
        let instance = Instance::new().await;
        let light = frame_with(&[("GAIN", "'high'"), ("OFFSET", "50")]);
        let (id, _) = instance.uploaded_ids("light.fits", &light).await;
        let asset = instance.read_asset(&id).await;
        assert_eq!(asset["processing"], "satisfied");
        assert_eq!(asset["processing_messages"], serde_json::json!([]));
        let facets = &asset["facets"];
        assert_eq!(
            entry(facets, "astro.fits.offset").unwrap()["value"].as_f64(),
            Some(50.0)
        );
        assert_eq!(entry(facets, "astro.fits.gain"), None);
        for (name, value) in [("image.height", 8), ("image.width", 8)] {
            assert_eq!(entry(facets, name).unwrap()["value"], value, "{name}");
        }
    }

    /// The sample frame with free-format `keyword = value` cards added after
    /// its axis cards, before its `END` card. Each card is 80 bytes and the
    /// header stays in one 2,880-byte block, so the frame is 5,760 bytes.
    fn frame_with_values(cards: &[(&str, &str)]) -> Vec<u8> {
        let end = 5 * 80;
        assert_eq!(&FRAME[end..end + 8], b"END     ");
        let mut header = FRAME[..end].to_vec();
        for (keyword, value) in cards {
            let line = format!("{keyword:<8}= {value:<70}");
            assert_eq!(line.len(), 80, "{line}");
            header.extend(line.into_bytes());
        }
        header.extend(format!("{:<80}", "END").into_bytes());
        assert!(header.len() <= 2880);
        header.resize(2880, b' ');
        header.extend_from_slice(&FRAME[2880..]);
        header
    }

    #[tokio::test]
    async fn a_frames_upload_records_its_capture_facts() {
        let instance = Instance::new().await;
        let light = frame_with_values(&[
            ("FILTER", "'Ha'"),
            ("OBJECT", "'M 31'"),
            ("IMAGETYP", "'Light Frame'"),
            ("INSTRUME", "'ZWO ASI2600MM Pro'"),
            ("DATE-OBS", "'2026-12-19T21:04:33.12'"),
        ]);
        assert_eq!(light.len(), 5760);
        let (id, version) = instance.uploaded_ids("light.fits", &light).await;
        let asset = instance.read_asset(&id).await;
        assert_eq!(asset["processing"], "satisfied");
        assert_eq!(
            asset["facets"],
            serde_json::json!([
                {"name": "astro.fits.camera", "label": "Camera", "type": "text", "value": "ZWO ASI2600MM Pro", "unit": ""},
                {"name": "astro.fits.capture-time", "label": "Capture time", "type": "timestamp", "value": "2026-12-19T21:04:33.120Z", "unit": ""},
                {"name": "astro.fits.filter", "label": "Filter", "type": "text", "value": "Ha", "unit": ""},
                {"name": "astro.fits.frame-type", "label": "Frame type", "type": "text", "value": "Light Frame", "unit": ""},
                {"name": "astro.fits.object", "label": "Object", "type": "text", "value": "M 31", "unit": ""},
                {"name": "image.file-size", "label": "File size", "type": "count", "value": 5760, "unit": "bytes"},
                {"name": "image.height", "label": "Height", "type": "count", "value": 8, "unit": "pixels"},
                {"name": "image.width", "label": "Width", "type": "count", "value": 8, "unit": "pixels"}
            ])
        );
        for facet in [
            "astro.fits.camera",
            "astro.fits.capture-time",
            "astro.fits.filter",
            "astro.fits.frame-type",
            "astro.fits.object",
        ] {
            assert_eq!(
                instance.producer_of(&version, facet).await,
                astro("astro.read-header"),
                "{facet}"
            );
        }
    }

    #[tokio::test]
    async fn a_frame_with_unusable_capture_values_is_still_satisfied() {
        let instance = Instance::new().await;
        let light = frame_with_values(&[
            ("FILTER", "Ha"),
            ("DATE-OBS", "'19/12/26'"),
            ("OBJECT", "'M 31'"),
        ]);
        let (id, _) = instance.uploaded_ids("light.fits", &light).await;
        let asset = instance.read_asset(&id).await;
        assert_eq!(asset["processing"], "satisfied");
        assert_eq!(asset["processing_messages"], serde_json::json!([]));
        let facets = &asset["facets"];
        assert_eq!(
            entry(facets, "astro.fits.object").unwrap(),
            &serde_json::json!({
                "name": "astro.fits.object",
                "label": "Object",
                "type": "text",
                "value": "M 31",
                "unit": ""
            })
        );
        assert_eq!(entry(facets, "astro.fits.filter"), None);
        assert_eq!(entry(facets, "astro.fits.capture-time"), None);
        for (name, value) in [
            ("image.file-size", 5760),
            ("image.height", 8),
            ("image.width", 8),
        ] {
            assert_eq!(entry(facets, name).unwrap()["value"], value, "{name}");
        }
    }

    #[tokio::test]
    async fn a_text_facet_with_quotes_and_markup_reads_back_exact_text() {
        let instance = Instance::new().await;
        let light = frame_with_values(&[("OBJECT", "'O''Brien \"M 31\" <b>'")]);
        let (id, _) = instance.uploaded_ids("light.fits", &light).await;
        let asset = instance.read_asset(&id).await;
        let object = entry(&asset["facets"], "astro.fits.object").unwrap();
        assert_eq!(object["type"], "text");
        assert_eq!(object["value"], "O'Brien \"M 31\" <b>");
    }

    #[tokio::test]
    async fn a_timestamp_facet_on_a_whole_second_and_in_an_early_year() {
        let instance = Instance::new().await;
        for (name, date_obs, expected) in [
            (
                "whole.fits",
                "'2026-12-19T21:04:33'",
                "2026-12-19T21:04:33.000Z",
            ),
            (
                "early.fits",
                "'0001-01-01T00:00:00'",
                "0001-01-01T00:00:00.000Z",
            ),
        ] {
            let light = frame_with_values(&[("DATE-OBS", date_obs)]);
            let (id, _) = instance.uploaded_ids(name, &light).await;
            let asset = instance.read_asset(&id).await;
            let capture = entry(&asset["facets"], "astro.fits.capture-time").unwrap();
            assert_eq!(capture["type"], "timestamp", "{name}");
            assert_eq!(capture["value"], expected, "{name}");
        }
    }

    #[tokio::test]
    async fn a_pngs_upload_runs_no_astro_operator() {
        let instance = Instance::new().await;
        let (id, version) = instance.uploaded_ids("nebula.png", PNG).await;
        let operators: Vec<String> = instance
            .runs_over(&version)
            .await
            .into_iter()
            .map(|run| run.0)
            .collect();
        assert_eq!(
            operators,
            [
                "image.measure-file-size",
                "image.read-header",
                "image.make-preview"
            ]
        );
        assert_eq!(
            instance.producer_of(&version, "image.file-size").await.0,
            "image.measure-file-size"
        );
        assert_eq!(
            instance.producer_of(&version, "image.width").await.0,
            "image.read-header"
        );
        assert_eq!(instance.read_asset(&id).await["processing"], "satisfied");
    }
}
