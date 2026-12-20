---
title: Plan IT Hackathon 2026 CAD Nesting Studio (--ultra)
date: 2026-12-19
summary: Authored and red-team validated 6-phase Rust + React CAD Nesting Studio plan via --ultra best-of-5 verifier mode
---

# Plan IT Hackathon 2026 CAD Nesting Studio (--ultra)

## What happened
- Read all three official IT Hackathon 2026 competition documents from Google Drive (`01 - Hồ sơ đăng ký`, `02 - Đề thi IT Hackathon 2026.docx`, and view-only `03 - Thể lệ IT Hackathon.docx` inspected via Chrome), plus the 1,000-file training corpus (`https://github.com/miqua2308/ITHackathon.git`) and the official Vercel checker demo (`https://it-hackathon-2026.vercel.app/`).
- Confirmed product & architectural constraints with the user ahead of the `2026-12-20 23:59 GMT+7` Preliminary Round deadline: Rust native core/solver (`rustc 1.91.1`), isolated zero-network Offline CLI (`nesting-cli`), standalone local Rust Axum HTTP/SSE server (`nesting-server`), and React + TypeScript + Vite + Tailwind CSS (`pnpm 10.33.2`) full CAD Nesting Studio (`HOLD SCOPE`).
- Executed `/ak-plan --ultra` (same-tier best-of-5 on active session model): dispatched 5 independent read-only `ultra-planner-ro` candidates in parallel, anonymized them to `Candidate A..E`, and audited all 5 through `ultra-kongming-ro`. Selected **Candidate A (Original #1)** at `106/120` (`ultra: picked=1/5 margin=low unanimous=no rejected_all=no`).
- Scaffolded `plans/261219-1412-garment-nesting-studio/` via `ak plan create` / `ak plan add-phase`, materialized Candidate #1 unchanged into `plan.md` + `phase-01..06-*.md`, and persisted all 5 candidates + Kongming's ranking report under `reports/`.
- Ran Full-tier 4-persona Red-Team Review (Security Adversary, Failure Mode Analyst, Assumption Destroyer, Scope & Contract Critic), deduplicated 15 evidence-backed findings (9 Critical, 5 High, 1 Medium), obtained user approval to apply all 15, and completed Validation Session 1 (confirming single-source `EdgeBvh`-accelerated Rust `/api/validate` + Phase 2 Periodic Super-Block Tiling for `n_max > 40`).
- Verified `ak plan validate` (exit `0`), `ak plan reindex --apply` (6 phases, 36 actionable tasks), and Whole-Plan Consistency Sweep (`0` stale references, `0` broken links).

## Key Decisions
- Excluded `crates/nesting-server` from root `Cargo.toml` (`exclude = ["crates/nesting-server"]`) with its own `Cargo.lock` so root `Cargo.lock` and `nesting-cli` stay 100% network-free for anti-cheat compliance.
- Moved `scripts/fetch-dataset.ps1` and `1000/1000` official dataset schema validation into Phase 1 (Hour 1) to prevent late schema surprises.
- Standardized on centroid-anchored `SO(2)` poses (`cx, cy, thetaRad`), `serde_json` `raw_value` 12-decimal numeric formatting, monotonic `ActiveJob` with RAII SSE `Drop` cancellation, loopback `Host` + `X-Nesting-Studio: 1` CSRF protection, SPDX `OR`/`AND` OSS auditing (Điều 22), explicit Điều 15 coverage, and Periodic Super-Block Tiling (`n_max > 40`).

## Next Steps
- Wait for explicit user approval to start implementation via `/ak-cook plans/261219-1412-garment-nesting-studio/plan.md`.

> Historical work record — not durable authority. Prefer docs/specs/ADRs for current decisions.
