//! Processing goals: outcomes that must become true for one Asset version
//! (ADR-006). A goal waits in PostgreSQL until a worker carries it out.
//!
//! Core knows nothing of which Operators make up a goal: the host builds a
//! [`GoalPlan`] and hands it in. Ingest records a new original's goal in the
//! same transaction as the Asset, so the goal exists exactly when the Asset
//! does. A worker takes the oldest `pending` goal with [`claim_next`] and
//! runs its plan with [`carry_out`] (ADR-022).
use crate::{
    database::{Database, DatabaseError},
    operations::{run_operator, OperationError, RunOutcome, RunRequest},
    storage::objects::ObjectStore,
};
use sidereal_plugin_abi::Registry;
use std::{
    fmt,
    sync::{atomic::AtomicBool, Arc},
};
use uuid::Uuid;

/// What a goal needs: its name, and the Operators that carry it out, in the
/// order they run. The host, not core, decides which Operators these are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoalPlan {
    pub name: String,
    pub operators: Vec<String>,
}

/// Where a processing goal stands. The database holds only these five.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalState {
    /// Waiting for a worker.
    Pending,
    /// A worker is carrying it out.
    Running,
    /// The server cannot run it for a reason outside the image; it runs
    /// again at the next start.
    Blocked,
    /// Every run it needs has succeeded.
    Satisfied,
    /// A run failed; the goal keeps each failed run's reason.
    NeedsAttention,
}

impl GoalState {
    /// The text the database and the API use for this state.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Blocked => "blocked",
            Self::Satisfied => "satisfied",
            Self::NeedsAttention => "needs_attention",
        }
    }

    /// The state that `text` names, or `None` for any other text.
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "pending" => Self::Pending,
            "running" => Self::Running,
            "blocked" => Self::Blocked,
            "satisfied" => Self::Satisfied,
            "needs_attention" => Self::NeedsAttention,
            _ => return None,
        })
    }
}

impl fmt::Display for GoalState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Record a `pending` goal named `goal` for `version`, asked for by `actor`,
/// inside the caller's transaction. Returns the goal's id.
pub(crate) async fn insert_pending(
    tx: &mut sqlx::PgConnection,
    version: Uuid,
    goal: &str,
    actor: Option<i64>,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO public.processing_goals \
         (id, asset_version_id, goal, state, actor_user_id, queued_at, updated_at) \
         VALUES ($1, $2, $3, 'pending', $4, clock_timestamp(), clock_timestamp())",
    )
    .bind(id)
    .bind(version)
    .bind(goal)
    .bind(actor)
    .execute(tx)
    .await?;
    Ok(id)
}

/// A goal a worker has claimed: it is `running` until the worker sets its
/// final state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimedGoal {
    pub id: Uuid,
    /// The Asset whose version the goal is for; log lines name it.
    pub asset_id: Uuid,
    pub asset_version_id: Uuid,
    /// The user who asked for the goal, when one did.
    pub actor: Option<i64>,
}

/// Take the oldest `pending` goal named `goal`, by `queued_at` then id, and
/// commit it `running`. A goal another claim holds is skipped, so two
/// workers never take the same goal. `None` when no goal waits.
pub async fn claim_next(
    database: &Database,
    goal: &str,
) -> Result<Option<ClaimedGoal>, DatabaseError> {
    let row: Option<(Uuid, Uuid, Uuid, Option<i64>)> = sqlx::query_as(
        "UPDATE public.processing_goals g \
         SET state = 'running', updated_at = clock_timestamp() \
         FROM public.asset_versions v \
         WHERE g.id = ( \
             SELECT id FROM public.processing_goals \
             WHERE state = 'pending' AND goal = $1 \
             ORDER BY queued_at, id LIMIT 1 FOR UPDATE SKIP LOCKED) \
         AND v.id = g.asset_version_id \
         RETURNING g.id, v.asset_id, g.asset_version_id, g.actor_user_id",
    )
    .bind(goal)
    .fetch_optional(database.pool())
    .await?;
    Ok(
        row.map(|(id, asset_id, asset_version_id, actor)| ClaimedGoal {
            id,
            asset_id,
            asset_version_id,
            actor,
        }),
    )
}

/// Whether a run of `operator` at `version` over `asset_version` has
/// already succeeded. A version's bytes never change, so that run's values
/// and preview stand for this goal too.
async fn succeeded_before(
    database: &Database,
    asset_version: Uuid,
    operator: &str,
    version: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM public.operation_runs \
         WHERE asset_version_id = $1 AND operator_id = $2 AND operator_version = $3 \
         AND status = 'succeeded')",
    )
    .bind(asset_version)
    .bind(operator)
    .bind(version)
    .fetch_one(database.pool())
    .await
}

/// Run each Operator of `plan`, in order, over `goal`'s version, for `goal`
/// and its user, and set the goal's final state. Answers the state the goal
/// is left in.
///
/// - An Operator whose run at the same Operator version already succeeded
///   over this version does not run again.
/// - An Operator that does not accept the version counts as done.
/// - A failed run does not stop the next one. When any run failed, the goal
///   `needs_attention`, with each failed run's reason in run order.
/// - Otherwise, when an Operator is not registered, the goal is `blocked`.
/// - Otherwise it is `satisfied`.
///
/// When a run or its outcome cannot be recorded, the other Operators still
/// run, and the goal is left `running` for the next start; so is a goal
/// whose final state cannot be written. `log` gets one line for each failed
/// run, each run not recorded and each Operator that blocks the goal.
pub async fn carry_out(
    database: &Database,
    objects: &ObjectStore,
    registry: Arc<Registry>,
    goal: &ClaimedGoal,
    plan: &GoalPlan,
    log: &(dyn Fn(&str) + Send + Sync),
) -> GoalState {
    let asset = goal.asset_id;
    let mut messages = Vec::new();
    let mut unregistered = Vec::new();
    let mut unrecorded = false;
    for operator in &plan.operators {
        if let Some(entry) = registry.operator(operator) {
            match succeeded_before(database, goal.asset_version_id, entry.id(), entry.version())
                .await
            {
                Ok(true) => continue,
                Ok(false) => {}
                Err(error) => {
                    log(&format!(
                        "{operator} run not recorded for asset {asset}: {}",
                        DatabaseError::from(error)
                    ));
                    unrecorded = true;
                    continue;
                }
            }
        }
        let outcome = run_operator(
            database,
            objects,
            registry.clone(),
            RunRequest {
                operator_id: operator.clone(),
                asset_version_id: goal.asset_version_id,
                goal_id: Some(goal.id),
                actor: goal.actor,
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await;
        match outcome {
            Ok(RunOutcome::Succeeded | RunOutcome::NotAccepted) => {}
            Ok(RunOutcome::Failed(reason)) => {
                log(&format!(
                    "{operator} run failed for asset {asset}: {reason}"
                ));
                messages.push(reason);
            }
            Err(OperationError::UnknownOperator) => unregistered.push(operator.as_str()),
            Err(error @ (OperationError::Unrecorded(_) | OperationError::UnknownVersion)) => {
                log(&format!(
                    "{operator} run not recorded for asset {asset}: {error}"
                ));
                unrecorded = true;
            }
        }
    }
    if unrecorded {
        return GoalState::Running;
    }
    let state = if !messages.is_empty() {
        GoalState::NeedsAttention
    } else if !unregistered.is_empty() {
        GoalState::Blocked
    } else {
        GoalState::Satisfied
    };
    let finished = sqlx::query(
        "UPDATE public.processing_goals \
         SET state = $2, messages = $3, updated_at = clock_timestamp() \
         WHERE id = $1 AND state = 'running'",
    )
    .bind(goal.id)
    .bind(state.as_str())
    .bind(&messages)
    .execute(database.pool())
    .await;
    match finished {
        Ok(_) => {
            if state == GoalState::Blocked {
                for operator in unregistered {
                    log(&format!(
                        "{operator} is not registered; the goal of asset {asset} is blocked"
                    ));
                }
            }
            state
        }
        Err(error) => {
            log(&format!(
                "the goal of asset {asset} could not be finished: {}",
                DatabaseError::from(error)
            ));
            GoalState::Running
        }
    }
}

/// The reason core records for a run that a stopped server left `running`.
pub const STOPPED: &str = "the server stopped before the run ended";

/// What one start recovery changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Recovered {
    /// Runs left `running` by a stopped server, now `failed`.
    pub stopped_runs: u64,
    /// Versions of originals that had no goal and now have a `pending` one.
    pub new_goals: u64,
    /// Goals put back in the queue: `running`, `blocked` and
    /// `needs_attention` goals when the server has managed storage.
    pub requeued: u64,
    /// Without managed storage, the goals that are now `blocked`: every
    /// goal that is not `satisfied`.
    pub blocked: u64,
}

/// The start step, run before the server answers requests, in one
/// transaction:
///
/// 1. every `running` run is recorded `failed` with the reason [`STOPPED`];
/// 2. each version of an original with no goal named `plan.name` gets a
///    `pending` one that no user asked for, queued at its ingest time;
/// 3. with managed storage, every `running`, `blocked` and
///    `needs_attention` goal becomes `pending` with no messages; without
///    it, every goal that is not `satisfied` becomes `blocked`.
///
/// A `satisfied` goal is never changed. Safe only with one server process
/// per database: a second process would see its peer's live runs marked
/// failed (ADR-022). A second call changes nothing more.
pub async fn recover(
    database: &Database,
    has_storage: bool,
    plan: &GoalPlan,
) -> Result<Recovered, DatabaseError> {
    let mut tx = database.pool().begin().await?;
    let stopped_runs = sqlx::query(
        "UPDATE public.operation_runs \
         SET status = 'failed', reason = $1, ended_at = greatest(now(), started_at) \
         WHERE status = 'running'",
    )
    .bind(STOPPED)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let new_goals = sqlx::query(
        "INSERT INTO public.processing_goals \
         (id, asset_version_id, goal, state, actor_user_id, queued_at, updated_at) \
         SELECT gen_random_uuid(), v.id, $1, 'pending', NULL, v.ingested_at, now() \
         FROM public.asset_versions v \
         JOIN public.assets a ON a.id = v.asset_id AND a.origin = 'source' \
         WHERE NOT EXISTS (SELECT 1 FROM public.processing_goals g \
                           WHERE g.asset_version_id = v.id AND g.goal = $1)",
    )
    .bind(&plan.name)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let (requeued, blocked) = if has_storage {
        let requeued = sqlx::query(
            "UPDATE public.processing_goals \
             SET state = 'pending', messages = '{}', updated_at = now() \
             WHERE state IN ('running', 'blocked', 'needs_attention')",
        )
        .execute(&mut *tx)
        .await?
        .rows_affected();
        (requeued, 0)
    } else {
        sqlx::query(
            "UPDATE public.processing_goals \
             SET state = 'blocked', messages = '{}', updated_at = now() \
             WHERE state NOT IN ('satisfied', 'blocked')",
        )
        .execute(&mut *tx)
        .await?;
        let blocked: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM public.processing_goals WHERE state = 'blocked'",
        )
        .fetch_one(&mut *tx)
        .await?;
        (0, blocked as u64)
    };
    tx.commit().await?;
    Ok(Recovered {
        stopped_runs,
        new_goals,
        requeued,
        blocked,
    })
}

#[cfg(test)]
mod tests;
