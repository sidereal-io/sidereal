//! A database, paired storage and one Registry per test, with test plugins
//! registered through the public contract.
use super::*;
use crate::{
    assets::AssetRecord,
    database::initialize_with_storage,
    ingest::{ingest, IngestRequest, Ingested},
    storage::{objects::ObjectStore, tests::TempRoot},
    test_support::TestDatabase,
};
use sidereal_plugin_abi::{
    AssetContext, AssetProposal, FacetSchema, FacetScope, FacetType, Operator, OperatorError, Pack,
    Source, SourceError,
};
use sqlx::{Connection, PgConnection, Row};
use std::{path::PathBuf, time::Duration};

/// The goal every fixture upload records.
pub(crate) const GOAL: &str = "processed";

const SECONDS: Duration = Duration::from_secs(3);

/// The Source that brings every test candidate in as an image.
struct Anything;
impl Source for Anything {
    fn id(&self) -> &str {
        "test.anything"
    }
    fn version(&self) -> &str {
        "1"
    }
    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), SourceError> {
        context
            .propose_asset(AssetProposal::new("image", "image/x-test"))
            .map_err(|_| SourceError::Failed("proposal".into()))
    }
}

/// A test Operator whose run is a plain function.
pub(crate) struct Scripted {
    pub id: &'static str,
    pub version: &'static str,
    pub writes: &'static [&'static str],
    pub accepts: &'static [&'static str],
    pub makes_previews: bool,
    pub script: fn(&mut AssetContext<'_>) -> Result<(), OperatorError>,
}
impl Operator for Scripted {
    fn id(&self) -> &str {
        self.id
    }
    fn version(&self) -> &str {
        self.version
    }
    fn writes(&self) -> &[&str] {
        self.writes
    }
    fn accepts(&self) -> &[&str] {
        self.accepts
    }
    fn makes_previews(&self) -> bool {
        self.makes_previews
    }
    fn run(&self, context: &mut AssetContext<'_>) -> Result<(), OperatorError> {
        (self.script)(context)
    }
}

pub(super) type Script = fn(&mut AssetContext<'_>) -> Result<(), OperatorError>;

/// `test.op`, which makes previews and writes `test.size`.
pub(super) fn previewing(script: Script) -> Box<dyn Operator> {
    Box::new(Scripted {
        id: "test.op",
        version: "1.2.3",
        writes: &["test.size"],
        accepts: &["image/x-test"],
        makes_previews: true,
        script,
    })
}

/// An Operator `test.op` at version `1.2.3`.
pub(crate) fn op(
    writes: &'static [&'static str],
    script: fn(&mut AssetContext<'_>) -> Result<(), OperatorError>,
) -> Box<dyn Operator> {
    Box::new(Scripted {
        id: "test.op",
        version: "1.2.3",
        writes,
        accepts: &["image/x-test"],
        makes_previews: false,
        script,
    })
}

/// A count schema at version 1, in bytes, on the Asset version.
pub(crate) fn count(name: &str) -> FacetSchema {
    FacetSchema {
        name: name.into(),
        label: "Size".into(),
        value_type: FacetType::Count,
        unit: "bytes".into(),
        version: 1,
        scope: FacetScope::AssetVersion,
    }
}

/// A decimal schema at version 1, in degrees, on the Asset version.
pub(crate) fn decimal(name: &str) -> FacetSchema {
    FacetSchema {
        label: "Temperature".into(),
        value_type: FacetType::Decimal,
        unit: "°C".into(),
        ..count(name)
    }
}

/// A text schema at version 1, with an empty unit, on the Asset version.
pub(crate) fn text(name: &str) -> FacetSchema {
    FacetSchema {
        label: "Object".into(),
        value_type: FacetType::Text,
        unit: String::new(),
        ..count(name)
    }
}

/// A timestamp schema at version 1, with an empty unit, on the Asset version.
pub(crate) fn timestamp(name: &str) -> FacetSchema {
    FacetSchema {
        label: "Capture time".into(),
        value_type: FacetType::Timestamp,
        unit: String::new(),
        ..count(name)
    }
}

/// The pack `test`: the Source, then whatever the test registers.
pub(crate) struct TestPack(pub Box<dyn Fn(&mut Registry)>);
impl Pack for TestPack {
    fn id(&self) -> &str {
        "test"
    }
    fn register(&self, registry: &mut Registry) {
        registry.register_source(Box::new(Anything));
        (self.0)(registry)
    }
}

pub(crate) fn registry(register: impl Fn(&mut Registry) + 'static) -> Arc<Registry> {
    let mut registry = Registry::new();
    registry
        .register_pack(&TestPack(Box::new(register)))
        .unwrap();
    Arc::new(registry)
}

/// One stored row of `operation_runs`.
#[derive(Debug)]
pub(crate) struct Run {
    pub id: Uuid,
    pub operator_id: String,
    pub operator_version: String,
    pub asset_version_id: Uuid,
    pub actor: Option<i64>,
    pub goal_id: Option<Uuid>,
    pub status: String,
    pub reason: Option<String>,
    pub ended_after_start: Option<bool>,
}

/// One stored row of `facet_values`, with its schema's label and unit.
#[derive(Debug)]
pub(crate) struct Value {
    pub facet: String,
    pub schema_version: i32,
    pub asset_id: Option<Uuid>,
    pub asset_version_id: Option<Uuid>,
    pub value: serde_json::Value,
    pub producer_id: String,
    pub producer_version: String,
    pub run_id: Uuid,
    pub written: bool,
    pub label: String,
    pub unit: String,
}

pub(crate) struct Fixture {
    pub db: TestDatabase,
    pub temp: TempRoot,
    pub database: Database,
    pub objects: ObjectStore,
    pub registry: Arc<Registry>,
    /// The `users.id` of the claimed administrator.
    pub nova: i64,
    /// The storage UUID that pairing committed.
    pub paired: Uuid,
}

impl Fixture {
    pub async fn new(register: impl Fn(&mut Registry) + 'static) -> Self {
        let db = TestDatabase::new();
        let temp = TempRoot::new();
        let (database, paired, _) =
            initialize_with_storage(db.options.clone(), SECONDS, SECONDS, &temp.root())
                .await
                .unwrap();
        let objects = ObjectStore::open(&temp.root(), paired).unwrap();
        let mut conn = PgConnection::connect_with(&db.options).await.unwrap();
        let nova = sqlx::query_scalar(
            "INSERT INTO public.users (username, password_hash, role, created_at) \
             VALUES ('nova', 'hash', 'admin', now()) RETURNING id",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap();
        Self {
            db,
            temp,
            database,
            objects,
            registry: registry(register),
            nova,
            paired,
        }
    }

    pub async fn conn(&self) -> PgConnection {
        PgConnection::connect_with(&self.db.options).await.unwrap()
    }

    /// Store `bytes` as a new Asset with one version.
    pub async fn version(&self, bytes: &[u8]) -> AssetRecord {
        let mut staging = self.objects.begin().unwrap();
        staging.write(bytes).unwrap();
        match ingest(
            &self.database,
            &self.objects,
            self.registry.clone(),
            IngestRequest {
                name: "nebula.png",
                goal: GOAL,
                actor: Some(self.nova),
            },
            staging.finish().unwrap(),
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap()
        {
            Ingested::Created(record) => record,
            Ingested::Found(_) => panic!("the bytes were already in the library"),
        }
    }

    /// Add a version to `asset` and make it current. Ingest has no path for a
    /// second version yet. No stored object backs it, so no run may read it.
    pub async fn another_version(&self, asset: &AssetRecord) -> Uuid {
        let id = Uuid::new_v4();
        let mut conn = self.conn().await;
        sqlx::query(
            "INSERT INTO public.asset_versions (id, asset_id, content_hash, byte_size, \
             media_type, source_id, source_version, ingested_at) \
             VALUES ($1, $2, $3, 0, 'image/x-test', 'test.anything', '1', now())",
        )
        .bind(id)
        .bind(asset.id)
        .bind("f".repeat(64))
        .execute(&mut conn)
        .await
        .unwrap();
        sqlx::query("UPDATE public.assets SET current_version_id = $1 WHERE id = $2")
            .bind(id)
            .bind(asset.id)
            .execute(&mut conn)
            .await
            .unwrap();
        id
    }

    pub fn object(&self, hash: &str) -> PathBuf {
        self.temp
            .path
            .join("store")
            .join(&hash[..2])
            .join(&hash[2..4])
            .join(hash)
    }

    /// Run `test.op` over `version` with this fixture's Registry.
    pub async fn run(&self, version: &AssetRecord) -> Result<RunOutcome, OperationError> {
        self.run_with(self.registry.clone(), "test.op", version, Arc::default())
            .await
    }

    pub async fn run_with(
        &self,
        registry: Arc<Registry>,
        operator: &str,
        version: &AssetRecord,
        cancelled: Arc<AtomicBool>,
    ) -> Result<RunOutcome, OperationError> {
        self.run_version(registry, operator, version.version.id, cancelled)
            .await
    }

    /// Run `operator` over the version `version_id`.
    pub async fn run_version(
        &self,
        registry: Arc<Registry>,
        operator: &str,
        version_id: Uuid,
        cancelled: Arc<AtomicBool>,
    ) -> Result<RunOutcome, OperationError> {
        run_operator(
            &self.database,
            &self.objects,
            registry,
            RunRequest {
                operator_id: operator.into(),
                asset_version_id: version_id,
                goal_id: None,
                actor: Some(self.nova),
            },
            cancelled,
        )
        .await
    }

    /// Store `bytes` as a new Asset whose version has `media_type`.
    pub async fn version_of(&self, bytes: &[u8], media_type: &str) -> AssetRecord {
        let record = self.version(bytes).await;
        sqlx::query("UPDATE public.asset_versions SET media_type = $1 WHERE id = $2")
            .bind(media_type)
            .bind(record.version.id)
            .execute(&mut self.conn().await)
            .await
            .unwrap();
        record
    }

    pub async fn runs(&self) -> Vec<Run> {
        sqlx::query(
            "SELECT id, operator_id, operator_version, asset_version_id, actor_user_id, status, \
             reason, ended_at >= started_at, goal_id FROM public.operation_runs \
             ORDER BY started_at, id",
        )
        .fetch_all(&mut self.conn().await)
        .await
        .unwrap()
        .iter()
        .map(|row| Run {
            id: row.get(0),
            operator_id: row.get(1),
            operator_version: row.get(2),
            asset_version_id: row.get(3),
            actor: row.get(4),
            status: row.get(5),
            reason: row.get(6),
            ended_after_start: row.get(7),
            goal_id: row.get(8),
        })
        .collect()
    }

    /// The one run, which must have failed; its reason.
    pub async fn failed_reason(&self) -> String {
        let runs = self.runs().await;
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0].status, "failed", "{runs:?}");
        assert_eq!(runs[0].ended_after_start, Some(true));
        runs[0].reason.clone().unwrap()
    }

    pub async fn values(&self) -> Vec<Value> {
        sqlx::query(
            "SELECT v.facet, v.schema_version, v.asset_id, v.asset_version_id, v.value, \
             v.producer_id, v.producer_version, v.run_id, v.written_at <= now(), s.label, s.unit \
             FROM public.facet_values v \
             JOIN public.facet_schemas s ON s.name = v.facet AND s.version = v.schema_version \
             ORDER BY v.facet, v.written_at, v.id",
        )
        .fetch_all(&mut self.conn().await)
        .await
        .unwrap()
        .iter()
        .map(|row| Value {
            facet: row.get(0),
            schema_version: row.get(1),
            asset_id: row.get(2),
            asset_version_id: row.get(3),
            value: row.get(4),
            producer_id: row.get(5),
            producer_version: row.get(6),
            run_id: row.get(7),
            written: row.get(8),
            label: row.get(9),
            unit: row.get(10),
        })
        .collect()
    }

    /// No derived Asset, no Asset version beyond the original's and no
    /// lineage row exists, and the storage folder's `tmp` is empty.
    pub async fn assert_no_preview(&self) {
        let counts: (i64, i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM public.assets), \
             (SELECT count(*) FROM public.assets WHERE origin = 'derived'), \
             (SELECT count(*) FROM public.asset_versions), \
             (SELECT count(*) FROM public.asset_lineage)",
        )
        .fetch_one(&mut self.conn().await)
        .await
        .unwrap();
        assert_eq!(counts, (1, 0, 1, 0));
        assert_eq!(self.staging_files(), 0);
    }

    /// How many files the storage folder's `tmp` holds.
    pub fn staging_files(&self) -> usize {
        std::fs::read_dir(self.temp.path.join("tmp"))
            .map(|entries| entries.count())
            .unwrap_or(0)
    }
}
