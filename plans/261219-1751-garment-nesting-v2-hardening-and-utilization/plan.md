---
title: "Garment Nesting Studio v2 — Zero-Starvation Utilization Boost, Checker Soundness & Full-Stack Hardening"
description: "Eliminate all 44/1,000 zero-set solver starvations and timeout overruns, close 21 verified --ultra review defects across Rust/Server/React/Scripts, and boost 1,000-file fabric utilization via Y-band contact slicing, L-shaped top-band super-block completion, and stateful SA/LNS."
status: completed
priority: P1
effort: 14h
branch: main
tags: [bugfix, feature, backend, frontend, api, critical]
blockedBy: [261219-1412-garment-nesting-studio]
blocks: []
created: 2026-12-20
---

# Garment Nesting Studio v2 — Hardening & Utilization Upgrade Plan

## Overview

Remediate all 21 confirmed codebase defects and implement all 9 high-leverage algorithmic, Final Round (Điều 9), and CAD HITL UX upgrades validated by the `--ultra` best-of-5 audit ([code-review-261220-codebase-ultra.md](../reports/code-review-261220-codebase-ultra.md), `ultra: union=30/85 single_candidate_only=6`). All accepted v1 architectural decisions remain intact: pure-Rust `nesting-core::checker` as the single mathematical authority via `POST /api/validate`, zero-network root Cargo workspace (`exclude = ["crates/nesting-server"]`), and localhost-only React 19 + TypeScript + Tailwind CSS v4 Studio.

> **Implementation Artifact Rule**: When implementing these phases, NEVER embed plan IDs, phase numbers, or audit labels (`U-A*` / `U-B*`) in code comments, test names, or commit messages — describe geometric invariants and behaviors directly.

## Scope Challenge

- **Existing code**: Completed v1 workspace (`crates/nesting-core`, `crates/nesting-cli`, `crates/nesting-server`, `web/`, `scripts/`, `docs/bench-1000.json` at `64.27%` mean / `67.15%` median utilization, `1000/1000` valid, `44` zero-set timeout starvations).
- **Requested scope**: Resolve all 21 verified defects (`U-A1..U-A21`) and deliver all 9 high-ROI algorithmic, Final Round Điều 9, and CAD HITL UX improvements (`U-B1..U-B9`) surfaced by `/ak-code-review codebase --ultra`.
- **Complexity**: 5 vertical phases across existing crates, SPA, and PowerShell scripts (`1` new focused UI component `web/src/components/ErrorBoundary.tsx`; zero new Cargo crates, external services, or database/auth layers).
- **Selected mode**: `HOLD SCOPE` (`hard` planning mode with Red-Team & Validation gates; user pre-authorized all recommended decisions).

## Extension Trace (Vòng Chung kết — Điều 9)

- **Credible Final Round Variant**: Official evaluation `input.json` files adding fabric defect/forbidden zones (`forbidden_zones`) and per-piece warp grainline angular windows (`allowed_angles_deg`, including `0° ± δ` straddling `0 / 2π`).
- **Stable Contracts**: Preliminary Round `InputSpec` & `OutputSpec` JSON schemas (when optional fields omitted), `procrustes_rigid_fit_so2` 4-tuple return signature, zero-network root `Cargo.lock`, `12`-decimal `RawValue` serialization, and single-authority Rust `POST /api/validate`.
- **Pieces That Change**: Backward-compatible `#[serde(default, skip_serializing_if = ...)]` fields on `InputSpec` and `PieceDef` only (`model.rs`, keeping `InputSpec` as the sole validated constraint carrier — no duplicate `SolverConfig` overrides), defect-clearance & modular grainline checks (`checker.rs`), automatic constraint wiring & $S^1$ modular clamping (`solver.rs`), and read-only hatched defect overlays + Điều 9 violation highlights (`web/`). <!-- Updated: Red Team Review - Findings #1, #14 -->

## Phases

| Phase | Name | Effort | Status |
|-------|------|--------|--------|
| 1 | [Checker, Geometry Soundness & Điều 9 Schema](./phase-01-checker-geometry-and-dieu9-schema.md) | 2.5h | Completed |
| 2 | [Zero-Starvation Solver, Y-Band Contact & L-Shaped Tiling](./phase-02-solver-zero-starvation-yband-and-tiling.md) | 4.5h | Completed |
| 3 | [CLI Wall-Clock Budget & Loopback SSE Server Resilience](./phase-03-cli-budget-and-server-sse-resilience.md) | 2.5h | Completed |
| 4 | [CAD Studio State Integrity, Precision HITL & WCAG A11y](./phase-04-cad-studio-hitl-precision-and-a11y.md) | 3h | Completed |
| 5 | [SPDX/Cargo Scope Audit & 1,000-File Benchmark Gate](./phase-05-spdx-audit-and-1000-file-benchmark-gate.md) | 1.5h | Completed |

## Acceptance Criteria

- **Zero Panics & Airtight `SO(2)` Exactness**: Oversized circles (`2*r > L` or `W`) report clean `OutOfBounds` with zero `f64::clamp` panic; mirror-reflected CW sliver polygons (`signed_area(Q) <= 0.0`, without cancellation-prone `det(H) > 0.0`) fail rigid-fit; `8e-7 mm` crossing micro-segments fail simplicity; `RigidFitError` witnesses point to `worst_idx`; `min_clearance_mm` reports exact `Some(d)` via seeded 2D-pruned fallback even when `d >= 1.05 mm`; and Điều 9 `forbidden_zones` / `allowed_angles_deg` are validated exclusively via `InputSpec` with zero split-brain across CLI, `/api/solve`, and `/api/validate`.
- **Zero-Starvation Utilization & Hard Wall-Clock Discipline**: `0` feasible official files collapse to `0` sets on the 1,000-file `250 ms` sweep (lifting 1,000-file mean utilization from `64.27%` to `>= 68.5%` and `Fast5s` 50-file mean utilization from `68.90%` to `>= 72.0%`), `0%` invalid rate (`1000/1000` valid), `250 ms` batch `max_ms <= 400 ms` (down from `1,740 ms`), CLI wall-clock `<= 115s` including compact streaming JSON I/O, and converged `Fast5s` `p50 <= 2,500 ms` to win `< 0.01 mm²` execution-time tie-breakers.
- **Server Security & Non-Blocking SSE**: Fail-closed `Host` allowlist (reject missing/duplicate `Host`, `@` userinfo, and mismatched ports), `NESTING_PORT`-aware CORS with `:5173` restricted strictly to dev mode (`NESTING_DEV_CORS=1 || !web_dist_dir.exists()`), permit-owning `spawn_blocking` + cancelable `validate_internal` for `/api/validate` & `/api/solve` lock checks, non-deadlocking SSE teardown (`finish_job` guaranteed on stalled TCP clients with `15s` terminal flush), typed `Option<u64>` `?job_id=` + `256 MB` atomic bench cache, and accurate `valid: false` / finite-area accounting in `api_bench`.
- **Crash-Proof Precision CAD Studio & WCAG A11y**: `10 MB`-capped deep upload schema checks (input, layout, benchmark JSON) + `ErrorBoundary`, RFC 4180 CSV formula neutralization, dirty-tracked `.toFixed(4)` `PieceInspector` with synchronous ref flush before canvas `pointerdown`, race-free `cancelPendingValidation()`, uniform `getScreenCTM()` pan + safe `Space`/pointer-cancel/wheel listeners, tab/modal-gated `Arrow` micro-nudging + NaN-safe 1-click witness snap (`>= 1.005 mm`) with valid sibling `<button>`s, pre-validated contiguous `1..=n` export option, read-only hatched Điều 9 defect overlays, persistent paginated `<BenchmarkView />`, and WCAG dialog/tab/sort/reduced-motion compliance.
- **Accurate SPDX/Cargo Audit & Anti-Cheat Proof**: Unfiltered `cargo metadata` audit with recursive-descent SPDX `OR/AND/()/WITH` + legacy Cargo `/` parser, normal+build (`runtime`) vs dev-only (`cargo_dev`) dependency scoping (`0` violations) mirrored in `OssManifest.summary`, zero network crates in root `Cargo.lock` & `cargo tree -p nesting-cli`, and refreshed `docs/bench-1000.json`, `docs/benchmark-report.md`, and `README.md`. <!-- Updated: Red Team Review - Findings #1-#15 -->

## Dependencies

- Completed baseline workspace [`261219-1412-garment-nesting-studio`](../261219-1412-garment-nesting-studio/plan.md) (`rustc 1.91+`, `node 20+`, `pnpm 10+`, `pwsh`).
- Official 1,000-file training corpus present in gitignored `data/ITHackathon/train` (`set_000000.json`..`set_000999.json`).

## Red Team Review

### Session — 2026-12-20
- **Reviewers spawned**: 3 parallel hostile lenses — Security Adversary (`Fact Checker`), Failure Mode Analyst (`Flow Tracer`), Assumption Destroyer (`Scope Auditor` + `Contract Verifier`)
- **Full adjudication report**: [red-team-review.md](./reports/red-team-review.md)
- **Findings**: 15 deduplicated (`9` Critical, `5` High, `1` Medium) from 30 raw findings — **15 accepted, 0 rejected** (all accepted autonomously per user pre-authorization `"cứ theo mọi khuyến nghị của bạn, tôi đi ngủ đây"`).

| # | Severity | Lens | Summary | Target Phases | Status |
|---|----------|------|---------|---------------|--------|
| 1 | Critical | Security, Failure, Assumption | Remove duplicate unvalidated `SolverConfig` Điều 9 overrides (`extra_obstacles`, `angle_windows_deg`); keep `InputSpec` as sole validated carrier | 1, 2, 3, `plan.md` | Accepted & Applied |
| 2 | Critical | Security, Failure, Assumption | Move `validate_semaphore` `_permit` inside `spawn_blocking` + `AtomicBool` cancel flag; seed exact adjacent neighbor into `min_clearance_mm` + 2D pruning | 1, 3 | Accepted & Applied |
| 3 | Critical | Security, Failure, Assumption | Drop cancellation-prone `det(H) > 0.0` (enforce `signed_area(q) > 0.0` only); wrap-around `[lo, hi]` normalization; circle bounds; dynamic `PieceDef::serialize` map len | 1, 2 | Accepted & Applied |
| 4 | Critical | Failure, Assumption | Smooth `reserve_ms = (budget_ms / 12).clamp(15, 1_500)`, lazy Phase-0 promotion, `sb_ms = rem_ms * 3/5` (`35 ms` / `55 ms` seq gates), adaptive Stage 2 `strip_cap` | 2, 3 | Accepted & Applied |
| 5 | Critical | Failure, Assumption | Rayon `map_init` thread-local `SpatialIndex` with frozen sets as static obstacles, `max_frozen_set_id + 1`, merged `PackingState`, post-`dtheta` BVH rebuild | 2 | Accepted & Applied |
| 6 | Critical | Failure, Assumption | Add `BenchSummary.job_id: Option<u64>` in `model.rs`, emit `job_id` in bench `progress`, finite `safe_sheet_area` + error event, `15s` post-`finish_job` terminal flush | 1, 3, 4 | Accepted & Applied |
| 7 | Critical | Security | Gate `:5173` CORS to dev mode only (`NESTING_DEV_CORS=1 \|\| !web_dist_dir.exists()`); reject `@` userinfo and mismatched ports on `Host`/authority | 3 | Accepted & Applied |
| 8 | Critical | Security, Failure, Assumption | Unfiltered `cargo metadata`, `normal+build -> runtime` vs dev-only (`tower@0.4.13`, `pin-project*`), legacy Cargo `/` SPDX `OR`, add `cargo_dev` to `OssManifest.summary` | 5 | Accepted & Applied |
| 9 | Critical | Security, Failure, Assumption | Refactor `ViolationList` row to sibling Focus/Snap `<button>`s, disable during solve/validate, guard zero-vector `NaN` overlap snap, safe exact-fit `OutOfBounds` clamp | 4 | Accepted & Applied |
| 10 | High | Security, Assumption | Repair stale Rust line numbers (`checker.rs:672-769`, `solver.rs:769,781,927,938,1104`), update all `44` struct literals explicitly (no `..Default::default()` on `PieceDef`) | 1, 2 | Accepted & Applied |
| 11 | High | Failure, Assumption | Gate Phase-0 replication on `obstacles.is_empty()` + `n_cap` + `pose_limit = 4`, store `opposite_pose_idx`, compact inside `eval_block` bounded by `h_sub`, seal full cols only, gate right tail on `required_min_w` | 2 | Accepted & Applied |
| 12 | High | Security | Typed `Option<u64>` `?job_id=` + `canonicalize`, route `api_bench` through `resolve_dataset_file`, `256 MB` cache quota (`CARGO_TARGET_DIR`-aware), compact streaming JSON in `Commands::Solve` | 3 | Accepted & Applied |
| 13 | High | Security | Add `10 MB` file size caps before `.text()`, deep `forbidden_zones`/`allowed_angles_deg` & `BenchmarkView` JSON validators, RFC 4180 CSV formula neutralization | 4 | Accepted & Applied |
| 14 | High | Failure, Assumption | Synchronous `flushPendingInspectorEditRef` before `pointerdown`, tab/modal shortcut gating + `Escape` priority, symmetric solve->bench abort, pre-validation `renumberSetIdsContiguous`, read-only Điều 9 overlays + violation strokes | 4, `plan.md` | Accepted & Applied |
| 15 | Medium | Assumption | Add v2 benchmark acceptance assertions (`0` zero-set files, `max_ms <= 400`) and refresh B3 template prose in `export-b3-b5-report.ps1` | 5 | Accepted & Applied |

### Whole-Plan Consistency Sweep (Post-Red-Team)
- **Files audited**: `plan.md` + `phase-01`..`phase-05`
- **Terminology & contracts unified**: Removed all `SolverConfig` Điều 9 overrides (`extra_obstacles`, `angle_windows_deg`), removed `det(H) > 0.0` enforcement, removed `..Default::default()` on `PieceDef`, corrected runtime-vs-dev Cargo classification (`http-body-util` & `tower@0.5.3` are runtime; `tower@0.4.13` & `pin-project*` are dev), and aligned `plan.md` Extension Trace & Acceptance Criteria with `phase-01`..`phase-05`.
- **Unresolved contradictions**: `0`.

## Validation Log

### Session 1 — 2026-12-20
- **Authorization Mode**: Autonomous confirmation under explicit user pre-authorization (`"cứ theo mọi khuyến nghị của bạn, tôi đi ngủ đây"` — apply all recommended choices without blocking).
- **Verification Tier**: Full (3 parallel hostile Red-Team reviewers + codebase fact-checking across all 5 phases).
- **Verification Results**:
  - `Passed`: `15/15` Red-Team findings resolved inline across `plan.md` and `phase-01`..`phase-05`
  - `Failed`: `0`
  - `Unverified`: `0`
- **Key Decisions Confirmed (Recommended)**:
  1. **Single Validated Điều 9 Constraint Carrier**: Keep `InputSpec::forbidden_zones` and `PieceDef::allowed_angles_deg` as the sole constraint carrier (eliminating duplicate `SolverConfig` overrides) and render read-only hatched defect overlays + violation highlights in `CadCanvas.tsx`, preserving single-authority parity between CLI, `POST /api/solve`, and `POST /api/validate`.
  2. **Numerically Stable `SO(2)` Orientation Guard**: Use `signed_area(q) > 0.0` alone (with `EPS_AREA = 1e-12` rejection of degenerate/CW slivers) instead of `det(H) > 0.0`, avoiding IEEE-754 catastrophic cancellation on valid high-aspect rotated polygons.
  3. **Cross-OS Unfiltered SPDX & Cargo Scope Audit**: Run unfiltered `cargo metadata` (no `--filter-platform`), classify `normal + build` edges as `"runtime"` and dev-only (`tower@0.4.13`, `pin-project`, `pin-project-internal`) as `"dev"` with an explicit `cargo_dev` field in `OssManifest.summary`, and support legacy Cargo `/` as SPDX `OR` so `serde_urlencoded@0.7.1` (`MIT/Apache-2.0`) evaluates cleanly.
- **Whole-Plan Consistency Sweep**:
  - Verified zero stale references across `plan.md` and `phase-01`..`phase-05` to removed `SolverConfig` overrides, `det(H) > 0.0` enforcement, `..Default::default()` on `PieceDef`, `optional constraint toggles`, or misclassified runtime crates.
  - **Unresolved contradictions**: `0`.

<!-- slug: garment-nesting-v2-hardening-and-utilization -->
