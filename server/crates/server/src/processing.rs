//! The one worker that carries out processing goals after the upload has
//! answered, and the start step that puts unfinished goals back in its
//! queue (ADR-022).
//!
//! Goals wait as rows in PostgreSQL. The worker claims the oldest `pending`
//! goal, carries it out, and claims the next; when none is left it waits
//! until an upload wakes it. Each goal runs in its own task, so a panic
//! leaves that goal `running` for the next start and the worker goes on.
//!
//! The worker asks for the goal's Asset message after each claim and after
//! each return from the goal's task; the start step asks for none.
use crate::{assets::Library, Log};
use sidereal_core::{
    database::{Database, DatabaseError},
    goals::{self, carry_out, claim_next},
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tokio::{sync::Notify, task::AbortHandle};

/// How long the worker waits after a claim that failed, as when PostgreSQL
/// is unavailable, before it tries again.
pub const RETRY: Duration = Duration::from_secs(5);

/// The state one server's worker shares with the upload and the tests.
#[derive(Default)]
pub(crate) struct Worker {
    /// Woken by each upload once its Asset's transaction has ended.
    wake: Notify,
    /// Whether the worker is claiming or carrying out a goal.
    holding: AtomicBool,
    started: AtomicBool,
    /// The loop's task and the task of the goal it carries out, so a test
    /// can stop both as a stopped process would.
    tasks: Mutex<Tasks>,
}

#[derive(Default)]
struct Tasks {
    main: Option<AbortHandle>,
    goal: Option<AbortHandle>,
}

impl Worker {
    pub(crate) fn wake(&self) {
        self.wake.notify_one();
    }

    pub(crate) fn holds_goal(&self) -> bool {
        self.holding.load(Ordering::SeqCst)
    }

    /// Stop the loop and the goal it carries out, at once.
    pub(crate) fn stop(&self) {
        let mut tasks = lock(&self.tasks);
        for task in [tasks.goal.take(), tasks.main.take()].into_iter().flatten() {
            task.abort();
        }
        self.holding.store(false, Ordering::SeqCst);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Start `library`'s worker over `database`, writing its lines to `log`. A
/// library with no managed storage starts none: its goals are `blocked`.
/// A second call for the same library starts nothing more.
pub(crate) fn start(library: &Library, database: Database, log: Log) {
    let worker = library.worker();
    let Some(objects) = library.objects() else {
        return;
    };
    if worker.started.swap(true, Ordering::SeqCst) {
        return;
    }
    let (registry, plan) = (library.registry(), library.plan_handle());
    let announcer = library.announcer();
    let looping = worker.clone();
    let main = tokio::spawn(async move {
        let worker = looping;
        loop {
            worker.holding.store(true, Ordering::SeqCst);
            match claim_next(&database, &plan.name).await {
                Ok(Some(goal)) => {
                    // The claim set the goal `running`.
                    announcer.request(&plan.name, goal.asset_id);
                    let task = tokio::spawn({
                        let (database, objects, registry, plan, log) = (
                            database.clone(),
                            objects.clone(),
                            registry.clone(),
                            plan.clone(),
                            log.clone(),
                        );
                        let goal = goal.clone();
                        async move {
                            carry_out(&database, &objects, registry, &goal, &plan, &|line| {
                                log.line(line)
                            })
                            .await
                        }
                    });
                    lock(&worker.tasks).goal = Some(task.abort_handle());
                    match task.await {
                        // Whatever state it returns, `running` included
                        // when it could not record one, as PostgreSQL holds
                        // it now.
                        Ok(_) => announcer.request(&plan.name, goal.asset_id),
                        // A goal task that panicked or was aborted
                        // announces nothing more.
                        Err(error) if error.is_panic() => {
                            log.line(&format!(
                                "the goal of asset {} stopped: its task panicked; \
                                 it runs again at the next start",
                                goal.asset_id
                            ));
                        }
                        Err(_) => {}
                    }
                    lock(&worker.tasks).goal = None;
                    worker.holding.store(false, Ordering::SeqCst);
                }
                Ok(None) => {
                    worker.holding.store(false, Ordering::SeqCst);
                    worker.wake.notified().await;
                }
                Err(error) => {
                    worker.holding.store(false, Ordering::SeqCst);
                    log.line(&format!("processing goals could not be claimed: {error}"));
                    tokio::time::sleep(RETRY).await;
                }
            }
        }
    });
    lock(&worker.tasks).main = Some(main.abort_handle());
}

/// The start step, before the server answers requests: record every run a
/// stopped server left `running` as failed, give each original with no goal
/// a `pending` one, and put every unfinished goal back in the queue, or,
/// with no managed storage, block it. A failure stops the start.
pub async fn recover(
    database: &Database,
    library: &Library,
    log: &Log,
) -> Result<(), DatabaseError> {
    let recovered = goals::recover(database, library.objects().is_some(), library.plan()).await?;
    if library.objects().is_none() && recovered.blocked > 0 {
        log.line(&format!(
            "{} processing goals are blocked: this server has no managed storage",
            recovered.blocked
        ));
    }
    Ok(())
}
