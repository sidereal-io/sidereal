//! Assets and their immutable versions in PostgreSQL (ADR-003).
//!
//! Core mints every id and records the hash it computed. This module finds
//! the original that already holds a set of bytes, or creates an original
//! with its first version and its processing goal, and reads originals back
//! with their previews and the state of one goal; it offers no way to
//! change or delete a version. A derived Asset, such as a preview, is read
//! only as the preview of its original (ADR-018).
use crate::{
    database::{Database, DatabaseError},
    goals::{self, GoalState},
    ingest::Ingested,
};
use sidereal_plugin_abi::Accepted;
use sqlx::{postgres::PgRow, Row};
use uuid::Uuid;

/// One original Asset with its current version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetRecord {
    pub id: Uuid,
    pub kind: String,
    /// Display text only; never a path.
    pub name: String,
    pub current_version_id: Uuid,
    pub version: VersionRecord,
    /// Whether the current version has a preview.
    pub has_preview: bool,
    /// The state of the current version's goal that the query named.
    pub processing: GoalState,
    /// That goal's messages, in order: the reasons of the runs that failed
    /// when it needs attention, and none in any other state.
    pub processing_messages: Vec<String>,
}

/// One immutable Asset version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRecord {
    pub id: Uuid,
    /// Lowercase hexadecimal BLAKE3 hash of the stored bytes.
    pub content_hash: String,
    pub byte_size: u64,
    pub media_type: String,
    pub source_id: String,
    pub source_version: String,
    /// When core committed the version, in UTC, as RFC 3339 text.
    pub ingested_at: String,
}

/// The new Asset's first version, as ingest hands it to the database.
pub(crate) struct NewVersion<'a> {
    pub name: &'a str,
    pub accepted: &'a Accepted,
    pub content_hash: &'a str,
    pub byte_size: u64,
    /// The goal recorded for a new version, and who asked for it.
    pub goal: &'a str,
    pub actor: Option<i64>,
}

/// The first key of the transaction lock that serializes uploads of the
/// same bytes: "Asset content". It differs from the startup lock's key.
const ASSET_CONTENT: i32 = 1_095_979_860;

/// The second key of that lock: the bits of the hash's first 8 hex digits,
/// read as a `u32` and kept as an `i32`. Hashes that share these digits only
/// wait for each other; the lookup still matches the full hash. A hash core
/// did not compute, which the table's check refuses anyway, gets key 0.
pub(crate) fn content_lock_key(hash: &str) -> i32 {
    hash.get(..8)
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .unwrap_or(0) as i32
}

const INGESTED_AT: &str =
    r#"to_char(v.ingested_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.US"Z"')"#;

/// The preview of the version `v`: the derived version linked to it as its
/// preview by the run with the latest recorded completion time, then the
/// greatest run id.
const PREVIEW: &str = "LEFT JOIN LATERAL ( \
     SELECT l.output_version_id FROM public.asset_lineage l \
     JOIN public.operation_runs r ON r.id = l.run_id \
     WHERE l.input_version_id = v.id AND l.role = 'preview' \
     ORDER BY r.ended_at DESC, r.id DESC LIMIT 1) p ON true";

/// Every original with its current version, whether that version has a
/// preview, and the state and messages of its goal named `$1`. Callers bind
/// the goal name first and add conditions with `AND`.
fn select() -> String {
    format!(
        "SELECT a.id, a.kind, a.name, a.current_version_id, v.id, v.content_hash, v.byte_size, \
         v.media_type, v.source_id, v.source_version, {INGESTED_AT}, \
         p.output_version_id IS NOT NULL, g.state, g.messages \
         FROM public.assets a \
         JOIN public.asset_versions v ON v.asset_id = a.id AND v.id = a.current_version_id \
         {PREVIEW} \
         LEFT JOIN public.processing_goals g ON g.asset_version_id = v.id AND g.goal = $1 \
         WHERE a.origin = 'source'"
    )
}

/// One row of `select`. An original with no goal, or a goal in a state core
/// never writes, is a damaged database: ingest records every original's
/// goal, and start recovery gives one to each original saved before goals.
fn record(row: &PgRow) -> Result<AssetRecord, DatabaseError> {
    let state: Option<String> = row.try_get(12)?;
    let processing = state
        .as_deref()
        .and_then(GoalState::parse)
        .ok_or(DatabaseError::Schema)?;
    let processing_messages: Option<Vec<String>> = row.try_get(13)?;
    Ok(AssetRecord {
        id: row.try_get(0)?,
        kind: row.try_get(1)?,
        name: row.try_get(2)?,
        current_version_id: row.try_get(3)?,
        version: version_at(row, 4)?,
        has_preview: row.try_get(11)?,
        processing,
        processing_messages: processing_messages.unwrap_or_default(),
    })
}

/// The version whose columns start at `first`, in `select`'s order.
fn version_at(row: &PgRow, first: usize) -> Result<VersionRecord, sqlx::Error> {
    Ok(VersionRecord {
        id: row.try_get(first)?,
        content_hash: row.try_get(first + 1)?,
        byte_size: row.try_get::<i64, _>(first + 2)? as u64,
        media_type: row.try_get(first + 3)?,
        source_id: row.try_get(first + 4)?,
        source_version: row.try_get(first + 5)?,
        ingested_at: row.try_get(first + 6)?,
    })
}

impl Database {
    /// Every committed original, oldest first, then by id, with the state
    /// of its goal named `goal`. An original with no such goal is
    /// [`DatabaseError::Schema`].
    pub async fn assets(&self, goal: &str) -> Result<Vec<AssetRecord>, DatabaseError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "{} ORDER BY v.ingested_at, a.id",
            select()
        )))
        .bind(goal)
        .fetch_all(self.pool())
        .await?;
        rows.iter().map(record).collect()
    }

    /// One committed original, when it exists, with the state of its goal
    /// named `goal`. A derived Asset's id reads as missing; an original with
    /// no such goal is [`DatabaseError::Schema`].
    pub async fn asset(&self, id: Uuid, goal: &str) -> Result<Option<AssetRecord>, DatabaseError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!("{} AND a.id = $2", select())))
            .bind(goal)
            .bind(id)
            .fetch_optional(self.pool())
            .await?;
        row.as_ref().map(record).transpose()
    }

    /// The preview version of the original `asset_id`'s current version,
    /// when it has one.
    pub async fn preview(&self, asset_id: Uuid) -> Result<Option<VersionRecord>, DatabaseError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT pv.id, pv.content_hash, pv.byte_size, pv.media_type, pv.source_id, \
             pv.source_version, to_char(pv.ingested_at AT TIME ZONE 'UTC', \
             'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') \
             FROM public.assets a \
             JOIN public.asset_versions v ON v.asset_id = a.id AND v.id = a.current_version_id \
             {PREVIEW} JOIN public.asset_versions pv ON pv.id = p.output_version_id \
             WHERE a.origin = 'source' AND a.id = $1"
        )))
        .bind(asset_id)
        .fetch_optional(self.pool())
        .await?;
        Ok(row.as_ref().map(|row| version_at(row, 0)).transpose()?)
    }

    /// Find the Asset with a version of `new`'s bytes, or else insert a new
    /// Asset, its first version and that version's `pending` goal
    /// `new.goal`, asked for by `new.actor`, in one transaction. The
    /// current-version check runs at commit, so no new row exists alone. A
    /// found Asset and its goal are left as they are; `new.name` is used
    /// only for a new one.
    pub(crate) async fn find_or_create_asset(
        &self,
        new: NewVersion<'_>,
    ) -> Result<Ingested, DatabaseError> {
        let mut tx = self.pool().begin().await?;
        // Never inherit a REPEATABLE READ default: its snapshot would be
        // taken as the lock statement starts, before the lock is granted, and
        // the lookup would miss the rows of the upload it waited for.
        sqlx::raw_sql("SET TRANSACTION ISOLATION LEVEL READ COMMITTED")
            .execute(&mut *tx)
            .await?;
        // Uploads of the same bytes commit one at a time. The lock has its
        // own statement, so the lookup's snapshot is taken after it is
        // granted.
        sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
            .bind(ASSET_CONTENT)
            .bind(content_lock_key(new.content_hash))
            .execute(&mut *tx)
            .await?;
        // The oldest matching version of any original, current or not. A
        // preview's bytes never match: uploading them makes a new original.
        let existing: Option<Uuid> = sqlx::query_scalar(
            "SELECT v.asset_id FROM public.asset_versions v \
             JOIN public.assets a ON a.id = v.asset_id AND a.origin = 'source' \
             WHERE v.content_hash = $1 \
             ORDER BY v.ingested_at, v.asset_id LIMIT 1",
        )
        .bind(new.content_hash)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(asset) = existing {
            let row = sqlx::query(sqlx::AssertSqlSafe(format!("{} AND a.id = $2", select())))
                .bind(new.goal)
                .bind(asset)
                .fetch_one(&mut *tx)
                .await?;
            let found = record(&row)?;
            tx.commit().await?;
            return Ok(Ingested::Found(found));
        }
        let (asset, version) = (Uuid::new_v4(), Uuid::new_v4());
        sqlx::query(
            "INSERT INTO public.assets (id, kind, name, current_version_id, origin) \
             VALUES ($1, $2, $3, $4, 'source')",
        )
        .bind(asset)
        .bind(&new.accepted.proposal.kind)
        .bind(new.name)
        .bind(version)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO public.asset_versions \
             (id, asset_id, content_hash, byte_size, media_type, source_id, source_version, ingested_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, now())",
        )
        .bind(version)
        .bind(asset)
        .bind(new.content_hash)
        .bind(new.byte_size as i64)
        .bind(&new.accepted.proposal.media_type)
        .bind(&new.accepted.provenance.source_id)
        .bind(&new.accepted.provenance.source_version)
        .execute(&mut *tx)
        .await?;
        goals::insert_pending(&mut tx, version, new.goal, new.actor).await?;
        let row = sqlx::query(sqlx::AssertSqlSafe(format!("{} AND a.id = $2", select())))
            .bind(new.goal)
            .bind(asset)
            .fetch_one(&mut *tx)
            .await?;
        let created = record(&row)?;
        tx.commit().await?;
        Ok(Ingested::Created(created))
    }
}
