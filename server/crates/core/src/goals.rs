//! Processing goals: outcomes that must become true for one Asset version
//! (ADR-006). A goal waits in PostgreSQL until a worker carries it out.
//!
//! Core knows nothing of which Operators make up a goal: the host builds a
//! [`GoalPlan`] and hands it in. Ingest records a new original's goal in the
//! same transaction as the Asset, so the goal exists exactly when the Asset
//! does.
use std::fmt;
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
