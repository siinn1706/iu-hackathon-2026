---
phase: 5
title: "SPDX/Cargo Scope Audit & 1,000-File Benchmark Gate"
status: completed
priority: P1
effort: "1.5h"
dependencies: [2, 3, 4]
---

# Phase 5: SPDX/Cargo Scope Audit & 1,000-File Benchmark Gate

## Goal

Fix SPDX operator-precedence parsing (preserving legacy Cargo `/` `OR` syntax and whole-string `WITH` validation) and normal+build vs dev-only Cargo dependency classification without cross-OS blindspots, align `OssManifest.summary` (`cargo_runtime` + `cargo_dev`) in `ComplianceDrawer.tsx`, add v2 benchmark gates & copy to `export-b3-b5-report.ps1`, re-run full 1,000-file + 50-file `Fast5s` release benchmarks, and refresh all submission artifacts.

## Context & Audit Coverage

<!-- Updated: Red Team Review - Unfiltered cargo metadata (no cross-OS blindspot), normal+build as runtime vs dev-only (tower@0.4.13, pin-project), legacy Cargo / OR support + whole-string WITH allowlist, cargo_dev summary field in ComplianceDrawer.tsx, and v2 benchmark gates + B3 copy in export-b3-b5-report.ps1 -->
- Addresses verified `--ultra` review finding `U-A20` and validates every v2 acceptance criterion end-to-end before Preliminary Round submission.

## Files to Create / Modify

- Modify: `scripts/generate-oss-notices.ps1` — Implement recursive-descent SPDX parser (`OR` / legacy Cargo `/` lowest -> `AND` higher -> balanced `(...)` highest; whole-string `"<id> WITH <exception>"` matching against `$PermissiveAllowlist`), audit **unfiltered** `cargo metadata` walking `resolve.nodes` by exact package ID (`name + version`) treating BOTH normal (`kind == $null`) and build (`kind == "build"`) edges as `"runtime"` while classifying dev-only packages (e.g., `tower@0.4.13`, `pin-project`, `pin-project-internal` — NOT runtime `http-body-util@0.1.5` or `tower@0.5.3`) as `"dev"`, and emit separate `cargo_runtime` and `cargo_dev` counts in `summary`.
- Modify: `web/src/components/ComplianceDrawer.tsx` — Update `OssManifest.summary` interface and Điều 22 header counters to include `cargo_dev` so `cargo_runtime + cargo_dev + npm_runtime + npm_dev === total_packages`.
- Modify: `scripts/export-b3-b5-report.ps1` — Honor `$env:CARGO_TARGET_DIR`, resolve `nesting-cli.exe` vs `nesting-cli` cross-platform via `$IsWindows`, sort `records` deterministically by `utilization_pct` descending then `file_name` ascending, assert v2 acceptance invariants (`0` zero-set files and `max_ms <= 400` on the 250 ms sweep), and refresh B3 Markdown architecture copy (`110s` cutoff, Phase-0 seed, Y-band slicing, L-shaped top-band completion).
- Modify: `web/src/components/ComplianceDrawer.test.ts` — Assert `cargo_runtime + cargo_dev + npm_runtime + npm_dev === total_packages`, `tower@0.4.13` classified as `"dev"` while `http-body-util@0.1.5` and `tower@0.5.3` remain `"runtime"`, `classification === "permissive"` for all runtime packages, punctuation-aware `L?GPL`/`AGPL`/`SSPL` checks, and SPDX compound expression rules.
- Regenerate: `web/src/generated/oss-licenses.json` & `docs/oss-licenses.json` — Refreshed OSS manifest with accurate Cargo `runtime` vs `dev` classification.
- Regenerate: `docs/bench-1000.json` & `docs/benchmark-report.md` — Refreshed v2 1,000-file (`250 ms`) and 50-file (`Fast5s`) release benchmark receipts.
- Modify: `README.md` — Update Section 5 benchmark metrics table, Section 7 Điều 9 schema notes, and Section 8 OSS package counts.

## Tasks & Steps

- [x] Rewrite `Test-SpdxExpression` in `scripts/generate-oss-notices.ps1` with a recursive-descent tokenizer/parser enforcing SPDX precedence (`OR` and legacy Cargo `/` lowest -> `AND` higher -> balanced `(...)` highest, matching `"<id> WITH <exception>"` as a complete allowlisted string so `serde_urlencoded@0.7.1`'s `MIT/Apache-2.0` passes cleanly and restrictive `WITH` exceptions are rejected).
- [x] Update Cargo metadata traversal in `scripts/generate-oss-notices.ps1` using **unfiltered** `cargo metadata` (preventing Unix-only crates from hiding on Windows audits): BFS `resolve.nodes` from `workspace_members` by exact package ID along normal (`kind == $null`) AND build (`kind == "build"`) edges for `"runtime"`, classifying remaining dev-only packages (`tower@0.4.13`, `pin-project`, `pin-project-internal`) as `"dev"`, and emitting `cargo_runtime` and `cargo_dev` in `summary`.
- [x] Update `web/src/components/ComplianceDrawer.tsx` and `ComplianceDrawer.test.ts` to render and assert `cargo_runtime + cargo_dev + npm_runtime + npm_dev === total_packages`, verify `tower@0.4.13` (`dev`) vs `http-body-util@0.1.5` & `tower@0.5.3` (`runtime`), and strengthen punctuation-safe copyleft checks.
- [x] Update `scripts/export-b3-b5-report.ps1` to honor `$env:CARGO_TARGET_DIR`, choose `.exe` only on Windows (`$IsWindows -or $env:OS -eq "Windows_NT"`), break utilization ties deterministically by `file_name`, assert `0` zero-set collapses and `max_ms <= 400` on the 250 ms sweep, and refresh the Section B3 architecture prose.
- [x] Run `scripts/generate-oss-notices.ps1`, rebuild `web/` (`pnpm typecheck`, `pnpm test`, `pnpm build`), and run full release test suites (`cargo test --workspace --release`, `cargo test --manifest-path crates/nesting-server/Cargo.toml --release`, zero-network `cargo tree -p nesting-cli`).
- [x] Run `scripts/export-b3-b5-report.ps1` over the full 1,000-file official corpus and 50-file `Fast5s` slice; verify `1000/1000` valid (`0` invalid), `0` feasible zero-set collapses, `250 ms` `max_ms <= 400 ms`, mean utilization `>= 68.5%` (250 ms) / `>= 72.0%` (`Fast5s`), and converged `Fast5s` `p50 <= 2,500 ms`.
- [x] Execute live owned-PID single-binary production smoke test (`nesting-server` on `127.0.0.1:3001`: verify `/api/health`, `/api/bench/preset`, `/` SPA, fail-closed missing-`Host` `403`, and production `:5173` CORS rejection; terminate child PIDs cleanly and verify port `3001` free), and refresh `README.md` metrics & OSS counts.

## Verification

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/generate-oss-notices.ps1
Push-Location web; pnpm typecheck; pnpm test; pnpm build; Pop-Location
cargo test --workspace --release
cargo test --manifest-path crates/nesting-server/Cargo.toml --release
cargo tree -p nesting-cli
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/export-b3-b5-report.ps1
```

**Expected Pass Criteria**:
- All commands exit `0` with zero warnings and zero license violations (`cargo_runtime + cargo_dev + npm_runtime + npm_dev === total_packages`, `serde_urlencoded@0.7.1` passing).
- `docs/bench-1000.json` shows `1000/1000` valid, `0` zero-set files, `max_ms <= 400 ms`, and measurable utilization & tie-breaker latency improvements reflected in `docs/benchmark-report.md` and `README.md`.
- Live smoke test confirms production SPA + API serve cleanly on `127.0.0.1:3001` with port released cleanly afterward.

## Risk Assessment & Rollback

- **Risk**: Unfiltered `cargo metadata` includes platform-specific transitive crates (`windows-sys`, `libc`, `mio` in `nesting-server` only) whose SPDX strings may use compound expressions. **Mitigation**: Recursive-descent SPDX parser evaluates all valid permissive compound expressions cleanly and flags any real copyleft leak immediately.
- **Rollback**: Revert script, `ComplianceDrawer.tsx`, test, and generated report updates.
