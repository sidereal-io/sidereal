-- One processing goal per Asset version and goal name: an outcome that must
-- become true for that version. A worker claims `pending` goals in
-- `queued_at` order. Only a goal that needs attention keeps messages: the
-- reasons of the runs that failed, in run order.
CREATE TABLE public.processing_goals (
    id UUID PRIMARY KEY,
    asset_version_id UUID NOT NULL REFERENCES public.asset_versions (id),
    goal TEXT NOT NULL CHECK (goal <> ''),
    state TEXT NOT NULL
        CHECK (state IN ('pending', 'running', 'blocked', 'satisfied', 'needs_attention')),
    actor_user_id BIGINT REFERENCES public.users (id),
    messages TEXT[] NOT NULL DEFAULT '{}',
    queued_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    UNIQUE (asset_version_id, goal),
    CHECK (state = 'needs_attention' OR cardinality(messages) = 0)
);
CREATE INDEX processing_goals_queue ON public.processing_goals (state, queued_at);

-- A run names the goal it served. Runs recorded before goals existed name
-- none, and a run for a goal no user asked for records no user.
ALTER TABLE public.operation_runs
    ADD COLUMN goal_id UUID REFERENCES public.processing_goals (id);
ALTER TABLE public.operation_runs ALTER COLUMN actor_user_id DROP NOT NULL;

-- A goal reuses a run that already succeeded for the same version, Operator
-- id and Operator version; this keeps that lookup an index probe.
CREATE INDEX operation_runs_succeeded
    ON public.operation_runs (asset_version_id, operator_id, operator_version)
    WHERE status = 'succeeded';
