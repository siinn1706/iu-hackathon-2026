---
title: Implement IT Hackathon 2026 2D Garment Nesting Studio
date: 2026-12-19
summary: "Implemented pure-Rust nesting engine, zero-network CLI, loopback SSE server, React CAD Studio, and 1000-file verified benchmark (0% invalid)"
---

# Implement IT Hackathon 2026 2D Garment Nesting Studio

## Outcome
Completed all 6 phases of `plans/261219-1412-garment-nesting-studio/plan.md` end-to-end (`--auto`, HOLD SCOPE) for IT Hackathon 2026:
- Pure-Rust core kernel (`crates/nesting-core`) with exact IEEE-754 vector checker (`ε = 1e-6 mm`, algebraic `SO(2)` `det = +1` Procrustes fit, analytical circle + concave polygon distances, lazy `OnceCell<EdgeBvh>` + bounded uniform spatial grid `< 5 ms` on dense 200×96 layouts), 12-decimal `serde_json::value::RawValue` formatting, and anytime parallel multi-set solver (OBB normalization, Periodic Super-Block tiling with `k=1`/`k=2` split, `SpatialIndex::rollback_to`, Stage 1 parallel portfolio, Stage 2 LNS/SA + centroid-pivoted `(dx, dy, dθ)` compaction, HITL `locked_placements` completion, and Điều 9 static-obstacle/restricted-angle seam).
- Zero-network offline CLI (`crates/nesting-cli`: `solve`, `check`, `validate-dataset`, `bench`) isolated from `crates/nesting-server` via root `Cargo.toml` `exclude = ["crates/nesting-server"]`.
- Standalone loopback Axum 0.7 SSE server (`crates/nesting-server`) with `Host` allowlist, strict CORS, `X-Nesting-Studio: 1` CSRF guard, 10 MB body limit, serialized `ActiveJob` transition lock + `SseCancelOnDrop`, `/api/validate`, `/api/solve`, `/api/bench`, cached `/api/bench/result/:name`, `/api/bench/preset`, and SPA `web/dist` static serving.
- React 19 + TypeScript + Vite + Tailwind CSS v4 CAD Nesting Studio (`web/`) with un-mirrored `+Y`-up SVG canvas, zero-drift centroid-anchored drag & `0°..360°` CCW rotation, piece/set locking, 50-slot Undo/Redo, revision-guarded live validation, HITL `"Solve / Compact Remaining"`, pure-SVG 1,000-file Benchmark Analytics, and Responsible AI & OSS Compliance Drawer (Điều 10.3, 11, 15, 22).

## Key Engineering Fixes & Code Review Hardening
- Replaced per-set `SpatialIndex` grid cloning with in-place `SpatialIndex::rollback_to` and widened Periodic Super-Block tiling to all multi-set sheets (`n_max >= 3`), raising 50-file 500 ms utilization from `11.48%` to `67.86%`.
- Resolved all 7 findings from independent `code-reviewer` audit: capped `n_cap` against `MAX_PLACEMENTS` (`20_000`) to prevent OOM on huge sheets, separated parallel `k=1` from `k=2` super-block search under bounded sub-budgets, preserved locked complete sets on early timeout/cancel fallback, added `transition_lock` to `AppState::start_new_job`, captured pre-interaction snapshots for canvas drag/rotate Undo, hardened JSON upload/fail-closed export checks, and added unmount `AbortController.abort()` cleanup in `BenchmarkView`.
- Switched `checker.rs` `EdgeBvh` construction to lazy `OnceCell<EdgeBvh>` so close-pair 200×96 validation stays reliably `< 5 ms` under full parallel test load.

## Verification Receipts
- Official corpus schema validation (`validate-dataset`): `1000/1000 valid, 0 errors`.
- Full 1,000-file release benchmark (`250 ms/file`, `seed=42`): `1000/1000 valid (0 invalid)`, mean `15.06` sets, `64.27%` mean / `67.15%` median utilization, `p50=226 ms`, `p95=240 ms`, `docs/bench-1000.json` (`243.6 KB`).
- Stratified 50-file `Fast5s` release benchmark (`stride=20`, `5s/file`, `seed=42`): `50/50 valid (0 invalid)`, mean `15.18` sets, `68.90%` mean / `68.79%` median utilization, `max=5003 ms`.
- Unit & integration suites: `nesting-core` `16/16` release ok; `nesting-server` `7/7` release ok; `web` `tsc --noEmit` + `vitest` `9/9` + `vite build` ok.
- Zero-network & OSS gates: root `Cargo.lock` & `cargo tree -p nesting-cli` have 0 network crates; `scripts/generate-oss-notices.ps1` verified `209` third-party packages (`0` violations).
- Live owned-PID `127.0.0.1:3001` smoke test: `/api/health` (`ok`, `dataset_count=1000`), `/api/bench/preset` (`1000`, `invalid=0`), `/` (`HTTP 200`), port `3001` freed on exit.

> Historical work record — not durable authority. Prefer docs/specs/ADRs for current decisions.
