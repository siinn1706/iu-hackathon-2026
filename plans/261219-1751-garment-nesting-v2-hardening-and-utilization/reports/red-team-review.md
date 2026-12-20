# Red Team Review — Garment Nesting Studio v2 Plan

- **Date**: 2026-12-20
- **Target Plan**: `plans/261219-1751-garment-nesting-v2-hardening-and-utilization/` (`plan.md` + `phase-01`..`phase-05`)
- **Reviewers Spawned (3 parallel hostile lenses — Full Verification Tier)**:
  1. **Security Adversary** (`Fact Checker`)
  2. **Failure Mode Analyst** (`Flow Tracer`)
  3. **Assumption Destroyer** (`Scope Auditor` + `Contract Verifier`)
- **Total Raw Findings**: `30` (`10 + 10 + 10`) -> **Deduplicated & Capped**: `15` (`9` Critical, `5` High, `1` Medium)
- **Disposition**: **15 Accepted, 0 Rejected** (every finding carries verified `file:line` codebase evidence; autonomously applied per user pre-authorization `"cứ theo mọi khuyến nghị của bạn, tôi đi ngủ đây"`).

---

## Red Team Findings

### Finding 1: Unvalidated `SolverConfig` Điều 9 Overrides Enable Split-Brain & OOM/Panic DoS — CRITICAL
**Reviewers:** Security Adversary, Failure Mode Analyst, Assumption Destroyer  
**Location:** Phases 1, 2, 3 (`model.rs`, `checker.rs`, `solver.rs`, `routes.rs`)  
**Flaw:** Duplicating `extra_obstacles` and `angle_windows_deg` onto `SolverConfig` bypassed `validate_input_spec`, `validate_locked_placements`, `verify_candidate_roundtrip`, and `POST /api/validate` (which inspect `&InputSpec` only), risking empty-polygon panics, `50,000`-window BVH OOM DoS, and false-valid locked pieces.  
**Failure scenario:** `POST /api/solve` accepts unvalidated `config.extra_obstacles` (`vertices: []` or `50,000` items) or emits a layout violating `config.extra_obstacles` while `POST /api/validate` returns `valid: true`.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-core/src/model.rs:301-312`, `crates/nesting-core/src/solver.rs:1419-1491`, and `crates/nesting-server/src/routes.rs:62-72,216-237`. Removing duplicate constraint fields from `SolverConfig` and keeping `InputSpec` (`forbidden_zones`, `PieceDef::allowed_angles_deg`) as the sole validated carrier preserves single mathematical authority across CLI, `/api/solve`, and `/api/validate`.

### Finding 2: `validate_semaphore` Permit Leak on Timeout + $O(N^2)$ / Inverted AABB Bound in `min_clearance_mm` Fallback — CRITICAL
**Reviewers:** Security Adversary, Failure Mode Analyst, Assumption Destroyer  
**Location:** Phases 1, 3 (`checker.rs`, `routes.rs`)  
**Flaw:** Holding `_permit` outside `spawn_blocking` drops the permit on 5s timeout while the blocking OS thread keeps burning CPU; seeding `best_d` from AABB lower bound (instead of exact distance + initializing `min_clearance = Some(seed_d)`) breaks strict `<` `distance_below`, and 1D X-sweep degrades to $O(N^2)$ on stacked columns.  
**Failure scenario:** Vertically stacked `5,000`-piece layouts spaced `2.0 mm` apart bypass the `1.05 mm` grid pass, trigger $12.5\text{M}$ pairs, time out at `5s`, release `_permit`, and exhaust Tokio's blocking pool.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-server/src/routes.rs:194-213`, `crates/nesting-core/src/checker.rs:168-219,672-769`. Move `_permit` inside `spawn_blocking`, pass an `AtomicBool` cancel flag into `validate_internal`, seed `best_d` & `min_clearance = Some(seed_d)` from exact adjacent X/Y neighbors, and prune along both X and Y (or expanding-ring grid).

### Finding 3: `det(H) > 0.0` Catastrophic Cancellation & Undefined `[lo_deg, hi_deg]` Wrap-Around / `PieceDef::serialize` Length — CRITICAL
**Reviewers:** Security Adversary, Failure Mode Analyst, Assumption Destroyer  
**Location:** Phases 1, 2 (`model.rs`, `checker.rs`, `solver.rs`)  
**Flaw:** `det(H) = hxx * hyy - hxy * hyx` cancels to `0.0` on valid rotated `10,000 × 2e-5` CCW polygons (`signed_area = 0.1 >> 1e-6`); `[357, 3]` wrap-around collapses to `0°` in `solver.rs:251`; `PieceDef::serialize` hardcodes `serialize_map(Some(3))`; `ObstacleZone::Circle` lacks center/radius bounds.  
**Failure scenario:** Valid diagonal high-aspect panels fail rigid-fit; `0° ± 3°` encoded as `[357, 3]` disables rotation compaction; `PieceDef` serialization panics/corrupts length when `allowed_angles_deg` is `Some`.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-core/src/model.rs:79`, `checker.rs:89-145`, `solver.rs:248-268`. Enforce `signed_area(q) > 0.0` (dropping `det(H) > 0.0`), normalize `[lo_deg, hi_deg]` (`[-360, 720]`, `hi < lo` -> `hi + 360`) into `(start_rad, arc_len_rad)` with `ANGLE_EPS_RAD = 1e-5`, bound `ObstacleZone::Circle` center/radius, and compute dynamic map length in `PieceDef::serialize`.

### Finding 4: `250 ms` Budget Arithmetic Self-Starvation & Stage 2 `1.25 * L` `strip_cap` Low-`n` Deadlock — CRITICAL
**Reviewers:** Failure Mode Analyst, Assumption Destroyer  
**Location:** Phases 2, 3 (`solver.rs`, `nesting-cli/src/main.rs`)  
**Flaw:** Chaining `-15 ms` CLI slack + `-35 ms` solver reserve + eager Phase-0 `try_promote` + `sb_ms = 2/5` shrinks super-block below `80 ms` and Stage 1 below `110 ms` (disabling parallelism on 250 ms sweeps); capping Stage 2 `strip_cap` at `1.25 * L` makes `n_best <= 3` return `None` for 2 epochs and abort SA immediately.  
**Failure scenario:** 250 ms benchmark loses Rayon parallelism across all 1,000 files; low-`n` (`1..4`) sheets exit Stage 2 with zero SA iterations.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-core/src/solver.rs:998-1011,1560-1676,1765-1884`. Use smooth `reserve_ms = (budget_ms / 12).clamp(15, 1_500)`, lazy Phase-0 fallback promotion, `sb_ms = (rem_ms * 3 / 5)` on short budgets with sequential threshold `35 ms` (`1–2` strategies when `sb_ms < 120 ms`), Stage 1 sequential gate `rem_ms <= 55 ms`, and initial `strip_cap = (1.0 + 1.5 / n_best.max(1) as f64).clamp(1.25, 2.25) * L + max_piece_w` (never early-exiting while `best_strip_for_target` is infinite).

### Finding 5: Prefix-Frozen Suffix LNS Rayon `&mut SpatialIndex`, `set_id` Collision, Unreverted Mutation & Stale Post-`dtheta` `EdgeBvh` — CRITICAL
**Reviewers:** Assumption Destroyer, Failure Mode Analyst  
**Location:** Phase 2 (`solver.rs`, `geom.rs`)  
**Flaw:** Sharing one `&mut SpatialIndex` across Rayon `into_par_iter()` does not compile; freezing top-band high-`set_id` sets collides with `locked.next_set_id + s_off`; `rollback_to` does not revert `update_piece` on frozen entries; and reusing `poses[pose_idx]` BVH after continuous `dtheta` checks the wrong angle.  
**Failure scenario:** Compile failure, `IncompleteSet` rejections (`actual == 2 * quantity`), or corrupted collision checks after continuous compaction.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-core/src/geom.rs:1109-1124` and `crates/nesting-core/src/solver.rs:1068,1254-1413,1750-1806`. Use Rayon `map_init` thread-local `SpatialIndex` with frozen sets inserted via `insert_static_obstacle` (disabled when `!locked.missing_items.is_empty()`), allocate suffix `set_id`s from `max(max_frozen_set_id, max_locked_set_id) + 1`, merge frozen `PlacedInstance`s into `PackingState`, and rebuild cached `(local_v, local_bvh)` whenever `best_theta != poses[pose_idx].theta`.

### Finding 6: `BenchSummary.job_id` Missing in `model.rs`, Mid-Sweep `"Open in CAD"` Missing `job_id`, `api_bench` `+Infinity` Drop & `2s` Terminal SSE Drop — CRITICAL
**Reviewers:** Assumption Destroyer, Failure Mode Analyst  
**Location:** Phases 1, 3, 4 (`model.rs`, `routes.rs`, `BenchmarkView.tsx`, `api.ts`)  
**Flaw:** `BenchSummary` in `model.rs:369-384` lacked `job_id: Option<u64>`, `progress` events omitted `job_id` (breaking mid-sweep "Open in CAD"), `api_bench` still had unguarded `spec.l * spec.w` (`+Infinity` JSON crash), and a `2s` terminal flush timeout drops completed results on throttled browser tabs.  
**Failure scenario:** Mid-sweep "Open in CAD" loads a stale sweep's layout; extreme invalid dataset files abort `api_bench` without `complete`/`error`; backgrounded tabs lose completed solves silently.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-core/src/model.rs:369-384`, `crates/nesting-server/src/routes.rs:498-540`, `web/src/components/BenchmarkView.tsx:100-112,645-647`. Add `#[serde(default, skip_serializing_if = "Option::is_none")] pub job_id: Option<u64>` in `model.rs`, emit `job_id` on every `api_bench` `progress` frame, share `safe_sheet_area(l, w)` + SSE `error` on serialization failure in `api_bench`, extend post-`finish_job` terminal flush to `15s` (or uncontested terminal slot), and warn on truncated SSE streams in `api.ts`.

### Finding 7: Production CORS Unconditionally Whitelists `:5173` (CSRF Bypass) & `Host` Authority Userinfo `@` / Port Bypass — CRITICAL
**Reviewers:** Security Adversary  
**Location:** Phase 3 (`routes.rs`, `main.rs`)  
**Flaw:** Unconditionally permitting `:5173` CORS origins in production single-binary mode lets any unrelated local process on port `5173` send cross-origin `X-Nesting-Studio: 1` POSTs; `req.uri().authority()` parsing without `@`/port checks allows `http://127.0.0.1@evil.com`.  
**Failure scenario:** Compromised local tool on `:5173` cancels solves or launches 1,000-file sweeps on production `:3001`.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-server/src/routes.rs:129-167,617-659`. Gate `:5173` CORS behind dev mode (`NESTING_DEV_CORS=1` or `!state.web_dist_dir.exists()`), reject `@`/whitespace/conflicting `Host` vs `Authority`, and restrict allowed ports to the bound `port` (plus `5173` in dev mode).

### Finding 8: SPDX Cross-OS `--filter-platform` Blindspot, `[build-dependencies]` & `serde_urlencoded` (`MIT/Apache-2.0`) Rejection, Wrong `http-body-util`/`tower` Dev Claim & `OssManifest.summary` Schema — CRITICAL
**Reviewers:** Security Adversary, Assumption Destroyer, Failure Mode Analyst  
**Location:** Phase 5 (`generate-oss-notices.ps1`, `ComplianceDrawer.tsx`, `ComplianceDrawer.test.ts`)  
**Flaw:** `--filter-platform` on Windows skips Unix-only crates; walking only `kind == $null` drops/misclassifies `[build-dependencies]`; `http-body-util@0.1.5` and `tower@0.5.3` are actually runtime deps of `axum` (only `tower@0.4.13`, `pin-project`, `pin-project-internal` are dev-only); strict SPDX 2.3 tokenizer breaks `serde_urlencoded@0.7.1`'s `MIT/Apache-2.0`; and `OssManifest.summary` lacks `cargo_dev`.  
**Failure scenario:** Linux copyleft deps hide on Windows audits, Phase 5 script exits `1` on `serde_urlencoded`, and manifest counters fail to sum to `total_packages`.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-server/Cargo.lock:22-71,324-340,613-660`, `scripts/generate-oss-notices.ps1:44,199-224`, `web/src/components/ComplianceDrawer.tsx:16-27`. Audit unfiltered `cargo metadata`, treat both `normal` and `build` edges as `"runtime"`, support legacy Cargo `/` as `OR` and exact whole-string `"<id> WITH <exception>"` allowlist matching, and add `cargo_dev` to `OssManifest.summary` in script + `ComplianceDrawer.tsx` + tests.

### Finding 9: 1-Click `"Snap ≥ 1.005 mm"` Zero-Vector `NaN` Crash on Overlaps (`witness_a == witness_b`) & Invalid Nested `<button>` in `ViolationList` — CRITICAL
**Reviewers:** Security Adversary, Assumption Destroyer, Failure Mode Analyst  
**Location:** Phase 4 (`ViolationList.tsx`, `App.tsx`)  
**Flaw:** All overlapping/touching pairs return `distance_mm == 0.0, witness_a == witness_b`, causing `(wa - wb) / 0 = NaN` to crash `round12()`; nesting a Snap `<button>` inside the existing `<button>` row violates HTML/WCAG; `OutOfBounds` `+1.005 mm` breaks exact-fit pieces; stale `placement_index_a` during `isValidating` mutates the wrong piece.  
**Failure scenario:** Clicking Snap on an overlapping piece crashes Studio into `ErrorBoundary`.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-core/src/geom.rs:254,416,441,479,759,878`, `web/src/lib/rigid.ts:40-46`, `web/src/components/ViolationList.tsx:66-76`. Refactor violation row to `<div>` with sibling Focus & Snap `<button>`s, disable while `isValidating || isSolving`, select whichever of `(placement_index_a, placement_index_b)` is unlocked, fall back on zero-distance overlap to guarded centroid separation (or disable with `"Overlapping — drag apart first"` tooltip), and clamp `OutOfBounds` to `[0.002, dim - 0.002]` (or `0.0` for exact-fit).

### Finding 10: Fact-Check Repair — Exact Rust Line Map, `44` Struct Literals & No `..Default::default()` on `PieceDef` — HIGH
**Reviewers:** Security Adversary, Assumption Destroyer  
**Location:** Phases 1, 2 (`phase-01`, `phase-02`)  
**Flaw:** Cited line numbers for `checker.rs` clearance loop (`584-656` -> actual `672-769`), `solver.rs` `.min(4)` clamps (`782..1066` -> actual `769,781,927,938,1104`), and struct-literal sites (`19` -> actual `44` + `2` in `model.rs`) were stale, and `PieceDef` cannot use `..Default::default()` because `PieceShape` has no valid `Default`.  
**Failure scenario:** Misdirected edits and 20+ compile errors in Phase 1.  
**Disposition:** Accept  
**Rationale:** Verified directly via `Security Adversary` Fact-Check Ledger. Replace stale line numbers with verified lines + symbol names and explicitly set `allowed_angles_deg: None` on all `PieceDef` literals without implementing `Default` on `PieceShape`.

### Finding 11: Phase-0 Seed `obstacles`/`pose_limit=4`/`n_cap` Guards, Paired `(θ, θ + π)` Orientation Ordering & Super-Block `h_sub`-Bounded Compaction / Partial-Column Seal / `required_min_w` Tail Gate — HIGH
**Reviewers:** Assumption Destroyer, Failure Mode Analyst  
**Location:** Phase 2 (`solver.rs`)  
**Flaw:** Phase-0 replication omitted `locked.obstacles.is_empty()` and `n_cap` cap and failed narrow sheets (`L < W`) with `pose_limit = 2`; sorting poses individually broke `ComplementaryPairs` `copy % 2` (`0°/180°`) assumption; super-block 2D compaction after winner selection was circular and used `input.w` instead of `h_sub`; partial last columns broke rectangular interior seals; and right-tail gate compared `L` width against vertical `required_min_h`.  
**Failure scenario:** Defect-zone replication discards valid 1-set seed, narrow sheets return `0` sets, paired panels mis-align, and vertical-grainline panels skip right tail strips.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-core/src/solver.rs:191-217,582-649,948-1080,1289,1560`. Gate Phase-0 replication on `locked.placements.is_empty() && locked.obstacles.is_empty()` clamped to `n_cap` with `pose_limit = 4` fallback; store explicit `opposite_pose_idx: Option<usize>` on `PoseTemplate`; compact inside `eval_block` bounded by `h_sub`; seal only full columns `0..full_cols - 1`; and gate right tail by `required_min_w`.

### Finding 12: Typed `?job_id: Option<u64>` + `canonicalize`, `api_bench` `resolve_dataset_file`, Cache Byte Quota & Compact Streaming JSON in `Commands::Solve` — HIGH
**Reviewers:** Security Adversary  
**Location:** Phase 3 (`routes.rs`, `state.rs`, `nesting-cli/src/main.rs`)  
**Flaw:** Untyped `?job_id=` could traverse paths, `api_bench` bypassed `resolve_dataset_file`, cache directories lacked a total byte cap, and `Commands::Solve` kept `to_string_pretty` (risking 250 MB / multi-second I/O breach on `20,000`-placement layouts).  
**Failure scenario:** Path traversal or disk exhaustion on bench cache; `120s` timeout breach on dense CLI pretty-print.  
**Disposition:** Accept  
**Rationale:** Verified at `crates/nesting-server/src/routes.rs:464-469,567-593` and `crates/nesting-cli/src/main.rs:172,403`. Enforce typed `Option<u64>` + canonical containment, route `api_bench` reads through `resolve_dataset_file`, enforce a `256 MB` cache quota (honoring `CARGO_TARGET_DIR`), and stream compact JSON via `serde_json::to_writer(BufWriter::new(file), &outcome.output)` in `Commands::Solve`.

### Finding 13: Frontend `10 MB` Upload Size Caps, `forbidden_zones` & `BenchmarkView` JSON Import Validation, and CSV Formula Injection Neutralization — HIGH
**Reviewers:** Security Adversary  
**Location:** Phase 4 (`App.tsx`, `rigid.ts`, `BenchmarkView.tsx`)  
**Flaw:** Missing `file.size <= 10 MB` caps before `file.text()`, omitted `BenchmarkView` `handleImportJson` validation and `forbidden_zones` deep tuple checks, and unquoted/unsanitized `file_name` in CSV export.  
**Failure scenario:** Malicious `bench.json` triggers Excel formula injection or crashes `BenchmarkView` `.toFixed(2)`; 200 MB file freezes browser tab.  
**Disposition:** Accept  
**Rationale:** Verified at `web/src/components/BenchmarkView.tsx:128-157,441,609` and `web/src/App.tsx:529-594`. Add `10 MB` upload caps, deep `forbidden_zones`/`allowed_angles_deg` & `validateUploadedBenchSummary` validators, and RFC 4180 CSV quoting with leading formula neutralization (`=`, `+`, `-`, `@`, `\t`, `\r`).

### Finding 14: Synchronous `PieceInspector` Ref Flush Before `pointerdown`, Hidden-Tab/Modal Shortcut Gating, Symmetric Solve->Bench Abort, Pre-Validation `renumberSetIdsContiguous` & Điều 9 Canvas Highlights — HIGH
**Reviewers:** Assumption Destroyer, Failure Mode Analyst  
**Location:** Phase 4 & `plan.md` (`App.tsx`, `PieceInspector.tsx`, `CadCanvas.tsx`, `BenchmarkView.tsx`)  
**Flaw:** React 19 flushes `onSelectInstance(null)` synchronously on `pointerdown` (unmounting `<input>` before `onBlur` fires) and captures `preInteractionSnapshotRef` before commit; global `Arrow`/`L`/`R` shortcuts still fire on CSS-hidden `<BenchmarkView />` and `Escape` is blocked by `isTypingTarget || isSolving`; starting CAD solve silently cancels hidden bench sweeps; export `renumberSetIdsContiguous` skipped validation; and `CadCanvas.tsx` lacked `ForbiddenZoneViolation`/`AngleConstraintViolation` red stroke highlighting.  
**Failure scenario:** Typed coordinates silently disappear on canvas click; navigating benchmark table mutates hidden CAD pieces; unvalidated renumbered JSON is exported.  
**Disposition:** Accept  
**Rationale:** Verified at `web/src/components/CadCanvas.tsx:199-219,582-591`, `PieceInspector.tsx:72-82,210-235`, `App.tsx:314-334,472-495,582-605,786-791`. Flush dirty inspector edits synchronously at the top of `handleSelectInstance`/`handleBeginInteraction`, gate `Escape` for `complianceOpen` first and suppress CAD shortcuts whenever `activeTab !== "studio" || complianceOpen`, add symmetric `onBeforeStartSolve` bench abort + defer hidden-tab chart updates, run `renumberSetIdsContiguous` (only `set_id >= 1`) BEFORE export `runValidationNow`, highlight Điều 9 violations in `CadCanvas.tsx`, and keep Điều 9 UI scoped to read-only hatched defect overlays.

### Finding 15: `export-b3-b5-report.ps1` v2 Benchmark Acceptance Assertions & Refreshed B3 Template Copy — MEDIUM
**Reviewers:** Assumption Destroyer  
**Location:** Phase 5 (`scripts/export-b3-b5-report.ps1`)  
**Flaw:** `export-b3-b5-report.ps1` checks only `files_evaluated` and `invalid_count == 0` (missing `0` zero-set and `max_ms <= 400` gates) and emits outdated v1 B3 prose (`"112s search cutoff"`, `"right tail strips"`).  
**Failure scenario:** Benchmark script exits `0` despite zero-set or latency regressions and writes stale v1 architecture claims into `docs/benchmark-report.md`.  
**Disposition:** Accept  
**Rationale:** Verified at `scripts/export-b3-b5-report.ps1:34-40,69-72`. Add explicit v2 invariant checks (`0` zero-set files, `max_ms <= 400` on 250 ms sweep) and refresh B3 template prose.
