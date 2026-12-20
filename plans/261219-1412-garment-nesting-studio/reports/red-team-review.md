# Red Team Review — IT Hackathon 2026 CAD Nesting Studio Plan

**Date:** 2026-12-19  
**Reviewers (Full Tier — 6 Phases):**
1. Security Adversary (Fact Checker)
2. Failure Mode Analyst (Flow Tracer)
3. Assumption Destroyer (Scope Auditor)
4. Scope & Complexity Critic (Contract Verifier — `HOLD SCOPE`)

**Deduplicated Findings:** 15 (9 Critical, 5 High, 1 Medium) — **15 Accepted**, **0 Rejected** (all 15 passed `path/to/file.ext:NNN` evidence filter and were approved by user).

---

## Adjudicated Findings

### Finding 1: Unbounded Inputs/Outputs OOM & Quadratic `/api/validate` DoS + Unaccelerated Checker — CRITICAL
- **Reviewers:** Security Adversary, Failure Mode Analyst, Assumption Destroyer
- **Location:** Phase 1, Phase 2, Phase 3, Phase 4
- **Disposition:** Accept (Applied to Phases 1, 2, 3, 4)
- **Rationale:** Verified at `phase-01:19,56-57,76`, `phase-02:43,67`, `phase-03:20,24`, `phase-04:26`. Bounded `L/W/radius/|coord|/placements/violations`, wired `EdgeBvh` + bounded grid (`<= 65_536` cells) into `checker::validate_exact`, offloaded `/api/validate` to `tokio::task::spawn_blocking`, and added single-flight `AbortController` + `layoutRevision` guard.

### Finding 2: Checker Geometric Bypasses (`NaN`, Non-Simple Polygons, `set_id`) & Non-Unique `(set_id, piece_id)` Indexing — CRITICAL
- **Reviewers:** Security Adversary, Scope & Contract Critic
- **Location:** Phase 1, Phase 4
- **Disposition:** Accept (Applied to Phases 1, 4)
- **Rationale:** Verified at `phase-01:19,22-25,76,82`, `phase-04:20`. Added `is_simple_polygon` check, algebraic `SO(2)` `(C/R, S/R)` with `R <= 1e-15` guard, fail-closed `NaN`-safe checks, `set_id >= 1`, `Q.len() == P.len()`, `placement_index_a/b` on `Violation`, and unique `instanceId` on `EditorPlacementState`.

### Finding 3: `ActiveJob` Overwrite Race, Missing SSE Disconnect `Drop` Guard & `Ctrl+C` Hang — CRITICAL
- **Reviewers:** Failure Mode Analyst, Assumption Destroyer, Security Adversary, Scope & Contract Critic
- **Location:** Phase 2, Phase 3, Phase 5
- **Disposition:** Accept (Applied to Phases 3, 5)
- **Rationale:** Verified at `phase-03:21,50-52,65,71`, `phase-05:28`. Keyed `ActiveJob` by monotonic `job_id` + `Notify` completion await, added RAII SSE `Drop` cancellation guard, switched progress transport to non-blocking `try_send`, and cancelled `ActiveJob` inside `Ctrl+C` shutdown.

### Finding 4: HITL `locked_placements` Schema Mismatch, Quantity Underflow, Boundary-Lock Rejection & Missing Error Contract — CRITICAL
- **Reviewers:** Scope & Contract Critic, Failure Mode Analyst, Assumption Destroyer, Security Adversary
- **Location:** Phase 1, Phase 2, Phase 3, Phase 4
- **Disposition:** Accept (Applied to Phases 1, 2, 3, 4)
- **Rationale:** Verified at `phase-02:29,39,68,82,110`, `phase-03:25`, `phase-04:20,50,93`. Unified `LockedPlacement = Placement`, removed `cancel_flag` from `SolverConfig`, added `validate_locked_placements` (`count <= quantity`, locked-vs-locked `>= 1.0 - 1e-6`), pre-flight HTTP `422` JSON + SSE `event: error`, `max_locked_set_id + 1` allocation, `L_used_unlocked` promotion check, and immutable locked piece pinning.

### Finding 5: Root Workspace `Cargo.lock` Pollution Violating Zero-Network Anti-Cheat Invariant — CRITICAL
- **Reviewers:** Security Adversary, Failure Mode Analyst
- **Location:** Phase 1, Phase 3, Phase 6, `plan.md`
- **Disposition:** Accept (Applied to `plan.md` and Phases 1, 3, 4, 5, 6)
- **Rationale:** Verified at `phase-01:29`, `phase-03:61-62`. Excluded `crates/nesting-server` from root `Cargo.toml` (`exclude = ["crates/nesting-server"]`) with standalone `crates/nesting-server/Cargo.lock`, guaranteeing root `Cargo.lock` has zero network crates.

### Finding 6: Late Dataset Fetch Postponing Real Schema/Geometry Validation Until Phase 5 — CRITICAL
- **Reviewers:** Assumption Destroyer
- **Location:** Phase 1, Phase 5
- **Disposition:** Accept (Applied to Phases 1, 5)
- **Rationale:** Verified at `plan.md:38-42`, `phase-05:59`. Moved `scripts/fetch-dataset.ps1` (checking all 1,000 non-empty files) and `nesting-cli validate-dataset` into Phase 1.

### Finding 7: Solver Geometry Defects (Non-Monotonic `slide_left_exact`, `EdgeBVH` Invalidation/Self-Collision, Hardcoded `delta_sheet`) — CRITICAL
- **Reviewers:** Assumption Destroyer, Failure Mode Analyst, Scope & Contract Critic
- **Location:** Phase 1, Phase 2, `plan.md`
- **Disposition:** Accept (Applied to Phases 1, 2)
- **Rationale:** Verified at `phase-01:26,93`, `phase-02:20,59,67-68,76,80,85,88`. Replaced naive binary search with Y-band obstacle-interval contact bracketing + bracket-local binary polish, added `collides_at_excluding` / `update_piece`, unified `PiecePreprocess::candidate_angles: Vec<(f64, f64)>`, moved `FnMut(SolveProgress)` emission to coordinator barriers, and made `delta_sheet` adaptive (`0.002 -> 0.0` on exact-fit sheets).

### Finding 8: Phase 6 OSS License Gate Failing on `lightningcss` (`MPL-2.0`), Compound SPDX & Null Workspace Licenses — CRITICAL
- **Reviewers:** Failure Mode Analyst, Assumption Destroyer, Security Adversary, Scope & Contract Critic
- **Location:** Phase 1, Phase 3, Phase 6
- **Disposition:** Accept (Applied to Phases 1, 3, 6)
- **Rationale:** Verified at `phase-01:62-63`, `phase-03:66-67`, `phase-06:20,60,84`. Added `[workspace.package] license = "MIT"`, excluded workspace crates from third-party checks, implemented SPDX `OR`/`AND` evaluation, separated runtime `--prod` vs build-time `devDependencies` (documenting dev-only `MPL-2.0` while hard-blocking `GPL`/`AGPL`/`SSPL`), and enabled `resolveJsonModule: true`.

### Finding 9: Localhost CSRF, Unspecified CORS & DNS Rebinding on `127.0.0.1:3001` — CRITICAL
- **Reviewers:** Security Adversary
- **Location:** Phase 3, Phase 5, Phase 6
- **Disposition:** Accept (Applied to Phases 3, 6)
- **Rationale:** Verified at `phase-03:20,26,62,67`, `phase-05:28`. Locked CORS to exact loopback origins, added loopback `Host` allowlist middleware, and required custom `X-Nesting-Studio: 1` header on all `POST` endpoints.

### Finding 10: Axum 0.7 Route Syntax (`{name}` vs `:name`), 2 MiB `DefaultBodyLimit`, Missing Dev-Deps & Witness/`n_max`/SSE Drift — HIGH
- **Reviewers:** Security Adversary, Scope & Contract Critic, Failure Mode Analyst, Assumption Destroyer
- **Location:** Phase 1, Phase 2, Phase 3
- **Disposition:** Accept (Applied to Phases 1, 2, 3)
- **Rationale:** Verified at `phase-01:25,83`, `phase-02:66`, `phase-03:20,25,27,36,62,64,111`. Standardized `/api/dataset/:name`, added `DefaultBodyLimit::max(10 MB)`, `/api/*` JSON `404`, `[dev-dependencies]` `tower`/`http-body-util`, unified `witness_a`/`witness_b`/`distance_mm`, added `n_max` & `validation_report`, and split `event: heartbeat`.

### Finding 11: Centroid vs Origin Rotation Jump, Missing `Circle` Branch, Handle Snap & Frontend State/Hotkey Leaks — HIGH
- **Reviewers:** Scope & Contract Critic, Failure Mode Analyst, Assumption Destroyer
- **Location:** `plan.md`, Phase 4, Phase 6
- **Disposition:** Accept (Applied to `plan.md`, Phase 4, Phase 6)
- **Rationale:** Verified at `plan.md:30`, `phase-04:20-21,24,29,43,58`, `phase-06:22-25`. Anchored pose to centroid `(cx, cy, thetaRad)`, added explicit `Circle` branch, delta handle rotation, `pose: null` malformed import guard, `solveSessionId + inputDocId` & `layoutRevision` barriers, compact pose Undo stack, and editable-element hotkey guards.

### Finding 12: Benchmark-to-CAD Payload Dilemma, Undefined `BenchFileRecord`, Unguarded `POST /api/bench` & Phantom `docs/bench-1000.json` — HIGH
- **Reviewers:** Scope & Contract Critic, Assumption Destroyer, Failure Mode Analyst, Security Adversary
- **Location:** Phase 5, Phase 6
- **Disposition:** Accept (Applied to Phases 5, 6)
- **Rationale:** Verified at `phase-05:25,28-29,50,61,89`, `phase-06:50-56`. Specified lightweight scalar `BenchFileRecord` + `total_sets`, added `GET /api/bench/result/:name` server cache + `GET /api/bench/preset`, guarded `stride >= 1` & server-owned `AppState.dataset_dir`, and emitted compact `docs/bench-1000.json` in Phase 6.

### Finding 13: `nesting-cli bench` Flag Contradictions, Soft-Timeout Exit-2 Trap, Seed Determinism Scope & Phase 6 Live Smoke Block — HIGH
- **Reviewers:** Failure Mode Analyst, Assumption Destroyer, Scope & Contract Critic
- **Location:** Phase 2, Phase 5, Phase 6
- **Disposition:** Accept (Applied to Phases 2, 5, 6)
- **Rationale:** Verified at `phase-02:32,66,79`, `phase-05:22-24,28,41,51`, `phase-06:27,63`. Dropped unrequested `--file-jobs`, added `--seed`, set `--timeout-ms` > `--preset`, aligned Phase 6 to `Fast5s` (`50 files @ 5000 ms`), restricted exit `2` to `invalid_count > 0 || max_ms > 120_000`, clarified deterministic vs anytime modes, and added owned-PID `Start-Process / finally { Stop-Process }` live verification.

### Finding 14: Omitted Điều 15 & Phase 4->6 `ProvenanceStats` Schema Mismatch — HIGH
- **Reviewers:** Scope & Contract Critic
- **Location:** `plan.md`, Phase 4, Phase 6
- **Disposition:** Accept (Applied to `plan.md`, Phase 4, Phase 6)
- **Rationale:** Verified at `plan.md:23,50`, `phase-04:31,59`, `phase-06:14,22-25,50-56`. Added explicit Điều 15 section in `ComplianceDrawer.tsx`, `README.md`, and `plan.md`, and unified `ProvenanceStats` (`mode`, `manualEdits`, `events[]`) from Phase 4.

### Finding 15: 12-Decimal JSON Missing `serde_json` `raw_value` Feature & JS `2^53` `round12` Trap — MEDIUM
- **Reviewers:** Security Adversary, Assumption Destroyer
- **Location:** Phase 1, Phase 4
- **Disposition:** Accept (Applied to Phases 1, 4)
- **Rationale:** Verified at `phase-01:20,63,65,76`, `phase-04:21,29,56`. Pinned `serde_json = { version = "1", features = ["raw_value"] }` (no `arbitrary_precision`) with finite & `-0.0` guards, and replaced `Math.round(v * 1e12) / 1e12` with `Number(v.toFixed(12))` + fixed-12 export serializer.
