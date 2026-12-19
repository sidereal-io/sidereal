//! The Asset routes. They sit behind the same origin check and session guard
//! as every other `/api` route (`access::routes`).
//!
//! Upload streams one multipart field into core's staging in bounded chunks,
//! then core runs the manual-upload Source, publishes the object and commits
//! the Asset with its `processed` goal, or finds the original that already
//! holds the bytes (409). The upload answers once that commit ends; the
//! server's worker then runs the goal's file-size, header and preview
//! Operators (`processing`). Every refusal has a fixed body, apart from the
//! Source's own reason for refusing a file, so no path or driver error
//! reaches a client; the operational log names the cause.
use crate::access::Log;
use crate::announce::Announcer;
use crate::preview::{WorkerCommand, WorkerRunner};
use crate::processing::Worker;
use axum::{
    body::{Body, BodyDataStream, Bytes},
    extract::{
        multipart::MultipartError, DefaultBodyLimit, FromRequest, Multipart, Path, Request, State,
    },
    http::{
        header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
        StatusCode,
    },
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::{Stream, StreamExt};
use http_body_util::LengthLimitError;
use serde_json::{json, Value};
use sidereal_core::{
    access::User,
    assets::{AssetRecord, VersionRecord},
    database::Database,
    goals::GoalPlan,
    ingest::{ingest, IngestError, IngestRequest, Ingested},
    storage::objects::{ObjectStore, StageError, Staged, Staging, MAX_UPLOAD_BYTES},
};
use sidereal_pack_astro::AstroPack;
use sidereal_pack_astro::FILE_SIZE as FRAME_FILE_SIZE;
use sidereal_pack_astro::READ_HEADER as FRAME_READ_HEADER;
use sidereal_pack_image::{ImagePack, FILE_SIZE, MAKE_PREVIEW, READ_HEADER};
use sidereal_plugin_abi::Registry;
use std::{
    convert::Infallible,
    io::Read,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    task::{Context, Poll},
};
use tower_http::limit::RequestBodyLimitLayer;

/// The most bytes one upload request may hold, multipart framing and any
/// epilogue included: the 100 MiB file plus 1 MiB.
pub const TRANSPORT_LIMIT: usize = 105_906_176;

/// The processing goal each new original's version gets: its file size,
/// its header and its preview. Each pack's Operators run over the media
/// types they accept; the others count as done.
pub const PROCESSED: &str = "processed";

/// Staged writes go to disk in chunks of about this size.
const WRITE_CHUNK: usize = 1024 * 1024;

/// Turns an opened object into the reader an original or a preview is
/// streamed from.
pub type OriginalReader = Arc<dyn Fn(std::fs::File) -> Box<dyn Read + Send> + Send + Sync>;

/// What the Asset routes work with: the object store, when the server has
/// managed storage, the Registry of every compiled-in pack, the goal plan
/// that the worker carries out for each new original's version, and that
/// worker.
#[derive(Clone)]
pub struct Library {
    objects: Option<ObjectStore>,
    registry: Arc<Registry>,
    plan: Arc<GoalPlan>,
    reader: OriginalReader,
    /// Runs every preview, one at a time, in the preview helper.
    previews: Arc<WorkerRunner>,
    worker: Arc<Worker>,
    /// Carries each Asset message to every open events socket.
    announcer: Announcer,
}

impl Library {
    /// The production Registry, with `objects` when `storage.root` is set.
    ///
    /// # Panics
    ///
    /// When a compiled-in pack is refused. That is a build defect, which
    /// the server's unit tests find before any start.
    pub fn new(objects: Option<ObjectStore>) -> Self {
        let command = WorkerCommand::beside_current_exe().unwrap_or_else(|_| WorkerCommand {
            program: WorkerCommand::HELPER.into(),
            args: Vec::new(),
        });
        let previews = Arc::new(WorkerRunner::new(command));
        Self {
            objects,
            registry: Arc::new(production_registry(&previews)),
            plan: Arc::new(GoalPlan {
                name: PROCESSED.to_owned(),
                operators: vec![
                    FILE_SIZE.to_owned(),
                    FRAME_FILE_SIZE.to_owned(),
                    READ_HEADER.to_owned(),
                    FRAME_READ_HEADER.to_owned(),
                    MAKE_PREVIEW.to_owned(),
                ],
            }),
            reader: Arc::new(|file| Box::new(file)),
            previews,
            worker: Arc::default(),
            announcer: Announcer::default(),
        }
    }

    /// The goal the worker carries out for each new original's version.
    pub fn plan(&self) -> &GoalPlan {
        &self.plan
    }

    pub(crate) fn plan_handle(&self) -> Arc<GoalPlan> {
        self.plan.clone()
    }

    pub(crate) fn objects(&self) -> Option<ObjectStore> {
        self.objects.clone()
    }

    pub(crate) fn registry(&self) -> Arc<Registry> {
        self.registry.clone()
    }

    pub(crate) fn worker(&self) -> Arc<Worker> {
        self.worker.clone()
    }

    /// The broadcast that carries this library's Asset messages to every
    /// open events socket.
    pub fn announcer(&self) -> Announcer {
        self.announcer.clone()
    }

    /// Whether the worker is claiming or carrying out a goal now.
    #[doc(hidden)]
    pub fn holds_goal(&self) -> bool {
        self.worker.holds_goal()
    }

    /// Stop the worker and the goal it carries out at once, as a stopped
    /// process would.
    #[doc(hidden)]
    pub fn stop_worker(&self) {
        self.worker.stop();
    }

    /// The runner that makes this library's previews.
    #[doc(hidden)]
    pub fn previews(&self) -> Arc<WorkerRunner> {
        self.previews.clone()
    }

    /// Make previews with `runner`, in place of the helper beside the
    /// server's executable, and rebuild the production Registry around it.
    #[doc(hidden)]
    pub fn with_previews(self, runner: Arc<WorkerRunner>) -> Self {
        Self {
            registry: Arc::new(production_registry(&runner)),
            previews: runner,
            ..self
        }
    }

    /// Use `registry` in place of the production one, so a test can register
    /// its own Operators.
    #[doc(hidden)]
    pub fn with_registry(self, registry: Registry) -> Self {
        Self {
            registry: Arc::new(registry),
            ..self
        }
    }

    /// Carry out `operators`, in order, for each goal, in place of the
    /// file-size, header and preview Operators.
    #[doc(hidden)]
    pub fn with_goal_operators(self, operators: Vec<String>) -> Self {
        Self {
            plan: Arc::new(GoalPlan {
                name: self.plan.name.clone(),
                operators,
            }),
            ..self
        }
    }

    /// Read originals through `reader`, so a test can make a read fail
    /// after the response has started.
    #[doc(hidden)]
    pub fn with_original_reader(self, reader: OriginalReader) -> Self {
        Self { reader, ..self }
    }
}

#[derive(Clone)]
struct Assets {
    database: Database,
    library: Library,
    log: Log,
}

/// The Asset routes, to be merged before the access layers.
pub(crate) fn routes(database: Database, library: Library, log: Log) -> Router<Database> {
    Router::new()
        .route(
            "/api/assets",
            post(upload)
                // Content-Length is checked before the body is read; the
                // extractor limit covers a body without one.
                .layer::<_, Infallible>(DefaultBodyLimit::max(TRANSPORT_LIMIT))
                .layer::<_, Infallible>(RequestBodyLimitLayer::new(TRANSPORT_LIMIT))
                .get(list),
        )
        .route("/api/assets/{id}", get(read))
        .route("/api/assets/{id}/original", get(original))
        .route("/api/assets/{id}/preview", get(preview))
        .with_state(Assets {
            database,
            library,
            log,
        })
}

/// The Registry of every compiled-in pack, with the image pack's previews
/// made by `previews`. The image pack registers first, so upload offers a
/// file to its Source first and the refusal names PNG, JPEG and TIFF
/// before FITS.
fn production_registry(previews: &Arc<WorkerRunner>) -> Registry {
    let images = ImagePack::new(previews.clone());
    let mut registry = Registry::new();
    for pack in [&images as &dyn sidereal_plugin_abi::Pack, &AstroPack] {
        if let Err(error) = registry.register_pack(pack) {
            panic!("a compiled-in pack was refused: {error}");
        }
    }
    registry
}

/// One Asset as the API shows it. `media_type` is its current version's,
/// as its Source recognised it from the bytes; `preview_url` is `null` when
/// that version has no preview; `processing` is the state of that
/// version's goal.
pub(crate) fn entry(record: &AssetRecord) -> Value {
    json!({
        "id": record.id.to_string(),
        "kind": record.kind,
        "name": record.name,
        "current_version_id": record.current_version_id.to_string(),
        "media_type": record.version.media_type,
        "original_url": format!("/api/assets/{}/original", record.id),
        "preview_url": record
            .has_preview
            .then(|| format!("/api/assets/{}/preview", record.id)),
        "processing": record.processing.as_str(),
    })
}

/// Every committed Asset. A database failure is 503, never an empty list.
async fn list(State(assets): State<Assets>) -> Response {
    match assets.database.assets(&assets.library.plan.name).await {
        Ok(records) => {
            let entries: Vec<Value> = records.iter().map(entry).collect();
            Json(json!({ "assets": entries })).into_response()
        }
        Err(error) => {
            assets.log.line(&format!("library listing failed: {error}"));
            unavailable()
        }
    }
}

/// One Asset's list entry with the facet values of the Asset and its
/// current version, and its goal's messages: the reasons of the
/// runs that failed when the goal needs attention, and none otherwise.
/// A database failure is 503, so it never reads as a missing Asset or as an
/// Asset with no facets.
async fn read(State(assets): State<Assets>, Path(id): Path<String>) -> Response {
    let Ok(id) = uuid::Uuid::try_parse(&id) else {
        return not_found();
    };
    let failed = |error: &dyn std::fmt::Display| {
        assets.log.line(&format!("asset read failed: {error}"));
        unavailable()
    };
    let record = match assets.database.asset(id, &assets.library.plan.name).await {
        Ok(Some(record)) => record,
        Ok(None) => return not_found(),
        Err(error) => return failed(&error),
    };
    let facets = match assets
        .database
        .facets(record.id, record.current_version_id)
        .await
    {
        Ok(facets) => facets,
        Err(error) => return failed(&error),
    };
    let mut asset = entry(&record);
    asset["processing_messages"] = json!(record.processing_messages);
    asset["facets"] = facets
        .iter()
        .map(|facet| {
            json!({
                "name": facet.name,
                "label": facet.label,
                "type": facet.value_type(),
                "value": facet.json_value(),
                "unit": facet.unit,
            })
        })
        .collect();
    Json(json!({ "asset": asset })).into_response()
}

/// The bytes stored at the current version's hash path. Every failure found
/// before the response starts is 503; a read that fails later ends the body
/// early, so the client never receives a complete 200. A derived Asset's id
/// is 404.
async fn original(State(assets): State<Assets>, Path(id): Path<String>) -> Response {
    let Ok(id) = uuid::Uuid::try_parse(&id) else {
        return not_found();
    };
    let version = match assets.database.asset(id, &assets.library.plan.name).await {
        Ok(Some(record)) => record.version,
        Ok(None) => return not_found(),
        Err(error) => {
            assets.log.line(&format!("original lookup failed: {error}"));
            return unavailable();
        }
    };
    stream(&assets, id, &version, "original").await
}

/// The bytes of the preview of the current version, as `original` streams
/// an original. An unknown id, a derived Asset's id and an original with no
/// preview are 404.
async fn preview(State(assets): State<Assets>, Path(id): Path<String>) -> Response {
    let Ok(id) = uuid::Uuid::try_parse(&id) else {
        return not_found();
    };
    let version = match assets.database.preview(id).await {
        Ok(Some(version)) => version,
        Ok(None) => return not_found(),
        Err(error) => {
            assets.log.line(&format!("preview lookup failed: {error}"));
            return unavailable();
        }
    };
    stream(&assets, id, &version, "preview").await
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Json(json!({ "error": "not found" }))).into_response()
}

/// Stream the object of `version`, the `what` of Asset `id`, with its media
/// type, `nosniff` and `no-store`. Every failure found before the response
/// starts is 503; a read that fails later ends the body early.
async fn stream(assets: &Assets, id: uuid::Uuid, version: &VersionRecord, what: &str) -> Response {
    // An Asset is found first, so an unknown id is 404 even without storage.
    let Some(objects) = assets.library.objects.clone() else {
        return unavailable();
    };
    let hash = version.content_hash.clone();
    let opened = tokio::task::spawn_blocking(move || objects.open_object(&hash)).await;
    let (file, size) = match opened {
        Ok(Ok(opened)) => opened,
        Ok(Err(error)) => {
            assets
                .log
                .line(&format!("{what} unavailable for asset {id}: {error}"));
            return unavailable();
        }
        Err(_) => return unavailable(),
    };
    let reader = (assets.library.reader)(file);
    let log = assets.log.clone();
    let what = what.to_owned();
    let chunks = futures_util::stream::unfold(Some(reader), move |reader| {
        let log = log.clone();
        let what = what.clone();
        async move {
            let mut reader = reader?;
            let read = tokio::task::spawn_blocking(move || {
                let mut buf = vec![0; 64 * 1024];
                let read = reader.read(&mut buf);
                (reader, buf, read)
            })
            .await;
            match read {
                Ok((_, _, Ok(0))) => None,
                Ok((reader, mut buf, Ok(n))) => {
                    buf.truncate(n);
                    Some((Ok(Bytes::from(buf)), Some(reader)))
                }
                Ok((_, _, Err(error))) => {
                    log.line(&format!("{what} read failed for asset {id}: {error}"));
                    Some((Err(error), None))
                }
                Err(_) => Some((Err(std::io::Error::other("the read task stopped")), None)),
            }
        }
    });
    (
        [
            (CONTENT_TYPE, version.media_type.clone()),
            (CONTENT_LENGTH, size.to_string()),
            (X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            (CACHE_CONTROL, "no-store".to_owned()),
        ],
        Body::from_stream(chunks),
    )
        .into_response()
}

/// The fixed answer for a library read the database could not serve.
fn unavailable() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({ "error": "the library is unavailable; try again later" })),
    )
        .into_response()
}

/// Every refusal an upload can get, each with a fixed message, apart from
/// the reason for a file that no Source accepts.
#[derive(Debug)]
enum UploadError {
    Malformed,
    TooLarge,
    /// No Source accepted the file. The reason, from the Registry, names
    /// every format the Sources recognise; the server keeps no list.
    Unsupported(String),
    NoStorage,
    Failed,
}

impl IntoResponse for UploadError {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Self::Malformed => (
                StatusCode::BAD_REQUEST,
                "invalid upload: send one file, with a file name, in a multipart field named file",
            ),
            Self::TooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "the file is larger than the 100 MiB limit",
            ),
            Self::Unsupported(reason) => {
                let body = json!({
                    "error": format!("unsupported format: {reason}"),
                    "reason": reason,
                });
                return (StatusCode::UNSUPPORTED_MEDIA_TYPE, Json(body)).into_response();
            }
            Self::NoStorage => (
                StatusCode::SERVICE_UNAVAILABLE,
                "storage unavailable: this server has no managed storage",
            ),
            Self::Failed => (
                StatusCode::SERVICE_UNAVAILABLE,
                "the upload could not be saved; try again later",
            ),
        };
        (status, Json(json!({ "error": error }))).into_response()
    }
}

fn multipart_error(error: MultipartError) -> UploadError {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE || past_limit(&error) {
        UploadError::TooLarge
    } else {
        UploadError::Malformed
    }
}

/// Whether `error`, or any error it wraps, is the transport limit's.
fn past_limit(error: &(dyn std::error::Error + 'static)) -> bool {
    let mut next = Some(error);
    while let Some(error) = next {
        if error.is::<LengthLimitError>() {
            return true;
        }
        next = error.source();
    }
    false
}

/// The request body, shared by the multipart reader and the epilogue drain
/// that follows it. The lock is held only while one chunk is polled.
#[derive(Clone)]
struct SharedBody(Arc<Mutex<BodyDataStream>>);

impl Stream for SharedBody {
    type Item = Result<Bytes, axum::BoxError>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let mut body = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // The inner error is passed on unwrapped, so the multipart reader
        // still finds the transport limit's error one level down.
        body.poll_next_unpin(cx)
            .map(|chunk| chunk.map(|chunk| chunk.map_err(axum::Error::into_inner)))
    }
}

/// Read the epilogue after the closing delimiter, ignoring its bytes, so
/// that a body past the transport limit gets 413 even without
/// Content-Length. Any other error there leaves the complete file as it is.
async fn drain(mut body: SharedBody) -> Result<(), UploadError> {
    while let Some(chunk) = body.next().await {
        if let Err(error) = chunk {
            return if past_limit(error.as_ref()) {
                Err(UploadError::TooLarge)
            } else {
                Ok(())
            };
        }
    }
    Ok(())
}

/// Marks the ingest cancelled when the request's future is dropped, as when
/// the client goes away, so nothing is published after that.
struct CancelOnDrop(Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

async fn upload(
    State(assets): State<Assets>,
    request: Request,
) -> Result<(StatusCode, Json<Value>), UploadError> {
    let objects = assets
        .library
        .objects
        .clone()
        .ok_or(UploadError::NoStorage)?;
    // The session guard put the signed-in user here; the run records them.
    let actor = request
        .extensions()
        .get::<User>()
        .map(|user| user.id)
        .ok_or(UploadError::Failed)?;
    let (parts, body) = request.into_parts();
    let body = SharedBody(Arc::new(Mutex::new(body.into_data_stream())));
    let request = Request::from_parts(parts, Body::from_stream(body.clone()));
    let mut multipart = Multipart::from_request(request, &())
        .await
        .map_err(|_| UploadError::Malformed)?;
    let mut field = multipart
        .next_field()
        .await
        .map_err(multipart_error)?
        .ok_or(UploadError::Malformed)?;
    let name = match (field.name(), field.file_name()) {
        (Some("file"), Some(name)) if !name.is_empty() => name.to_owned(),
        _ => return Err(UploadError::Malformed),
    };
    let failed = |error: &dyn std::fmt::Display| {
        assets.log.line(&format!("upload failed: {error}"));
        UploadError::Failed
    };
    let staging = blocking(move || objects.begin())
        .await?
        .map_err(|e| failed(&e))?;
    let mut staging = Some(staging);
    let mut pending = Vec::with_capacity(WRITE_CHUNK);
    let mut total: u64 = 0;
    while let Some(chunk) = field.chunk().await.map_err(multipart_error)? {
        total += chunk.len() as u64;
        if total > MAX_UPLOAD_BYTES {
            return Err(UploadError::TooLarge);
        }
        pending.extend_from_slice(&chunk);
        if pending.len() >= WRITE_CHUNK {
            staging = Some(
                write(
                    staging.take().unwrap(),
                    std::mem::take(&mut pending),
                    &failed,
                )
                .await?,
            );
        }
    }
    let staging = write(staging.take().unwrap(), pending, &failed).await?;
    // The field holds the reader's lock until it is dropped.
    drop(field);
    // The file is complete only once the closing delimiter arrives; any
    // other field before it refuses the whole upload.
    if multipart
        .next_field()
        .await
        .map_err(multipart_error)?
        .is_some()
    {
        return Err(UploadError::Malformed);
    }
    drop(multipart);
    drain(body).await?;
    let staged = blocking(move || staging.finish())
        .await?
        .map_err(|e| failed(&e))?;
    let cancelled = Arc::new(AtomicBool::new(false));
    let _cancel = CancelOnDrop(cancelled.clone());
    // One task saves the Asset and its goal, then wakes the worker. A
    // spawned task keeps running when the request is dropped, so once it has
    // started, a client that goes away stops neither the commit nor the
    // wake.
    let task = tokio::spawn(save(assets.clone(), actor, name, staged, cancelled));
    match task.await {
        // Built from the committed record, whose goal is `pending`, even
        // when the worker has already taken it.
        Ok(Ok(Ingested::Created(record))) => Ok((
            StatusCode::CREATED,
            Json(json!({ "asset": entry(&record) })),
        )),
        // The bytes are already in the library: not a failure, so no log.
        Ok(Ok(Ingested::Found(record))) => Ok((
            StatusCode::CONFLICT,
            Json(json!({ "asset": entry(&record) })),
        )),
        Ok(Err(IngestError::Refused(reason))) => Err(UploadError::Unsupported(reason)),
        Ok(Err(IngestError::EmptyName)) => Err(UploadError::Malformed),
        Ok(Err(error)) => Err(failed(&error)),
        Err(_) => Err(failed(&"the upload task stopped")),
    }
}

/// Ingest `staged`, recording a new Asset's `processed` goal as asked for by
/// `actor`, then wake the worker. The wake follows the end of the Asset's
/// transaction whatever it answered: a commit that succeeded but reported
/// an error still leaves a goal to carry out, and a wake that finds none
/// costs one claim. `cancelled` reaches ingest only. A repeat upload runs
/// nothing and changes no goal. A new original's Asset message is asked
/// for here, in the spawned task, so a client that goes away does not stop
/// it.
async fn save(
    assets: Assets,
    actor: i64,
    name: String,
    staged: Staged,
    cancelled: Arc<AtomicBool>,
) -> Result<Ingested, IngestError> {
    let objects = assets
        .library
        .objects
        .as_ref()
        .expect("checked before staging");
    let ingested = ingest(
        &assets.database,
        objects,
        assets.library.registry.clone(),
        IngestRequest {
            name: &name,
            goal: &assets.library.plan.name,
            actor: Some(actor),
        },
        staged,
        cancelled,
    )
    .await;
    // Ask for the new original's message after its commit and before the
    // wake, so its read comes before any the worker asks for. A repeat, a
    // refusal or an error announces nothing.
    if let Ok(Ingested::Created(record)) = &ingested {
        assets
            .library
            .announcer
            .request(&assets.library.plan.name, record.id);
    }
    assets.library.worker.wake();
    ingested
}

/// Write `bytes` to staging on a blocking worker.
async fn write(
    mut staging: Staging,
    bytes: Vec<u8>,
    failed: &impl Fn(&dyn std::fmt::Display) -> UploadError,
) -> Result<Staging, UploadError> {
    let (staging, written) = blocking(move || {
        let written = staging.write(&bytes);
        (staging, written)
    })
    .await?;
    match written {
        Ok(()) => Ok(staging),
        Err(StageError::TooLarge) => Err(UploadError::TooLarge),
        Err(StageError::Storage(error)) => Err(failed(&error)),
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, UploadError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| UploadError::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_processed_goal_runs_the_file_size_header_and_preview_operators() {
        let library = Library::new(None);
        assert!(library.registry.operator(FILE_SIZE).is_some());
        assert!(library.registry.operator(FRAME_FILE_SIZE).is_some());
        assert!(library.registry.operator(READ_HEADER).is_some());
        assert!(library.registry.operator(FRAME_READ_HEADER).is_some());
        assert!(library.registry.operator(MAKE_PREVIEW).is_some());
        assert!(library
            .registry
            .source(sidereal_pack_image::MANUAL_UPLOAD)
            .is_some());
        assert_eq!(library.plan().name, "processed");
        assert_eq!(
            library.plan().operators,
            [
                "image.measure-file-size",
                "astro.measure-file-size",
                "image.read-header",
                "astro.read-header",
                "image.make-preview"
            ]
        );
    }

    /// The astro pack writes the image pack's facet under a name of its
    /// own, so a rename of one must reach the other.
    #[test]
    fn both_packs_name_the_same_file_size_facet() {
        assert_eq!(
            sidereal_pack_astro::FILE_SIZE_FACET,
            sidereal_pack_image::FILE_SIZE_FACET
        );
    }

    /// The astro pack writes the image pack's dimension facets under names
    /// of its own, so a rename of one must reach the other.
    #[test]
    fn both_packs_name_the_same_dimension_facets() {
        assert_eq!(
            sidereal_pack_astro::WIDTH_FACET,
            sidereal_pack_image::WIDTH_FACET
        );
        assert_eq!(
            sidereal_pack_astro::HEIGHT_FACET,
            sidereal_pack_image::HEIGHT_FACET
        );
    }

    #[test]
    fn the_image_pack_registers_before_the_astro_pack() {
        let library = Library::new(None);
        assert_eq!(
            library.registry.source_ids(),
            ["image.manual-upload", "astro.fits"]
        );
        assert_eq!(
            library.registry.refusal(),
            "only PNG, JPEG, TIFF and FITS files are supported"
        );
    }
}
