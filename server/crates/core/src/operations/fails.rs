//! A run that does not finish cleanly is recorded `failed` with a reason
//! that is never empty and holds no zero character, and stores no value.
use super::fixture::*;
use super::*;
use sidereal_plugin_abi::{AssetContext, AssetProposal, FacetValue, Operator, OperatorError};
use std::{
    io::Write,
    os::unix::fs::{FileExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{atomic::Ordering, OnceLock},
};

/// Register `test.op`, writing `test.size`, with `script`; run it once over
/// a new version; answer the failed run's reason after checking that no
/// value was stored.
async fn failed_with(script: fn(&mut AssetContext<'_>) -> Result<(), OperatorError>) -> String {
    let fixture = Fixture::new(move |r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], script));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let outcome = fixture.run(&version).await.unwrap();
    let reason = fixture.failed_reason().await;
    assert_eq!(outcome, RunOutcome::Failed(reason.clone()));
    assert!(fixture.values().await.is_empty());
    reason
}

fn size(context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
    context
        .propose_facet("test.size", FacetValue::Integer(3))
        .map_err(|_| OperatorError::Failed("proposal".into()))
}

#[tokio::test]
async fn the_operators_failure_reason_is_recorded() {
    let reason = failed_with(|c| {
        size(c)?;
        Err(OperatorError::Failed("could not read the header".into()))
    })
    .await;
    assert_eq!(reason, "could not read the header");
}

#[tokio::test]
async fn an_empty_failure_reason_is_recorded_as_no_reason() {
    let reason = failed_with(|_| Err(OperatorError::Failed(String::new()))).await;
    assert_eq!(reason, "the operator gave no reason");
}

#[tokio::test]
async fn a_zero_character_is_removed_from_the_reason() {
    let reason = failed_with(|_| Err(OperatorError::Failed("bad\0header".into()))).await;
    assert_eq!(reason, "badheader");
    let reason = failed_with(|_| Err(OperatorError::Failed("\0".into()))).await;
    assert_eq!(reason, "the operator gave no reason");
}

#[tokio::test]
async fn a_proposed_name_with_a_zero_character_is_named_without_it() {
    let reason = failed_with(|c| {
        c.propose_facet("test.\0x", FacetValue::Integer(1))
            .map_err(|_| OperatorError::Failed("proposal".into()))
    })
    .await;
    assert!(reason.contains("test.x"), "{reason}");
    assert!(!reason.contains('\0'));
}

#[tokio::test]
async fn an_unsupported_operator_is_recorded() {
    let reason = failed_with(|_| Err(OperatorError::Unsupported)).await;
    assert_eq!(reason, "the operator cannot run yet");
}

#[tokio::test]
async fn a_panic_is_recorded_as_the_operator_stopped() {
    let reason = failed_with(|c| {
        size(c)?;
        panic!("the operator broke")
    })
    .await;
    assert_eq!(reason, "the operator stopped");
}

/// Proposes a valid value, then the host cancels the run.
struct CancelledAfterProposing(Arc<AtomicBool>);
impl Operator for CancelledAfterProposing {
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
        &["image/x-test"]
    }
    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        size(context)?;
        self.0.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn a_run_the_host_cancels_is_recorded_as_cancelled() {
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    let fixture = Fixture::new(move |r| {
        r.declare_facet(count("test.size"));
        r.register_operator(Box::new(CancelledAfterProposing(flag.clone())));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let outcome = fixture
        .run_with(fixture.registry.clone(), "test.op", &version, cancelled)
        .await
        .unwrap();
    let reason = fixture.failed_reason().await;
    assert_eq!(outcome, RunOutcome::Failed(reason.clone()));
    assert!(reason.contains("cancelled"), "{reason}");
    assert!(fixture.values().await.is_empty());
}

static RAN: AtomicBool = AtomicBool::new(false);

#[tokio::test]
async fn a_stored_object_shorter_than_its_version_is_refused_without_running() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], |c| {
            RAN.store(true, Ordering::SeqCst);
            size(c)
        }));
    })
    .await;
    let version = fixture.version(&[7; 1000]).await;
    let path = fixture.object(&version.version.content_hash);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(10)
        .unwrap();
    let outcome = fixture.run(&version).await.unwrap();
    assert_eq!(
        outcome,
        RunOutcome::Failed("the stored object no longer matches its version".into())
    );
    assert_eq!(
        fixture.failed_reason().await,
        "the stored object no longer matches its version"
    );
    assert!(!RAN.load(Ordering::SeqCst), "the operator ran");
    assert!(fixture.values().await.is_empty());
}

/// The bytes of every version whose stored object a test changes.
const THOUSAND: [u8; 1000] = [7; 1000];

/// Let the test write to the stored object or folder at `path`, which core
/// keeps read-only.
fn writable(path: &Path) {
    let mode = if path.is_dir() { 0o755 } else { 0o644 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Overwrite the first byte of the stored object at `path` with a
/// different byte, keeping its size.
fn overwrite_first_byte(path: &Path) {
    writable(path);
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.write_all_at(&[THOUSAND[0] + 1], 0).unwrap();
}

/// `test.op`, which writes `test.size` and makes no preview.
fn counting(script: Script) -> Box<dyn Operator> {
    op(&["test.size"], script)
}

/// Register the Operator that `operator` makes from `script`; store a new
/// 1,000-byte version; put its stored object's path in `object`, where
/// `script` finds it; and run the Operator once over the version.
async fn run_over(
    object: &'static OnceLock<PathBuf>,
    operator: fn(Script) -> Box<dyn Operator>,
    script: Script,
) -> (Fixture, RunOutcome) {
    let fixture = Fixture::new(move |r| {
        r.declare_facet(count("test.size"));
        r.register_operator(operator(script));
    })
    .await;
    let version = fixture.version(&THOUSAND).await;
    object
        .set(fixture.object(&version.version.content_hash))
        .unwrap();
    let outcome = fixture.run(&version).await.unwrap();
    (fixture, outcome)
}

#[tokio::test]
async fn an_operator_that_overwrites_its_input_and_keeps_the_size_stores_nothing() {
    static OBJECT: OnceLock<PathBuf> = OnceLock::new();
    let (fixture, outcome) = run_over(&OBJECT, counting, |c| {
        overwrite_first_byte(OBJECT.get().unwrap());
        size(c)
    })
    .await;
    let changed = "the stored object no longer matches its version";
    assert_eq!(outcome, RunOutcome::Failed(changed.into()));
    assert_eq!(fixture.failed_reason().await, changed);
    assert!(fixture.values().await.is_empty());
}

#[tokio::test]
async fn an_operator_that_makes_its_input_longer_publishes_no_preview() {
    static OBJECT: OnceLock<PathBuf> = OnceLock::new();
    let (fixture, outcome) = run_over(&OBJECT, previewing, |c| {
        let path = OBJECT.get().unwrap();
        writable(path);
        let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        file.write_all(&[0; 10]).unwrap();
        c.propose_preview(AssetProposal::new("image", "image/png"))?;
        c.write_preview(b"preview bytes")?;
        size(c)
    })
    .await;
    let changed = "the stored object no longer matches its version";
    assert_eq!(outcome, RunOutcome::Failed(changed.into()));
    assert_eq!(fixture.failed_reason().await, changed);
    assert!(fixture.values().await.is_empty());
    fixture.assert_no_preview().await;
}

#[tokio::test]
async fn a_changed_input_replaces_the_operators_failure_reason() {
    static OBJECT: OnceLock<PathBuf> = OnceLock::new();
    let (fixture, outcome) = run_over(&OBJECT, counting, |_| {
        overwrite_first_byte(OBJECT.get().unwrap());
        Err(OperatorError::Failed("could not read the header".into()))
    })
    .await;
    let changed = "the stored object no longer matches its version";
    assert_eq!(outcome, RunOutcome::Failed(changed.into()));
    assert_eq!(fixture.failed_reason().await, changed);
    assert!(fixture.values().await.is_empty());
}

#[tokio::test]
async fn a_changed_input_replaces_the_cancellation() {
    static OBJECT: OnceLock<PathBuf> = OnceLock::new();
    static CANCELLED: OnceLock<Arc<AtomicBool>> = OnceLock::new();
    let cancelled = CANCELLED.get_or_init(Arc::default).clone();
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(counting(|c| {
            overwrite_first_byte(OBJECT.get().unwrap());
            size(c)?;
            CANCELLED.get().unwrap().store(true, Ordering::SeqCst);
            Ok(())
        }));
    })
    .await;
    let version = fixture.version(&THOUSAND).await;
    OBJECT
        .set(fixture.object(&version.version.content_hash))
        .unwrap();
    let outcome = fixture
        .run_with(fixture.registry.clone(), "test.op", &version, cancelled)
        .await
        .unwrap();
    let changed = "the stored object no longer matches its version";
    assert_eq!(outcome, RunOutcome::Failed(changed.into()));
    assert_eq!(fixture.failed_reason().await, changed);
    assert!(fixture.values().await.is_empty());
}

#[tokio::test]
async fn an_operator_that_deletes_its_input_stores_nothing_and_publishes_no_preview() {
    static OBJECT: OnceLock<PathBuf> = OnceLock::new();
    let (fixture, outcome) = run_over(&OBJECT, previewing, |c| {
        let path = OBJECT.get().unwrap();
        writable(path.parent().unwrap());
        std::fs::remove_file(path).unwrap();
        c.propose_preview(AssetProposal::new("image", "image/png"))?;
        c.write_preview(b"preview bytes")?;
        size(c)
    })
    .await;
    let reason = fixture.failed_reason().await;
    assert_eq!(outcome, RunOutcome::Failed(reason.clone()));
    assert_eq!(reason, "the stored object could not be opened");
    assert!(fixture.values().await.is_empty());
    fixture.assert_no_preview().await;
}

static RAN_WITHOUT_OBJECT: AtomicBool = AtomicBool::new(false);

#[tokio::test]
async fn a_stored_object_that_cannot_be_opened_gives_a_fixed_reason_with_no_path() {
    let fixture = Fixture::new(|r| {
        r.declare_facet(count("test.size"));
        r.register_operator(op(&["test.size"], |c| {
            RAN_WITHOUT_OBJECT.store(true, Ordering::SeqCst);
            size(c)
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let path = fixture.object(&version.version.content_hash);
    std::fs::remove_file(&path).unwrap();
    let outcome = fixture.run(&version).await.unwrap();
    assert_eq!(
        outcome,
        RunOutcome::Failed("the stored object could not be opened".into())
    );
    let reason = fixture.failed_reason().await;
    assert_eq!(reason, "the stored object could not be opened");
    let root = fixture.temp.path.to_str().unwrap();
    assert!(!reason.contains(root), "{reason} names the root");
    assert!(!reason.contains('/'), "{reason} holds a path");
    assert!(!reason.contains(&version.version.content_hash[..8]));
    assert!(
        !RAN_WITHOUT_OBJECT.load(Ordering::SeqCst),
        "the operator ran"
    );
    assert!(fixture.values().await.is_empty());
}

#[test]
fn one_function_cleans_every_reason() {
    assert_eq!(cleaned("could not read"), "could not read");
    assert_eq!(cleaned("bad\0header"), "badheader");
    assert_eq!(cleaned(""), "the operator gave no reason");
    assert_eq!(cleaned("\0\0"), "the operator gave no reason");
    assert_eq!(cleaned("  "), "the operator gave no reason");
}
