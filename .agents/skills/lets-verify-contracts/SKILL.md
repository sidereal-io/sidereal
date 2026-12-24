---
name: lets-verify-contracts
description: Use when implementing features, bug fixes, or refactors from a specification. Replaces strict unit-test-first TDD with a Constrain-Verify-Synthesize workflow built around types, black-box acceptance tests, and system invariants.
---

# Constrain, Verify, Synthesize

Do **not** write mock-heavy unit tests before the implementation exists. Premature unit tests lock in bad internal architecture and encourage brittle mocks. Instead, constrain the solution space with types and contracts first, verify behavior at public boundaries with tests that fail until the code exists, and then synthesize the implementation cleanly.

## Phase 1: Constrain (Contracts & Types First)

Before writing implementation logic, define the exact boundaries of the change:

1. **Define Data Shapes & Interfaces:** Write all public types, schemas (e.g., TypeScript interfaces, Zod/Pydantic schemas, Go structs/interfaces, Rust traits), and function signatures first.
2. **Document Invariants:** Add brief docstrings on public entry points stating pre-conditions, post-conditions, and error states.
3. **Establish the Red State via Compiler:** Run the type-checker, linter, or compiler. The build must recognize the new contracts before you write business logic.

## Phase 2: Verify (Black-Box & Invariants)

Write these tests before the implementation, strictly from the **original specification** and the Phase 1 contracts, not from any internal code structure. Run them: each must fail because the behavior is missing, and pass once Phase 3 builds it.

### 1. Black-Box Acceptance Tests (Primary)
* Test exclusively through the **highest public boundary** (CLI command, HTTP/RPC endpoint, public module API, or database state transition).
* Use real dependencies, in-memory stores, or ephemeral containers rather than mocks.
* Assert on observable outcomes (return values, exit codes, persisted state, emitted events)—never on internal call counts or private state.

### 2. Property-Based & Invariant Tests (For Logic-Heavy Code)
When implementing parsers, algorithms, state machines, or financial/math rules, prefer property-based tests (e.g., `fast-check`, `hypothesis`, `proptest`, `rapid`) over hardcoded example lists:
* **Round-trip properties:** `decode(encode(x)) == x`
* **Idempotency:** `f(f(x)) == f(x)`
* **Conservation/Invariants:** Domain rules that must hold across all valid inputs.

### 3. Targeted Unit Tests (Exception Only)
Write a narrow unit test *only* for:
* A specific regression bug fix (reproduce the bug at the lowest *public* boundary possible; Phase 3 fixes it).

## Phase 3: Synthesize (Implementation)

Implement the logic to satisfy the spec and the contracts from Phase 1:

1. **Top-Down Cohesion:** Write the cleanest internal structure needed to fulfill the public contract. Refactor internal helpers freely without worrying about breaking internal tests.
2. **Zero Premature Unit Tests:** Do not write isolated unit tests for private helpers or internal collaborators during this phase.
3. **Static Verification:** Run the compiler, type-checker, and linter until there are zero errors or warnings.
4. **Targeted Unit Tests (Exception Only):** The one exception to item 2: once it exists, a pure function with complex branching logic that is awkward to trigger from the public boundary may get a narrow unit test.

## Hard Rules (Anti-Patterns to Reject)

* **NO Internal Mocks:** Never mock internal functions, modules, or classes (`jest.mock`, `vi.mock`, `unittest.mock.patch` on internal code). Only mock true external I/O boundaries (third-party HTTP APIs, system clock, randomness) if a real/local substitute is unavailable.
* **NO Tautological Tests:** Never test language features, type guarantees already enforced by the compiler, trivial getters/setters, or framework wiring.
* **NO Coverage Padding:** Do not write low-value tests solely to inflate line-coverage metrics. Every test must guard a real spec requirement or invariant.
* **NO Implementation Coupling:** If refactoring internal code without changing external behavior breaks a test, the test is flawed—rewrite or delete it.

## Exit Criteria

Before marking the task complete:
- [ ] All public contracts/types are defined and pass strict type-checking/linting.
- [ ] Every requirement in the spec is covered by at least one black-box acceptance or invariant test.
- [ ] Zero tests assert on internal implementation details or mock internal collaborators.
- [ ] The full test suite passes cleanly.
