---
title: "IT Hackathon 2026 — 2D Garment Pattern Nesting Studio & High-Performance Rust Solver"
description: "Build a vertical-slice-first Rust 2D irregular nesting engine, exact IEEE-754 checker, zero-network offline CLI, and React/TypeScript CAD Nesting Studio ahead of the 2026-12-20 23:59 GMT+7 Preliminary Round deadline."
status: completed
priority: P1
effort: 16h
branch: main
tags: [feature, backend, frontend, api, critical]
blockedBy: []
blocks: []
created: 2026-12-19
---

# IT Hackathon 2026 — 2D Garment Pattern Nesting Studio Plan

## Overview

Build a vertical-slice-first Rust 2D irregular nesting engine, exact IEEE-754 checker, zero-network offline CLI, and React/TypeScript CAD Nesting Studio ahead of the `2026-12-20 23:59 GMT+7` Preliminary Round deadline. All solver, CLI, and Web UI workflows share one pure-Rust geometry and exact-validation kernel (`nesting-core`) so invalid outputs (`< 1 mm` gap, reflection, rigid drift, incomplete sets, or `> 120s` timeout) are structurally prevented.

## Scope Challenge

- **Existing code**: Empty workspace (`F:\Nam\UIT\IU Hackathon 2026`); greenfield build on Windows 11 (`rustc 1.91.1`, `cargo 1.91.1`, `node v26.7.0`, `pnpm 10.33.2`).
- **Requested scope**: (1) Rust core solver + zero-network Offline CLI (`solve`, `check`, `bench`), (2) Local Rust HTTP/SSE server + React/TS/Vite/Tailwind Auto-Solver Studio with live progress & `placements.json` export, (3) Exact IEEE-754 Vector Checker (`ε = 1e-6 mm`) with visual SVG canvas overlays, (4) Interactive Semi-Automatic CAD Editor (`+Y`-up <-> SVG transform, zoom/pan, drag, `0°..360°` CCW rotation, piece/set lock, "Solve / Compact Remaining" HITL), (5) 1000-file `ITHackathon` Batch Benchmark & Analytics, (6) Responsible AI & Compliance Drawer (Điều 10, 11, 15, 22) + `README.md` & Section B3/B5 metrics.
- **Complexity**: 3 focused Rust crates (`nesting-core`, `nesting-cli`, `nesting-server`) + 1 Vite React SPA (`web/`) across 6 vertical-slice phases; split isolates `nesting-cli` from network crates (anti-cheat proof) while sharing 100% of `nesting-core` (DRY). Zero auth, DB, cloud, or C++ FFI bloat.
- **Selected mode**: `HOLD SCOPE` — deliver 100% of confirmed scope ordered vertical-slice-first so a shippable valid CLI solver works after Phase 1 and full streaming Web Studio works after Phase 3.

## Extension Trace (Vòng Chung kết — Điều 9)

- **Credible Final Round Variant**: Fabric defect/forbidden zones on the sheet (`defects`) + per-piece warp grainline rotation limits (`grainline`, e.g., `0°`/`180° ± Δθ`).
- **Stable Contracts**: `OutputSpec` (`placements.json`), centroid-anchored 2D `SO(2)` Procrustes rigid reconstruction `Q_i = C + Rot(θ)(P_i - P_bar)`, complete-set rule, `EdgeBVH` + analytical shape distance kernel, `/api/solve` SSE & `/api/validate` schemas, and `y_svg = W - y_math` canvas projection remain unchanged.
- **Pieces That Change**: Optional `#[serde(default)]` `defects` / `grainline` fields in `crates/nesting-core/src/model.rs`, defect-distance & angle-window checks in `checker.rs`, pre-seeding `defects` into the existing HITL `SpatialIndex::insert_static_obstacle` + filtering `PiecePreprocess::candidate_angles` in `solver.rs`, and rendering hatched defect zones in `CadCanvas.tsx`.
- **Proof Without Speculative Bloat**: Phase 2 (`crates/nesting-core/src/solver.rs`) proves this seam via unit test `test_locked_obstacle_and_restricted_angle_seam` exercising static obstacle pre-seeding and restricted per-piece angle banks with zero unused plugin traits.

## Phases

| Phase | Name | Effort | Status |
|-------|------|--------|--------|
| 1 | [Core IEEE-754 Checker & Vertical-Slice Baseline CLI](./phase-01-core-checker-and-baseline-cli.md) | 3h | Completed |
| 2 | [High-Performance Anytime Multi-Set Solver & HITL Compaction](./phase-02-high-performance-anytime-solver.md) | 3.5h | Completed |
| 3 | [Local Streaming HTTP/SSE Server & Web Auto-Solver Canvas](./phase-03-local-streaming-api-and-studio-shell.md) | 3h | Completed |
| 4 | [Interactive Semi-Automatic CAD Editor & HITL Override](./phase-04-interactive-cad-editor-and-hitl.md) | 2.5h | Completed |
| 5 | [1000-File Batch Benchmark Runner & Dataset Analytics](./phase-05-batch-benchmark-and-dataset-analytics.md) | 2h | Completed |
| 6 | [Responsible AI Compliance Drawer, OSS Inventory & Submission Gate](./phase-06-compliance-drawer-docs-and-submission-gate.md) | 2h | Completed |

## Acceptance Criteria

- **Exact Validity (0% Invalid Rate)**: Every CLI and Web solver output passes the exact IEEE-754 checker (`ε = 1e-6 mm`, `det(Rot) = +1` no-flip Procrustes match, `[-ε, L+ε] x [-ε, W+ε]` sheet bounds, true analytical circle + concave polygon `>= 1.0 - 1e-6 mm` clearance, complete sets only, 12-decimal coordinates).
- **Hard Timeout & Tie-Breaker Discipline**: All runs terminate deterministically `<= 115s` (under 120s limit), and exit early immediately when `n == floor((L*W)/A_set)` or strip compaction plateaus to win `< 0.01 mm²` execution-time tie-breakers.
- **Anti-Cheat Guarantee**: Root `Cargo.lock` (`exclude = ["crates/nesting-server"]`) and `cargo tree -p nesting-cli` contain zero network crates; `nesting-core::solver` takes `&InputSpec` value structs only (zero filename/hash lookup).
- **Full CAD Studio & Compliance**: Live SSE Auto-Solver, visual SVG violation callouts, un-mirrored `+Y`-up drag & `0°..360°` rotation with lock + "Solve / Compact Remaining", 1000-file benchmark analytics, Compliance Drawer (Điều 10, 11, 15, 22), `README.md`, and B3/B5 benchmark report all verified.

## Dependencies

- Rust toolchain: `rustc 1.91.1` / `cargo 1.91.1` (pure Rust crates only; zero C/C++ FFI).
- Frontend toolchain: `node v26.7.0` / `pnpm 10.33.2` (React 19, TypeScript, Vite, Tailwind CSS v4, Vitest).
- Official training dataset: `https://github.com/miqua2308/ITHackathon.git` (`train/set_000000.json`..`set_000999.json`, fetched into gitignored `data/ITHackathon/`).

## Red Team Review

### Session — 2026-12-19
**Findings:** 15 (15 accepted, 0 rejected; full report: [red-team-review.md](./reports/red-team-review.md))  
**Severity breakdown:** 9 Critical, 5 High, 1 Medium

| # | Finding | Severity | Disposition | Applied To |
|---|---------|----------|-------------|------------|
| 1 | Input/output DoS bounds & accelerated `/api/validate` | Critical | Accept | Phases 1–4 |
| 2 | Checker bypasses (`NaN`, simplicity, `SO(2)`) & `placement_index` | Critical | Accept | Phases 1, 4 |
| 3 | `ActiveJob` `job_id`, SSE `Drop` guard & `Ctrl+C` cancel | Critical | Accept | Phases 3, 5 |
| 4 | HITL `LockedPlacement` schema, HTTP `422` & lock immutability | Critical | Accept | Phases 1–4 |
| 5 | Root `Cargo.lock` zero-network isolation (`exclude` server) | Critical | Accept | `plan.md`, Phases 1, 3–6 |
| 6 | Move 1,000-file dataset fetch & parse validation to Phase 1 | Critical | Accept | Phases 1, 5 |
| 7 | Monotonic `slide_left_exact`, `EdgeBvh` & adaptive `delta_sheet` | Critical | Accept | Phases 1, 2 |
| 8 | SPDX `OR`/`AND`, workspace `MIT` & dev-only `MPL-2.0` OSS gate | Critical | Accept | Phases 1, 3, 6 |
| 9 | Loopback `Host`, strict CORS & `X-Nesting-Studio` CSRF header | Critical | Accept | Phases 3, 6 |
| 10 | Axum 0.7 `:name`, 10 MB `DefaultBodyLimit`, `witness_a/b`, `n_max` | High | Accept | Phases 1–3 |
| 11 | Centroid pose, `Circle` branch, delta rotation & state guards | High | Accept | `plan.md`, Phases 4, 6 |
| 12 | Scalar `BenchFileRecord`, server cache & `docs/bench-1000.json` | High | Accept | Phases 5, 6 |
| 13 | Unified `bench` flags, `Fast5s` 50-file sweep & smoke PID cleanup | High | Accept | Phases 2, 5, 6 |
| 14 | Explicit Điều 15 section & unified Phase 4 `ProvenanceStats` | High | Accept | `plan.md`, Phases 4, 6 |
| 15 | `serde_json` `raw_value` 12-dec & safe JS `toFixed(12)` | Medium | Accept | Phases 1, 4 |

## Validation Log

### Session 1 — 2026-12-19
**Trigger:** Post-Red-Team `--ultra` Validation Gate (`references/validate-workflow.md`)  
**Questions asked:** 2

#### Verification Results
- **Tier:** Full (6 phases — Fact Checker, Flow Tracer, Scope Auditor, Contract Verifier)
- **Claims checked:** 90+ across `plan.md` & `phase-01..06` (via 4-reviewer Red-Team + automated sweep)
- **Verified:** All reconciled | **Failed:** 0 | **Unverified:** 0

#### Questions & Answers
1. **[Architecture]** Khi người dùng kéo/xoay mảnh trên Web CAD Canvas, bạn muốn chạy kiểm tra khe 1 mm theo cách nào?
   - Options: Giữ 1 nguồn toán học duy nhất ở Rust qua POST /api/validate (Recommended) | Thêm bản mirror IEEE-754 TypeScript checker chạy 60fps ngay trên trình duyệt
   - **Answer:** Giữ 1 nguồn toán học duy nhất ở Rust qua POST /api/validate (Recommended)
   - **Rationale:** Guarantees DRY single mathematical authority (`nesting-core::checker`) with `< 5 ms` `EdgeBvh` latency + `AbortController`/`layoutRevision` race guards, eliminating Rust/TS drift ahead of the `2026-12-20 23:59` deadline.
2. **[Tradeoffs]** Bạn có muốn bổ sung nhánh tối ưu Periodic Super-Block Tiling trong Phase 2 cho các bộ test có mảnh/hình tròn nhỏ (`n_max > 40`)?
   - Options: Thêm nhánh nhanh Periodic Super-Block Tiling khi n_max > 40 (Recommended) | Giữ nguyên thuật toán ghép liên bộ tổng quát
   - **Answer:** Thêm nhánh nhanh Periodic Super-Block Tiling khi n_max > 40 (Recommended)
   - **Rationale:** Protects against `O(M^2)` search blowup on small-piece / high-`n` Final Round evaluation sets while keeping verified exact `g_safe = 1.005 mm` spacing and tail-strip completion.

#### Confirmed Decisions
- Single-source Rust checker via `POST /api/validate` (accelerated with `EdgeBvh` + `spawn_blocking` + `AbortController`/`layoutRevision`): confirmed (no client-side TS checker duplication).
- High-`n` Periodic Super-Block Tiling (`n_max > 40` unlocked sheet): added to Phase 2 with unit test `test_high_n_periodic_superblock_tiling`.

#### Action Items
- [x] Propagate Periodic Super-Block Tiling (`n_max > 40`) & unit test to `phase-02-high-performance-anytime-solver.md`

#### Impact on Phases
- Phase 2: Added Periodic Super-Block Fast Path for `n_max > 40` and `test_high_n_periodic_superblock_tiling` verification test.

### Whole-Plan Consistency Sweep
- Files reread: `plan.md`, `phase-01-core-checker-and-baseline-cli.md`, `phase-02-high-performance-anytime-solver.md`, `phase-03-local-streaming-api-and-studio-shell.md`, `phase-04-interactive-cad-editor-and-hitl.md`, `phase-05-batch-benchmark-and-dataset-analytics.md`, `phase-06-compliance-drawer-docs-and-submission-gate.md`
- Decision deltas checked: 17 (15 Red-Team accepted findings + 2 Validation Session 1 decisions)
- Reconciled stale references: 4 (centroid formula in Phase 1 diagram, `ActiveJob`/SSE diagram in Phase 3, isolated `Cargo.lock`/`bench-1000.json` diagram in Phase 6, `crates/` path & Điều 15 in `plan.md`)
- Unresolved contradictions: 0

<!-- Verifier Receipt -->
`ultra: picked=1/5 margin=low unanimous=no rejected_all=no`
