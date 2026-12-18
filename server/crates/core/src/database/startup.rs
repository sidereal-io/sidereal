use super::{pairing, DatabaseError, StartupError};
use crate::storage::{
    objects::{Cleanup, ObjectStore},
    StorageRoot,
};
use serde_json::Value;
use sqlx::{
    migrate::{Migrate, Migrator},
    postgres::{PgConnectOptions, PgPoolOptions},
    Connection, Executor, PgConnection, PgPool, Row,
};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{sync::Semaphore, time::timeout};

static MIGRATOR: std::sync::LazyLock<Migrator> = std::sync::LazyLock::new(|| {
    let mut migrator = sqlx::migrate!("./migrations");
    migrator.table_name = std::borrow::Cow::Borrowed("public._sqlx_migrations");
    migrator
});
const INITIAL_TABLE: &str = include_str!("../../schema/migration-table.sql");
const CATALOG: &str = include_str!("../../schema/catalog.sql");
const LOCK: &str = "SELECT pg_advisory_lock(1397310533, 1)";
const UNLOCK: &str = "SELECT pg_advisory_unlock(1397310533, 1)";
const READY_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Database(DatabaseError),
    Timeout,
}

impl std::fmt::Display for Cause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Timeout => f.write_str("timed out"),
            Self::Database(error) => f.write_str(error.label()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Ready,
    NotReady(Cause),
    Busy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Ready,
    NotReady(Cause),
}

impl std::fmt::Display for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ready => f.write_str("readiness: ready"),
            Self::NotReady(cause) => write!(f, "readiness: not ready ({cause})"),
        }
    }
}

pub struct ProbeResult {
    pub outcome: Probe,
    pub change: Option<Change>,
    ready: bool,
}

impl ProbeResult {
    /// Includes the cached answer when another probe is already active.
    pub fn is_ready(&self) -> bool {
        self.ready
    }
}

#[derive(Clone)]
pub struct Database {
    operational: PgPool,
    readiness: PgPool,
    listener: PgPool,
    permit: Arc<Semaphore>,
    last: Arc<Mutex<Option<Cause>>>,
}

impl Database {
    pub async fn ready(&self) -> bool {
        self.probe().await.is_ready()
    }

    pub async fn probe(&self) -> ProbeResult {
        let Ok(_permit) = self.permit.try_acquire() else {
            return ProbeResult {
                outcome: Probe::Busy,
                change: None,
                ready: self.last.lock().unwrap().is_none(),
            };
        };
        let mut acquired = false;
        let result = timeout(READY_TIMEOUT, async {
            let conn = self
                .readiness
                .acquire()
                .await
                .map_err(DatabaseError::from)?;
            acquired = true;
            // Detach immediately: cancellation always closes the socket instead of
            // returning a connection with outstanding work to the readiness pool.
            let mut conn = conn.detach();
            let result = match applied(&mut conn).await {
                Ok(Some(count)) if count == MIGRATOR.iter().count() => Ok(()),
                Ok(_) => Err(DatabaseError::History),
                Err(error) => Err(error),
            };
            drop(conn);
            result
        })
        .await;
        let cause = match result {
            Ok(Ok(())) => None,
            Ok(Err(error)) => Some(Cause::Database(error)),
            Err(_) if acquired => Some(Cause::Timeout),
            Err(_) => Some(Cause::Database(DatabaseError::Unreachable)),
        };
        let mut last = self.last.lock().unwrap();
        let change = if *last != cause {
            *last = cause;
            Some(cause.map_or(Change::Ready, Change::NotReady))
        } else {
            None
        };
        ProbeResult {
            outcome: cause.map_or(Probe::Ready, Probe::NotReady),
            change,
            ready: cause.is_none(),
        }
    }

    /// The pool for application queries; readiness keeps its own.
    pub(crate) fn pool(&self) -> &PgPool {
        &self.operational
    }

    /// The one connection the security event relay holds while it listens.
    pub(crate) fn listener_pool(&self) -> &PgPool {
        &self.listener
    }

    /// Whether `close` has been called, so a task that retries knows to stop.
    pub fn is_closed(&self) -> bool {
        self.listener.is_closed()
    }

    pub async fn close(&self) {
        self.listener.close().await;
        self.readiness.close().await;
        self.operational.close().await;
    }
}

pub async fn initialize(
    options: PgConnectOptions,
    startup: Duration,
    migration: Duration,
) -> Result<Database, DatabaseError> {
    initialize_with(&options, startup, migration, &MIGRATOR, &baselines(), None).await?;
    Ok(Database::new(options, startup))
}

/// Initialize the database, then pair `storage` with it and check storage
/// access before the startup lock is released. Still under the lock, remove
/// the staging files an interrupted ingest left in `tmp`. Answers the storage
/// UUID that pairing committed, which the object store checks again, and
/// what cleanup did.
pub async fn initialize_with_storage(
    options: PgConnectOptions,
    startup: Duration,
    migration: Duration,
    storage: &StorageRoot,
) -> Result<(Database, uuid::Uuid, Cleanup), StartupError> {
    let mut paired = None;
    locked(
        &options,
        startup,
        migration,
        &MIGRATOR,
        &baselines(),
        None,
        async |conn: &mut PgConnection| {
            let id = pairing::pair(conn, storage).await?;
            let cleanup = ObjectStore::open(storage, id)?.remove_leftover_staging()?;
            paired = Some((id, cleanup));
            Ok::<_, StartupError>(())
        },
    )
    .await?;
    let (paired, cleanup) = paired.expect("pairing ran under the startup lock");
    Ok((Database::new(options, startup), paired, cleanup))
}

impl Database {
    /// Connect to a database whose schema is already current, without taking
    /// the startup lock or migrating. Only the server changes the schema.
    pub async fn open(options: PgConnectOptions, startup: Duration) -> Result<Self, DatabaseError> {
        // A connect that hangs is the same fault the server reports as
        // unreachable, so the operator reads one line for it in both places.
        let mut conn = timeout(startup, PgConnection::connect_with(&options))
            .await
            .map_err(|_| DatabaseError::Unreachable)??;
        timeout(startup, async {
            let prefix = applied(&mut conn).await?;
            // An empty database reads as no prefix, a partial history as a short one.
            if prefix != Some(MIGRATOR.iter().count()) {
                return Err(DatabaseError::Pending);
            }
            conn.close().await?;
            Ok(())
        })
        .await
        .map_err(|_| DatabaseError::StartupDeadline)??;
        Ok(Self::new(options, startup))
    }

    fn new(options: PgConnectOptions, startup: Duration) -> Self {
        Self {
            operational: PgPoolOptions::new()
                .max_connections(5)
                .acquire_timeout(startup)
                .connect_lazy_with(options.clone()),
            readiness: PgPoolOptions::new()
                .max_connections(1)
                .acquire_timeout(Duration::from_millis(1500))
                .connect_lazy_with(options.clone()),
            // The listener holds its connection for the server's life.
            listener: PgPoolOptions::new()
                .max_connections(1)
                .acquire_timeout(startup)
                .max_lifetime(None)
                .idle_timeout(None)
                .connect_lazy_with(options),
            permit: Arc::new(Semaphore::new(1)),
            last: Arc::new(Mutex::new(None)),
        }
    }
}

/// How many migrations the live schema has applied, read in one consistent
/// snapshot without writing.
async fn applied(conn: &mut PgConnection) -> Result<Option<usize>, DatabaseError> {
    conn.execute("BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await?;
    // The caller's deadline owns cancellation and closes the connection.
    // Server-side timers must not race it into a schema or history
    // diagnostic, including inherited role lock timeouts.
    conn.execute("SET LOCAL statement_timeout = 0; SET LOCAL lock_timeout = 0")
        .await?;
    let prefix = preflight(conn, &MIGRATOR, &baselines(), None).await?;
    conn.execute("COMMIT").await?;
    Ok(prefix)
}

fn baselines() -> Vec<Value> {
    [
        include_str!("../../schema/0.json"),
        include_str!("../../schema/1.json"),
        include_str!("../../schema/2.json"),
        include_str!("../../schema/3.json"),
        include_str!("../../schema/4.json"),
        include_str!("../../schema/5.json"),
        include_str!("../../schema/6.json"),
        include_str!("../../schema/7.json"),
    ]
    .into_iter()
    .map(|value| serde_json::from_str(value).expect("generated schema JSON must be valid"))
    .collect()
}

fn version_policy(version: i32) -> Result<(), DatabaseError> {
    if version / 10000 == 18 {
        Ok(())
    } else {
        Err(DatabaseError::Version)
    }
}

async fn initialize_with(
    options: &PgConnectOptions,
    startup: Duration,
    migration: Duration,
    migrator: &Migrator,
    expected: &[Value],
    version_override: Option<i32>,
) -> Result<(), DatabaseError> {
    locked(
        options,
        startup,
        migration,
        migrator,
        expected,
        version_override,
        async |_: &mut PgConnection| Ok(()),
    )
    .await
}

/// Migrate under the startup lock, then run `after` while still holding it.
async fn locked<E: From<DatabaseError>>(
    options: &PgConnectOptions,
    startup: Duration,
    migration: Duration,
    migrator: &Migrator,
    expected: &[Value],
    version_override: Option<i32>,
    after: impl AsyncFnOnce(&mut PgConnection) -> Result<(), E>,
) -> Result<(), E> {
    if migrator.no_tx
        || migrator
            .iter()
            .any(|m| m.no_tx || m.migration_type.is_down_migration())
    {
        return Err(DatabaseError::Migration.into());
    }
    let mut conn = timeout(startup, PgConnection::connect_with(options))
        .await
        .map_err(|_| DatabaseError::Unreachable)?
        .map_err(DatabaseError::from)?;
    let mut cancellation = timeout(startup, Cancellation::new(&mut conn, options.clone()))
        .await
        .map_err(|_| DatabaseError::StartupDeadline)??;
    let result = async {
        migrate(
            &mut conn,
            startup,
            migration,
            migrator,
            expected,
            version_override,
        )
        .await?;
        after(&mut conn).await?;
        // run_direct released its own reentrant acquisition; release ours too.
        conn.unlock()
            .await
            .map_err(|error| E::from(migration_error(error)))?;
        conn.execute(UNLOCK).await.map_err(DatabaseError::from)?;
        Ok::<_, E>(())
    }
    .await;
    // Dropping an unpooled connection closes its socket on every failure,
    // including cancellation, releasing session locks without pool reuse.
    if result.is_ok() {
        cancellation.armed = false;
        timeout(startup, conn.close())
            .await
            .map_err(|_| DatabaseError::StartupDeadline)?
            .map_err(DatabaseError::from)?;
    }
    result
}

async fn migrate(
    conn: &mut PgConnection,
    startup: Duration,
    migration: Duration,
    migrator: &Migrator,
    expected: &[Value],
    version_override: Option<i32>,
) -> Result<(), DatabaseError> {
    conn.execute("SET search_path = public, pg_catalog").await?;
    set_deadline(conn, startup).await?;
    timeout(startup, async {
        conn.execute(LOCK).await?;
        conn.lock()
            .await
            .map_err(|_| DatabaseError::StartupDeadline)?;
        Ok::<_, DatabaseError>(())
    })
    .await
    .map_err(|_| DatabaseError::StartupDeadline)??;
    set_deadline(conn, migration).await?;
    let prefix = preflight(conn, migrator, expected, version_override).await?;
    let pending = prefix.unwrap_or(0) < migrator.iter().count();
    privileges(conn, prefix.is_some(), pending).await?;
    if prefix.is_none() {
        timeout(migration, bootstrap(conn, migrator))
            .await
            .map_err(|_| DatabaseError::Migration)??;
    }
    timeout(migration, migrator.run_direct(None, conn, false))
        .await
        .map_err(|_| DatabaseError::Migration)?
        .map_err(migration_error)?;
    if preflight(conn, migrator, expected, version_override).await? != Some(migrator.iter().count())
    {
        return Err(DatabaseError::History);
    }
    Ok(())
}

async fn set_deadline(conn: &mut PgConnection, duration: Duration) -> Result<(), DatabaseError> {
    let ms = duration.as_millis().clamp(1, i32::MAX as u128).to_string();
    sqlx::query(
        "SELECT set_config('statement_timeout',$1,false), set_config('lock_timeout',$1,false)",
    )
    .bind(ms)
    .execute(conn)
    .await?;
    Ok(())
}

fn migration_error(error: sqlx::migrate::MigrateError) -> DatabaseError {
    match error {
        sqlx::migrate::MigrateError::Execute(error)
        | sqlx::migrate::MigrateError::ExecuteMigration(error, _) => {
            if DatabaseError::from(error) == DatabaseError::Permission {
                DatabaseError::Permission
            } else {
                DatabaseError::Migration
            }
        }
        _ => DatabaseError::Migration,
    }
}

async fn schema(conn: &mut PgConnection) -> Result<Value, DatabaseError> {
    let text: String = sqlx::query_scalar(CATALOG).fetch_one(conn).await?;
    serde_json::from_str(&text).map_err(|_| DatabaseError::Schema)
}

async fn preflight(
    conn: &mut PgConnection,
    migrator: &Migrator,
    expected: &[Value],
    version_override: Option<i32>,
) -> Result<Option<usize>, DatabaseError> {
    let version: i32 = sqlx::query_scalar("SELECT current_setting('server_version_num')::int")
        .fetch_one(&mut *conn)
        .await?;
    version_policy(version_override.unwrap_or(version))?;
    let actual = schema(conn).await?;
    if actual == expected[0] {
        return Ok(None);
    }
    let owned: bool = sqlx::query_scalar("SELECT to_regclass('public.sidereal_metadata') IS NOT NULL AND to_regclass('public._sqlx_migrations') IS NOT NULL").fetch_one(&mut *conn).await?;
    if !owned {
        return Err(DatabaseError::Ownership);
    }
    // Check SELECT privileges before issuing queries that could expose raw errors.
    privileges(conn, true, false).await?;
    let identity: Vec<(String, i32)> =
        sqlx::query_as("SELECT product, format_version FROM public.sidereal_metadata")
            .fetch_all(&mut *conn)
            .await
            .map_err(|error| preflight_error(error, DatabaseError::Ownership))?;
    if identity != [("sidereal".to_owned(), 1)] {
        return Err(DatabaseError::Ownership);
    }
    let records = sqlx::query("SELECT version, description, success, checksum FROM public._sqlx_migrations ORDER BY version").fetch_all(&mut *conn).await.map_err(|error| preflight_error(error, DatabaseError::History))?;
    if records.is_empty() || records.len() > migrator.iter().count() {
        return Err(DatabaseError::History);
    }
    for (record, migration) in records.iter().zip(migrator.iter()) {
        if record.try_get::<i64, _>("version")? != migration.version
            || !record.try_get::<bool, _>("success")?
            || record.try_get::<Vec<u8>, _>("checksum")? != migration.checksum.as_ref()
            || record.try_get::<String, _>("description")? != migration.description.as_ref()
        {
            return Err(DatabaseError::History);
        }
    }
    if expected.get(records.len()) != Some(&actual) {
        return Err(DatabaseError::Schema);
    }
    Ok(Some(records.len()))
}

fn preflight_error(error: sqlx::Error, fallback: DatabaseError) -> DatabaseError {
    match DatabaseError::from(error) {
        error @ (DatabaseError::Unreachable | DatabaseError::Tls | DatabaseError::Permission) => {
            error
        }
        _ => fallback,
    }
}

async fn privileges(
    conn: &mut PgConnection,
    owned: bool,
    pending: bool,
) -> Result<(), DatabaseError> {
    let can_use: bool = sqlx::query_scalar("SELECT has_database_privilege(current_database(), 'CONNECT') AND has_schema_privilege('public','USAGE') AND (NOT $1 OR has_schema_privilege('public','CREATE'))").bind(pending).fetch_one(&mut *conn).await?;
    if !can_use {
        return Err(DatabaseError::Permission);
    }
    if owned {
        let can_read: bool = sqlx::query_scalar("SELECT has_table_privilege('public.sidereal_metadata','SELECT') AND has_table_privilege('public._sqlx_migrations','SELECT') AND (NOT $1 OR (has_table_privilege('public._sqlx_migrations','INSERT') AND has_table_privilege('public._sqlx_migrations','UPDATE')))").bind(pending).fetch_one(conn).await?;
        if !can_read {
            return Err(DatabaseError::Permission);
        }
    }
    Ok(())
}

async fn bootstrap(conn: &mut PgConnection, migrator: &Migrator) -> Result<(), DatabaseError> {
    let initial = migrator.iter().next().ok_or(DatabaseError::Migration)?;
    let start = Instant::now();
    let mut tx = conn.begin().await?;
    tx.execute(INITIAL_TABLE)
        .await
        .map_err(|_| DatabaseError::Migration)?;
    tx.execute(initial.sql.clone())
        .await
        .map_err(|_| DatabaseError::Migration)?;
    sqlx::query("INSERT INTO public._sqlx_migrations (version, description, success, checksum, execution_time) VALUES ($1,$2,true,$3,$4)")
        .bind(initial.version).bind(initial.description.as_ref()).bind(initial.checksum.as_ref()).bind(start.elapsed().as_nanos().min(i64::MAX as u128) as i64).execute(&mut *tx).await.map_err(|_| DatabaseError::Migration)?;
    tx.commit().await.map_err(|_| DatabaseError::Migration)?;
    Ok(())
}

#[cfg(test)]
mod tests;

// sqlx has no public PostgreSQL cancellation token. A separate connection may
// terminate only our exact backend (PID plus start time, database, and role).
// The guard also runs when the startup future itself is dropped.
struct Cancellation {
    options: PgConnectOptions,
    pid: i32,
    started: String,
    armed: bool,
}
impl Cancellation {
    async fn new(
        conn: &mut PgConnection,
        options: PgConnectOptions,
    ) -> Result<Self, DatabaseError> {
        let (pid, started): (i32, String) = sqlx::query_as(
            "SELECT pid, backend_start::text FROM pg_stat_activity WHERE pid=pg_backend_pid()",
        )
        .fetch_one(conn)
        .await?;
        Ok(Self {
            options,
            pid,
            started,
            armed: true,
        })
    }
}
impl Drop for Cancellation {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let options = self.options.clone();
        let pid = self.pid;
        let started = self.started.clone();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("build cancellation runtime");
            runtime.block_on(async move {
                let _=timeout(Duration::from_secs(2),async {
                    if let Ok(mut conn)=PgConnection::connect_with(&options).await {
                        let _=sqlx::query("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE pid=$1 AND backend_start::text=$2 AND datname=current_database() AND usename=current_user")
                            .bind(pid).bind(started).execute(&mut conn).await;
                        let _=conn.close().await;
                    }
                }).await;
            });
        });
    }
}
