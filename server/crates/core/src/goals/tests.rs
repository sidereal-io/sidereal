//! Claiming and carrying out processing goals, and recovering them at
//! start, against a real database and paired storage.
use super::*;
use crate::{
    assets::AssetRecord,
    operations::fixture::{registry, Fixture, Scripted, GOAL},
};
use sidereal_plugin_abi::{AssetContext, Operator, OperatorError};
use sqlx::Executor;
use std::sync::{atomic::Ordering, Mutex};

/// A test Operator `id` at `version` that accepts `image/x-test`, the
/// fixture's media type, and runs `script`.
fn scripted(
    id: &'static str,
    version: &'static str,
    script: fn(&mut AssetContext<'_>) -> Result<(), OperatorError>,
) -> Box<dyn Operator> {
    Box::new(Scripted {
        id,
        version,
        writes: &[],
        accepts: &["image/x-test"],
        makes_previews: false,
        script,
    })
}

fn succeeds(_: &mut AssetContext<'_>) -> Result<(), OperatorError> {
    Ok(())
}

fn plan(operators: &[&str]) -> GoalPlan {
    GoalPlan {
        name: GOAL.to_owned(),
        operators: operators.iter().map(|&id| id.to_owned()).collect(),
    }
}

/// The lines a carry-out logged.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<String>>>);

impl Lines {
    fn sink(&self) -> impl Fn(&str) + Send + Sync {
        let lines = self.0.clone();
        move |line: &str| lines.lock().unwrap().push(line.to_owned())
    }
    fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

/// One stored goal: its state, messages and user.
type GoalRow = (String, Vec<String>, Option<i64>);

impl Fixture {
    /// Claim the next goal, which must exist, and carry it out under `plan`.
    async fn carry(&self, plan: &GoalPlan, lines: &Lines) -> (ClaimedGoal, GoalState) {
        self.carry_with(self.registry.clone(), plan, lines).await
    }

    async fn carry_with(
        &self,
        registry: Arc<Registry>,
        plan: &GoalPlan,
        lines: &Lines,
    ) -> (ClaimedGoal, GoalState) {
        let goal = claim_next(&self.database, &plan.name)
            .await
            .unwrap()
            .expect("a pending goal");
        let state = carry_out(
            &self.database,
            &self.objects,
            registry,
            &goal,
            plan,
            &lines.sink(),
        )
        .await;
        (goal, state)
    }

    async fn goal_of(&self, version: &AssetRecord) -> GoalRow {
        sqlx::query_as(
            "SELECT state, messages, actor_user_id FROM public.processing_goals \
             WHERE asset_version_id = $1",
        )
        .bind(version.version.id)
        .fetch_one(&mut self.conn().await)
        .await
        .unwrap()
    }

    /// Put every goal back in the queue, as a start does.
    async fn requeue(&self) {
        self.conn()
            .await
            .execute(
                "UPDATE public.processing_goals SET state = 'pending', messages = '{}' \
                 WHERE state <> 'satisfied'",
            )
            .await
            .unwrap();
    }

    /// The runs of `operator`, as (status, operator version).
    async fn runs_of(&self, operator: &str) -> Vec<(String, String)> {
        self.runs()
            .await
            .into_iter()
            .filter(|run| run.operator_id == operator)
            .map(|run| (run.status, run.operator_version))
            .collect()
    }
}

#[tokio::test]
async fn carry_a_goal_whose_runs_succeed_is_satisfied_and_each_run_names_it() {
    let fixture = Fixture::new(|r| {
        r.register_operator(scripted("test.first", "1", succeeds));
        r.register_operator(scripted("test.second", "1", succeeds));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let lines = Lines::default();
    let (goal, state) = fixture
        .carry(&plan(&["test.first", "test.second"]), &lines)
        .await;
    assert_eq!(state, GoalState::Satisfied);
    assert_eq!(goal.asset_version_id, version.version.id);
    assert_eq!(goal.asset_id, version.id);
    assert_eq!(
        fixture.goal_of(&version).await,
        ("satisfied".to_owned(), vec![], Some(fixture.nova))
    );
    let runs = fixture.runs().await;
    let operators: Vec<_> = runs.iter().map(|run| run.operator_id.as_str()).collect();
    assert_eq!(operators, ["test.first", "test.second"]);
    for run in &runs {
        assert_eq!(run.status, "succeeded");
        assert_eq!(run.goal_id, Some(goal.id));
        assert_eq!(run.actor, Some(fixture.nova));
    }
    assert!(lines.all().is_empty(), "{:?}", lines.all());
}

#[tokio::test]
async fn carry_an_operator_that_does_not_accept_the_version_counts_as_done() {
    let fixture = Fixture::new(|r| {
        r.register_operator(scripted("test.first", "1", succeeds));
        r.register_operator(Box::new(Scripted {
            id: "test.jpeg-only",
            version: "1",
            writes: &[],
            accepts: &["image/jpeg"],
            makes_previews: false,
            script: succeeds,
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let (_, state) = fixture
        .carry(&plan(&["test.first", "test.jpeg-only"]), &Lines::default())
        .await;
    assert_eq!(state, GoalState::Satisfied);
    assert!(fixture.runs_of("test.jpeg-only").await.is_empty());
    assert_eq!(fixture.goal_of(&version).await.0, "satisfied");
}

#[tokio::test]
async fn carry_failed_runs_make_the_goal_need_attention_with_each_reason_in_run_order() {
    let fixture = Fixture::new(|r| {
        r.register_operator(scripted("test.header", "1", |_| {
            Err(OperatorError::Failed(
                "the JPEG header could not be read".into(),
            ))
        }));
        r.register_operator(scripted("test.size", "1", succeeds));
        r.register_operator(scripted("test.preview", "1", |_| {
            Err(OperatorError::Failed(
                "the JPEG image could not be decoded".into(),
            ))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let lines = Lines::default();
    let (_, state) = fixture
        .carry(&plan(&["test.header", "test.size", "test.preview"]), &lines)
        .await;
    assert_eq!(state, GoalState::NeedsAttention);
    let (state, messages, _) = fixture.goal_of(&version).await;
    assert_eq!(state, "needs_attention");
    assert_eq!(
        messages,
        [
            "the JPEG header could not be read",
            "the JPEG image could not be decoded"
        ]
    );
    assert_eq!(
        fixture.runs_of("test.size").await,
        [("succeeded".to_owned(), "1".to_owned())]
    );
    assert_eq!(
        lines.all(),
        [
            format!(
                "test.header run failed for asset {}: the JPEG header could not be read",
                version.id
            ),
            format!(
                "test.preview run failed for asset {}: the JPEG image could not be decoded",
                version.id
            ),
        ]
    );
}

static PREVIEW_FAILED_ONCE: AtomicBool = AtomicBool::new(false);

#[tokio::test]
async fn carry_a_re_run_reuses_each_run_that_already_succeeded() {
    let fixture = Fixture::new(|r| {
        r.register_operator(scripted("test.size", "1", succeeds));
        r.register_operator(scripted("test.header", "1", succeeds));
        r.register_operator(scripted("test.preview", "1", |_| {
            if PREVIEW_FAILED_ONCE.swap(true, Ordering::SeqCst) {
                Ok(())
            } else {
                Err(OperatorError::Failed("the preview failed once".into()))
            }
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let plan = plan(&["test.size", "test.header", "test.preview"]);
    let (_, first) = fixture.carry(&plan, &Lines::default()).await;
    assert_eq!(first, GoalState::NeedsAttention);
    fixture.requeue().await;
    let (_, second) = fixture.carry(&plan, &Lines::default()).await;
    assert_eq!(second, GoalState::Satisfied);
    let succeeded = ("succeeded".to_owned(), "1".to_owned());
    assert_eq!(
        fixture.runs_of("test.size").await,
        std::slice::from_ref(&succeeded)
    );
    assert_eq!(
        fixture.runs_of("test.header").await,
        std::slice::from_ref(&succeeded)
    );
    assert_eq!(
        fixture.runs_of("test.preview").await,
        [("failed".to_owned(), "1".to_owned()), succeeded]
    );
    assert_eq!(fixture.goal_of(&version).await.0, "satisfied");
}

#[tokio::test]
async fn carry_a_new_operator_version_runs_again() {
    let fixture = Fixture::new(|r| r.register_operator(scripted("test.size", "1", succeeds))).await;
    fixture.version(b"abc").await;
    let plan = plan(&["test.size"]);
    fixture.carry(&plan, &Lines::default()).await;
    sqlx::query("UPDATE public.processing_goals SET state = 'pending'")
        .execute(&mut fixture.conn().await)
        .await
        .unwrap();
    let upgraded = registry(|r| r.register_operator(scripted("test.size", "2", succeeds)));
    let (_, state) = fixture.carry_with(upgraded, &plan, &Lines::default()).await;
    assert_eq!(state, GoalState::Satisfied);
    assert_eq!(
        fixture.runs_of("test.size").await,
        [
            ("succeeded".to_owned(), "1".to_owned()),
            ("succeeded".to_owned(), "2".to_owned())
        ]
    );
}

#[tokio::test]
async fn carry_an_operator_that_is_not_registered_blocks_the_goal() {
    let fixture = Fixture::new(|r| {
        r.register_operator(scripted("test.size", "1", succeeds));
        r.register_operator(scripted("test.preview", "1", succeeds));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let lines = Lines::default();
    let (_, state) = fixture
        .carry(
            &plan(&["test.size", "test.missing", "test.preview"]),
            &lines,
        )
        .await;
    assert_eq!(state, GoalState::Blocked);
    assert_eq!(
        fixture.goal_of(&version).await,
        ("blocked".to_owned(), vec![], Some(fixture.nova))
    );
    assert_eq!(fixture.runs_of("test.size").await.len(), 1);
    assert_eq!(fixture.runs_of("test.preview").await.len(), 1);
    assert_eq!(
        lines.all(),
        [format!(
            "test.missing is not registered; the goal of asset {} is blocked",
            version.id
        )]
    );
}

#[tokio::test]
async fn carry_a_failure_wins_over_an_operator_that_is_not_registered() {
    let fixture = Fixture::new(|r| {
        r.register_operator(scripted("test.size", "1", |_| {
            Err(OperatorError::Failed("the size could not be read".into()))
        }));
    })
    .await;
    let version = fixture.version(b"abc").await;
    let lines = Lines::default();
    let (_, state) = fixture
        .carry(&plan(&["test.missing", "test.size"]), &lines)
        .await;
    assert_eq!(state, GoalState::NeedsAttention);
    assert_eq!(
        fixture.goal_of(&version).await.1,
        ["the size could not be read"]
    );
    assert!(lines.all().iter().all(|line| !line.contains("blocked")));
}

#[tokio::test]
async fn carry_runs_that_cannot_be_recorded_leave_the_goal_running() {
    let fixture = Fixture::new(|r| {
        r.register_operator(scripted("test.size", "1", succeeds));
        r.register_operator(scripted("test.header", "1", succeeds));
    })
    .await;
    let version = fixture.version(b"abc").await;
    fixture
        .conn()
        .await
        .execute(
            "CREATE FUNCTION public.refuse() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected'; END $$;
             CREATE TRIGGER refuse BEFORE INSERT ON public.operation_runs FOR EACH ROW EXECUTE FUNCTION public.refuse();",
        )
        .await
        .unwrap();
    let lines = Lines::default();
    let (_, state) = fixture
        .carry(&plan(&["test.size", "test.header"]), &lines)
        .await;
    assert_eq!(state, GoalState::Running);
    assert_eq!(fixture.goal_of(&version).await.0, "running");
    let lines = lines.all();
    assert_eq!(lines.len(), 2, "{lines:?}");
    let prefix = |operator: &str| format!("{operator} run not recorded for asset {}:", version.id);
    assert!(lines[0].starts_with(&prefix("test.size")), "{lines:?}");
    assert!(lines[1].starts_with(&prefix("test.header")), "{lines:?}");
    assert!(fixture.runs().await.is_empty());
}

#[tokio::test]
async fn claim_takes_the_oldest_pending_goal_and_none_when_the_queue_is_empty() {
    let fixture = Fixture::new(|_| {}).await;
    let first = fixture.version(b"first").await;
    let second = fixture.version(b"second").await;
    let claimed = claim_next(&fixture.database, GOAL).await.unwrap().unwrap();
    assert_eq!(claimed.asset_version_id, first.version.id);
    assert_eq!(claimed.actor, Some(fixture.nova));
    assert_eq!(fixture.goal_of(&first).await.0, "running");
    assert_eq!(fixture.goal_of(&second).await.0, "pending");
    let next = claim_next(&fixture.database, GOAL).await.unwrap().unwrap();
    assert_eq!(next.asset_version_id, second.version.id);
    assert_eq!(claim_next(&fixture.database, GOAL).await.unwrap(), None);
    assert_eq!(claim_next(&fixture.database, "other").await.unwrap(), None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn claim_two_concurrent_claims_never_take_the_same_goal() {
    let fixture = Fixture::new(|_| {}).await;
    for n in 0..8u8 {
        fixture.version(&[b'v', n]).await;
    }
    let claims: Vec<_> = (0..16)
        .map(|_| {
            let database = fixture.database.clone();
            tokio::spawn(async move { claim_next(&database, GOAL).await })
        })
        .collect();
    let mut taken = Vec::new();
    for claim in claims {
        if let Some(goal) = claim.await.unwrap().unwrap() {
            taken.push(goal.id);
        }
    }
    assert_eq!(taken.len(), 8);
    taken.sort();
    taken.dedup();
    assert_eq!(taken.len(), 8);
}

impl Fixture {
    async fn set_goal(&self, version: &AssetRecord, state: &str, messages: &[&str]) {
        sqlx::query(
            "UPDATE public.processing_goals SET state = $2, messages = $3 \
             WHERE asset_version_id = $1",
        )
        .bind(version.version.id)
        .bind(state)
        .bind(messages)
        .execute(&mut self.conn().await)
        .await
        .unwrap();
    }

    async fn recover(&self, has_storage: bool) -> Recovered {
        recover(&self.database, has_storage, &plan(&["test.size"]))
            .await
            .unwrap()
    }

    /// Every goal and run row, as text, for comparing whole states.
    async fn snapshot(&self) -> String {
        sqlx::query_scalar(
            "SELECT coalesce((SELECT string_agg(g::text, ';' ORDER BY g.id) \
             FROM public.processing_goals g), '') || '|' || \
             coalesce((SELECT string_agg(r::text, ';' ORDER BY r.id) \
             FROM public.operation_runs r), '')",
        )
        .fetch_one(&mut self.conn().await)
        .await
        .unwrap()
    }

    /// Insert a `running` run of `test.size` over `version`, as a server
    /// that stopped mid-run leaves it.
    async fn running_run(&self, version: &AssetRecord) -> Uuid {
        sqlx::query_scalar(
            "INSERT INTO public.operation_runs \
             (id, operator_id, operator_version, asset_version_id, actor_user_id, status, \
              started_at) \
             VALUES (gen_random_uuid(), 'test.size', '1', $1, $2, 'running', now()) \
             RETURNING id",
        )
        .bind(version.version.id)
        .bind(self.nova)
        .fetch_one(&mut self.conn().await)
        .await
        .unwrap()
    }
}

#[tokio::test]
async fn recover_records_a_run_a_stopped_server_left_running_failed() {
    let fixture = Fixture::new(|_| {}).await;
    let version = fixture.version(b"abc").await;
    let run = fixture.running_run(&version).await;
    let recovered = fixture.recover(true).await;
    assert_eq!(recovered.stopped_runs, 1);
    let runs = fixture.runs().await;
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].id, run);
    assert_eq!(runs[0].status, "failed");
    assert_eq!(
        runs[0].reason.as_deref(),
        Some("the server stopped before the run ended")
    );
    assert_eq!(runs[0].ended_after_start, Some(true));
}

#[tokio::test]
async fn recover_gives_each_original_with_no_goal_a_pending_one_and_a_derived_version_none() {
    let fixture = Fixture::new(|_| {}).await;
    let older = fixture.version(b"older").await;
    let current = fixture.version(b"current").await;
    sqlx::query("DELETE FROM public.processing_goals WHERE asset_version_id = $1")
        .bind(older.version.id)
        .execute(&mut fixture.conn().await)
        .await
        .unwrap();
    let derived = Uuid::new_v4();
    fixture
        .conn()
        .await
        .execute(sqlx::AssertSqlSafe(format!(
            "BEGIN; \
             INSERT INTO public.assets (id, kind, name, current_version_id, origin) \
             VALUES ('{derived}', 'image', 'older.png', '{derived}', 'derived'); \
             INSERT INTO public.asset_versions (id, asset_id, content_hash, byte_size, \
             media_type, source_id, source_version, ingested_at) \
             VALUES ('{derived}', '{derived}', '{}', 1, 'image/jpeg', 'test.preview', '1', now()); \
             COMMIT;",
            "e".repeat(64)
        )))
        .await
        .unwrap();
    let recovered = fixture.recover(true).await;
    assert_eq!(recovered.new_goals, 1);
    assert_eq!(
        fixture.goal_of(&older).await,
        ("pending".to_owned(), vec![], None)
    );
    assert_eq!(
        fixture.goal_of(&current).await,
        ("pending".to_owned(), vec![], Some(fixture.nova))
    );
    let derived_goals: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM public.processing_goals WHERE asset_version_id = $1",
    )
    .bind(derived)
    .fetch_one(&mut fixture.conn().await)
    .await
    .unwrap();
    assert_eq!(derived_goals, 0);
}

#[tokio::test]
async fn recover_with_storage_requeues_every_goal_that_is_not_satisfied() {
    let fixture = Fixture::new(|_| {}).await;
    let running = fixture.version(b"running").await;
    let blocked = fixture.version(b"blocked").await;
    let attention = fixture.version(b"attention").await;
    let satisfied = fixture.version(b"satisfied").await;
    fixture.set_goal(&running, "running", &[]).await;
    fixture.set_goal(&blocked, "blocked", &[]).await;
    fixture
        .set_goal(
            &attention,
            "needs_attention",
            &["the TIFF image type is not supported"],
        )
        .await;
    fixture.set_goal(&satisfied, "satisfied", &[]).await;
    let recovered = fixture.recover(true).await;
    assert_eq!(recovered.requeued, 3);
    for version in [&running, &blocked, &attention] {
        assert_eq!(fixture.goal_of(version).await.0, "pending");
        assert!(fixture.goal_of(version).await.1.is_empty());
    }
    assert_eq!(fixture.goal_of(&satisfied).await.0, "satisfied");
}

#[tokio::test]
async fn recover_without_storage_blocks_every_goal_that_is_not_satisfied() {
    let fixture = Fixture::new(|_| {}).await;
    let pending = fixture.version(b"pending").await;
    let running = fixture.version(b"running").await;
    let attention = fixture.version(b"attention").await;
    let satisfied = fixture.version(b"satisfied").await;
    fixture.set_goal(&running, "running", &[]).await;
    fixture
        .set_goal(&attention, "needs_attention", &["a run failed"])
        .await;
    fixture.set_goal(&satisfied, "satisfied", &[]).await;
    let recovered = fixture.recover(false).await;
    assert_eq!(recovered.blocked, 3);
    assert_eq!(recovered.requeued, 0);
    for version in [&pending, &running, &attention] {
        assert_eq!(
            fixture.goal_of(version).await,
            ("blocked".to_owned(), vec![], Some(fixture.nova))
        );
    }
    assert_eq!(fixture.goal_of(&satisfied).await.0, "satisfied");
    assert!(fixture.runs().await.is_empty());
}

#[tokio::test]
async fn recover_a_second_call_changes_nothing_more() {
    for has_storage in [true, false] {
        let fixture = Fixture::new(|_| {}).await;
        let attention = fixture.version(b"attention").await;
        let orphan = fixture.version(b"orphan").await;
        fixture.running_run(&attention).await;
        fixture
            .set_goal(&attention, "needs_attention", &["a run failed"])
            .await;
        sqlx::query("DELETE FROM public.processing_goals WHERE asset_version_id = $1")
            .bind(orphan.version.id)
            .execute(&mut fixture.conn().await)
            .await
            .unwrap();
        fixture.recover(has_storage).await;
        let after_first = fixture.snapshot().await;
        let second = fixture.recover(has_storage).await;
        assert_eq!(
            (second.stopped_runs, second.new_goals, second.requeued),
            (0, 0, 0)
        );
        assert_eq!(fixture.snapshot().await, after_first);
    }
}

#[tokio::test]
async fn recover_then_carry_out_ends_a_stopped_goal_satisfied() {
    let fixture = Fixture::new(|r| r.register_operator(scripted("test.size", "1", succeeds))).await;
    let version = fixture.version(b"abc").await;
    let claimed = claim_next(&fixture.database, GOAL).await.unwrap().unwrap();
    assert_eq!(claimed.asset_version_id, version.version.id);
    fixture.running_run(&version).await;
    fixture.recover(true).await;
    let (_, state) = fixture
        .carry(&plan(&["test.size"]), &Lines::default())
        .await;
    assert_eq!(state, GoalState::Satisfied);
    assert_eq!(
        fixture.runs_of("test.size").await,
        [
            ("failed".to_owned(), "1".to_owned()),
            ("succeeded".to_owned(), "1".to_owned())
        ]
    );
}
