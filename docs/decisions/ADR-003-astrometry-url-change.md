# 003: In-flight plate-solving jobs when the Astrometry API URL changes

**Status:** Accepted
**Date:** 2026-12-15
**Context:** #571 adds a configurable Astrometry.net API URL so plate solving can use a local instance.

## Problem

A job row stores only the remote submission and job ids, not which instance issued them. The spec rules out a per-job instance. When the URL changes while jobs are `processing`, the next poll sends the old ids to the new instance. Submission ids are small integers on every instance: a local instance's submission `7` is also an old public submission on nova.astrometry.net. Polling the wrong instance can then mark the job solved and write another image's coordinates, tags and annotations onto the user's image.

## Options

### Option A: Keep polling with the current URL
**Pros:**
- No extra code.

**Cons:**
- Can attach a stranger's solve to an image (above).

### Option B: Refuse to save a new URL while jobs are processing
**Pros:**
- No job is lost.

**Cons:**
- A job stuck on an unreachable instance blocks the change indefinitely, which is the moment a user most wants to switch.

### Option C: Mark processing jobs failed when the URL changes
**Pros:**
- A wrong solve can never be attached. Saving is never blocked.
- The user sees how many jobs were stopped, and can resubmit them.

**Cons:**
- Jobs that would have finished on the old instance need resubmitting.

### Option D: Store the instance URL on each job
**Pros:**
- Jobs finish on the instance that accepted them.

**Cons:**
- Needs a schema migration (SQLite and Postgres), which the spec ruled out for this change.

## Recommendation

Option C. It is correct by construction, and costs only a resubmit, which is cheap. Option D is the long-term fix if switching instances becomes common.

## Decision

Accepted 2026-12-15: Option C. Changing the API URL marks processing jobs failed with a resubmit message. Revisit Option D if users switch instances often.
