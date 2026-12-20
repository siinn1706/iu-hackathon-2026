---
title: Ultra Codebase Review and v2 Hardening Plan for Garment Nesting Studio
date: 2026-12-19
summary: "Completed --ultra best-of-5 codebase review (30/85 union, 6 single-candidate catches) and authored Red-Teamed 5-phase v2 hardening and utilization plan."
---

# Ultra Codebase Review and v2 Hardening Plan for Garment Nesting Studio

## What happened

Ran a full-codebase `/ak-code-review codebase --ultra` audit on the completed Garment Nesting Studio v1 workspace (`crates/nesting-core`, `crates/nesting-cli`, `crates/nesting-server`, `web/`, `scripts/`), followed by `/ak-plan` (`hard` mode, 5 phases, `HOLD SCOPE`, Red-Team + Validation gates) to produce a ready-to-execute v2 hardening and utilization upgrade plan.

- **Stage 1 Spec Compliance**: Verified `8/8` PASS (`0` missing, `0` unjustified extra) against `plans/261219-1412-garment-nesting-studio/plan.md`.
- **Stage 2 `--ultra` Best-of-5 + Kongming Verifier**: Spawned 5 independent read-only reviewers (`85` raw items); anonymized and verified by Kongming into `30` source-verified unique items (`21` Part A defects `U-A1..U-A21`: `5` Critical, `7` High, `8` Medium, `1` Low; `9` Part B improvements `U-B1..U-B9`: `5` High, `4` Medium) with `6` single-candidate-only catches (`ultra: union=30/85 single_candidate_only=6`). Report written to `plans/reports/code-review-261220-codebase-ultra.md`.
- **Empirical Solver Diagnosis**: Inspected `docs/bench-1000.json` and confirmed `44/1000` files collapsed to `0` complete sets on the `250 ms` sweep (`set_000866.json` overran to `1,740 ms`). Uncontended read-only CLI runs packed `19/28` sets (`66.88%`) on `set_000866` in `48 ms` and `25/33` sets (`74.62%`) on `set_000688` in `110 ms`, proving budget/contention starvation plus inverted `min_piece_h`.
- **v2 Plan + Hostile Red-Team Gate**: Created `plans/261219-1751-garment-nesting-v2-hardening-and-utilization/` (`5` phases, `40` tasks). Three parallel hostile Red-Team reviewers surfaced `15` deduplicated findings (`9` Critical, `5` High, `1` Medium; `15` accepted, `0` rejected, recorded in `reports/red-team-review.md`). All `15` findings were applied across `plan.md` and `phase-01`..`phase-05`, and `ak plan validate` exited `0`.

## Key decisions

- **Pre-authorized autonomous defaults**: Applied all `(Recommended)` Red-Team and Validation choices without blocking, per user instruction (`"cứ theo mọi khuyến nghị của bạn, tôi đi ngủ đây"`).
- **Single Điều 9 constraint carrier**: Kept `InputSpec::forbidden_zones` and `PieceDef::allowed_angles_deg` as the sole validated carrier (no duplicate `SolverConfig` overrides) with read-only hatched defect overlays in `CadCanvas.tsx`, preserving parity between CLI, `/api/solve`, and `/api/validate`.
- **Numerically stable `SO(2)` guard**: Enforced `signed_area(q) > 0.0` (dropping cancellation-prone `det(H) > 0.0`) so valid high-aspect rotated polygons pass while CW mirror slivers fail.
- **Unfiltered Cross-OS SPDX + Cargo scope**: Audited unfiltered `cargo metadata`, classified normal + build Cargo edges as `"runtime"` and dev-only crates (`tower@0.4.13`, `pin-project*`) as `"dev"` (`cargo_dev` field in `OssManifest.summary`), and supported legacy Cargo `/` as SPDX `OR` (`serde_urlencoded@0.7.1`).
- **Zero product code mutations**: Preserved the planning-only boundary (edits restricted to `plans/reports/`, `plans/261219-1751-garment-nesting-v2-hardening-and-utilization/`, and `plans/journals/`).

## Next steps

- Execute the validated 5-phase v2 plan via `/ak-cook plans/261219-1751-garment-nesting-v2-hardening-and-utilization/plan.md --auto` to eliminate all `44` zero-set collapses, close all `21` verified defects, and lift 1,000-file mean utilization from `64.27%` toward `>= 68.5%` (and `Fast5s` from `68.90%` toward `>= 72.0%`).

> Historical work record — not durable authority. Prefer docs/specs/ADRs for current decisions.
