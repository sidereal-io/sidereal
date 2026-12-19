//! Ingest one staged candidate: offer it to each registered Source, publish the
//! object, then find the Asset that already holds those bytes or commit a
//! new Asset, its first version and that version's processing goal (ADR-011
//! order).
//!
//! Nothing is committed unless a Source accepted the candidate and the
//! object and its folder chain are durable. A failure after publication
//! leaves the object in place: another version may already use it.
use crate::{
    assets::{AssetRecord, NewVersion},
    database::{Database, DatabaseError},
    storage::{
        objects::{ObjectStore, Staged},
        StorageError,
    },
};
use sidereal_plugin_abi::{Candidate, ExecutionError, Registry};
use std::{
    fmt,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
#[cfg(test)]
use uuid::Uuid;

/// What an ingest that succeeded did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ingested {
    /// No version had the bytes' hash, so ingest committed a new Asset.
    Created(AssetRecord),
    /// A version of this Asset already had the bytes' hash, so ingest
    /// committed nothing and left the Asset as it was.
    Found(AssetRecord),
}

/// Why an ingest committed nothing.
#[derive(Debug)]
pub enum IngestError {
    /// The display name is empty.
    EmptyName,
    /// No Source accepted the candidate. The reason names every format the
    /// Sources recognise.
    Refused(String),
    /// A Source failed.
    Source(ExecutionError),
    /// The caller cancelled before publication.
    Cancelled,
    Storage(StorageError),
    Database(DatabaseError),
}

impl fmt::Display for IngestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => f.write_str("the upload has no file name"),
            Self::Refused(reason) => write!(f, "the source refused the upload: {reason}"),
            Self::Source(error) => error.fmt(f),
            Self::Cancelled => f.write_str("the upload was cancelled"),
            Self::Storage(error) => error.fmt(f),
            Self::Database(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for IngestError {}

/// What one ingest asks for: the new Asset's display name, and the
/// processing goal to record for a new version, with the user who asked for
/// it.
#[derive(Clone, Copy, Debug)]
pub struct IngestRequest<'a> {
    pub name: &'a str,
    pub goal: &'a str,
    pub actor: Option<i64>,
}

/// The staged file, as the Source's context reads it.
struct StagedBytes<'a>(&'a mut Staged);

impl Candidate for StagedBytes<'_> {
    fn size(&self) -> u64 {
        self.0.size()
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read_at(offset, buf)
    }
}

/// Ingest `staged` through the first registered Source that accepts it, as
/// [`Registry::execute_sources`] decides. When a
/// version of an existing Asset has the same bytes, the result is that
/// Asset, found and unchanged, with its goal unchanged; otherwise it is a
/// new Asset named `request.name`, whose version has a `pending` goal named
/// `request.goal` asked for by `request.actor`. `cancelled` is checked
/// during the Source run and once more before publication; after commit,
/// the Asset and its goal stay.
pub async fn ingest(
    database: &Database,
    objects: &ObjectStore,
    registry: Arc<Registry>,
    request: IngestRequest<'_>,
    staged: Staged,
    cancelled: Arc<AtomicBool>,
) -> Result<Ingested, IngestError> {
    if request.name.is_empty() {
        return Err(IngestError::EmptyName);
    }
    let objects = objects.clone();
    let (accepted, published) = tokio::task::spawn_blocking(move || {
        let mut staged = staged;
        let is_cancelled = || cancelled.load(Ordering::SeqCst);
        // Escaping both the Source's id and its line keeps a Source from
        // writing a line break that reads as a separate log entry.
        let accepted = registry
            .execute_sources(
                &mut StagedBytes(&mut staged),
                &mut |source, line| eprintln!("source {}: {line:?}", source.escape_debug()),
                &is_cancelled,
            )
            .map_err(|error| match error {
                ExecutionError::Refused(reason) => IngestError::Refused(reason),
                ExecutionError::Cancelled => IngestError::Cancelled,
                other => IngestError::Source(other),
            })?;
        if is_cancelled() {
            return Err(IngestError::Cancelled);
        }
        let published = objects.publish(staged).map_err(IngestError::Storage)?;
        Ok((accepted, published))
    })
    .await
    .map_err(|_| IngestError::Source(ExecutionError::Failed("the ingest task stopped".into())))??;
    database
        .find_or_create_asset(NewVersion {
            name: request.name,
            accepted: &accepted,
            content_hash: &published.hash,
            byte_size: published.size,
            goal: request.goal,
            actor: request.actor,
        })
        .await
        .map_err(IngestError::Database)
}

#[cfg(test)]
mod tests;
