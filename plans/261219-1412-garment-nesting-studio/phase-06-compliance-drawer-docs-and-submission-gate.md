---
phase: 6
title: "Responsible AI Compliance Drawer, OSS Inventory & Submission Gate"
status: completed
priority: P1
effort: "2h"
dependencies: [4, 5]
---

# Phase 6: Responsible AI Compliance Drawer, OSS Inventory & Submission Gate

## Goal

Maximize the 10-point Responsible AI & Compliance rubric (Tie-breaker #3: Điều 10, 11, 15, 22) and Presentation/Completeness scores by adding an automated OSS license attribution generator, the in-app Responsible AI & Compliance Drawer, official Section B3/B5 benchmark documentation, `README.md`, and a deterministic end-to-end submission verification gate.

## Requirements

- **Functional Requirements**:
  <!-- Updated: Red Team Review - SPDX OR/AND + dev-only MPL-2.0 OSS gate, explicit Điều 15 section, docs/bench-1000.json emission, Fast5s 50-file alignment, isolated server test, and owned-PID live smoke block -->
  - **Automated Third-Party OSS License Inventory (`scripts/generate-oss-notices.ps1` — Điều 22)**:
    - Extract resolved third-party Rust crates (`cargo metadata --format-version 1` across root workspace + `crates/nesting-server/Cargo.toml`, excluding workspace members which declare `license = "MIT"`) and frontend npm packages (`pnpm licenses list --prod --json` for runtime + `pnpm licenses list --json` for build-time `devDependencies`, tagged `scope: "runtime" | "dev"`), emitting canonical `web/src/generated/oss-licenses.json` (and mirroring to `docs/oss-licenses.json`).
    - Parse compound SPDX boolean expressions (`OR` / `AND`) properly: accept any permissive `OR` branch in `{MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, Unicode-DFS-2016, Zlib, 0BSD, Unlicense, BSL-1.0, CC0-1.0, CC-BY-4.0, BlueOak-1.0.0}`, explicitly classify build-time `MPL-2.0` (`lightningcss` under Tailwind CSS v4 `devDependencies`) as documented dev-only, and hard-fail non-zero on any strong copyleft (`GPL-*`, `AGPL-*`, `SSPL-*`) or unlicensed third-party dependency.
  - **Responsible AI & Compliance Drawer (`web/src/components/ComplianceDrawer.tsx`)**:
    - Accessible from the top Studio header alongside a live **Layout Provenance Pill** (`AI Auto-Nested` | `Human-Guided HITL (N edits)` | `External Import` + `IEEE-754 Verified ✓` / `Validating...` gated by `validatedRevision === layoutRevision`):
      1. **Điều 10.3 — AI Transparency & Human-in-the-Loop Oversight**: Clearly labels automated heuristic/metaheuristic placements vs human overrides, renders Phase 4's unified `ProvenanceStats.events[]` audit trail (solves, imports, locked pieces, manual drags/rotations, HITL compactions), and documents how the deterministic IEEE-754 Vector Checker (`ε = 1e-6 mm`) gates every output before export.
      2. **Điều 11 — Data Privacy & Zero-PII Architecture**: Certifies 100% localhost execution (`127.0.0.1`), zero PII collection, zero cloud telemetry/trackers, strict loopback `Host` + CSRF headers, and geometric-only schema ingestion (`L, W, pieces`).
      3. **Điều 15 — 100-Point Rubric & Evaluation Alignment**: Displays live verifiable criteria alignment across all 6 rubric dimensions (Creativity 20, Engineering & AI 25, Feasibility 20, Product & Demo 15, Presentation 10, Responsible AI & Compliance 10) plus verified competition metrics (`0%` invalid rate, `< 120s` hard cap, anti-cheat zero-network CLI proof).
      4. **Điều 22 — Intellectual Property & Open-Source Attribution**: Searchable, filterable inventory table (Runtime vs Build-Tool filter) rendering `web/src/generated/oss-licenses.json` across both Rust (`Cargo`) and Web (`pnpm`) dependencies.
  - **Official Benchmark Report & Registration Dossier Readiness (`docs/benchmark-report.md`, `docs/bench-1000.json` & `scripts/export-b3-b5-report.ps1`)**:
    - Run `nesting-cli bench` across the **full 1,000-file official training dataset** (`--dir data/ITHackathon/train --timeout-ms 250 --seed 42 --json-out docs/bench-1000.json`, ~3–4 minutes total, compact `< 500 KB` scalar records served by `GET /api/bench/preset`) plus a high-budget stratified benchmark (`50 files @ 5000 ms`, `--preset fast --stride 20 --seed 42`), compiling `docs/benchmark-report.md` with reproducible tables ready to paste directly into **Section B3 (Architecture & Algorithm)** and **Section B5 (Preliminary Experimental Results)** of `01 - Hồ sơ đăng ký.doc`.
  - **Deliverable `README.md` & Single-Binary Production Verification (Điều 12)**:
    - Author `README.md` covering: Problem & Mathematical Guarantees, System Architecture (Core / CLI / isolated Server / Web Studio), Quickstart Build & Run (`cargo` + `pnpm`), Zero-Network CLI Evaluation Command, 3-Minute Live Demo Script, Full-1000 Benchmark Summary, Final Round Extensibility (Điều 9), and Responsible AI & OSS License Compliance (Điều 10, 11, 15, 22).
    - Verify `nesting-server` serves the compiled `web/dist` production bundle cleanly on `http://127.0.0.1:3001` via an owned-PID `Start-Process` / `try ... finally { Stop-Process }` smoke script leaving zero orphan processes.
- **Non-Functional Invariants**:
  - `git status` at completion must contain zero secrets, zero `.env` files, zero `data/ITHackathon` files, and zero untracked build artifacts.
  - All claims in `README.md` and `docs/benchmark-report.md` must come from actual verified `nesting-cli bench` execution receipts — zero fabricated numbers.

## Architecture & Data Flow

```text
Cargo.lock + crates/nesting-server/Cargo.lock + web/pnpm-lock.yaml ──► scripts/generate-oss-notices.ps1
                                        ├──► docs/oss-licenses.json
                                        └──► web/src/generated/oss-licenses.json ──► ComplianceDrawer.tsx

data/ITHackathon/train (1000 files) ──► scripts/export-b3-b5-report.ps1 (nesting-cli bench)
                                        ├──► docs/bench-1000.json (served by GET /api/bench/preset)
                                        └──► docs/benchmark-report.md (0% invalid proof + B3/B5 tables)

web/dist (pnpm build) ──► served by standalone crates/nesting-server (http://127.0.0.1:3001)
```

## Files to Create / Modify

- Create: `scripts/generate-oss-notices.ps1` — PowerShell extractor generating `web/src/generated/oss-licenses.json` (and mirror `docs/oss-licenses.json`) with SPDX `OR`/`AND` evaluation, runtime vs build-tool separation, workspace exclusion, and strong-copyleft hard-fail gate.
- Create: `docs/oss-licenses.json` & `web/src/generated/oss-licenses.json` — Generated machine-verified third-party license manifests.
- Create: `web/src/components/ComplianceDrawer.tsx` — Slide-over drawer with Điều 10.3 AI/HITL provenance log, Điều 11 Zero-PII & offline proof, Điều 15 100-point rubric checklist, and Điều 22 searchable Runtime/Build-Tool OSS attribution table.
- Modify: `web/src/App.tsx` — Mount revision-gated provenance status pill and `Compliance & Responsible AI` drawer button in Studio header.
- Create: `scripts/export-b3-b5-report.ps1` — Automated benchmark runner executing the 1,000-file sweep (`--timeout-ms 250 --seed 42`, emitting compact `docs/bench-1000.json`) + stratified `50`-file `Fast5s` (`--preset fast --stride 20 --seed 42`) sweep and compiling `docs/benchmark-report.md`.
- Create: `docs/bench-1000.json` & `docs/benchmark-report.md` — Compact 1,000-file scalar JSON preset (for `GET /api/bench/preset`) & verified Markdown benchmark tables formatted for `01 - Hồ sơ đăng ký` Sections B3 & B5.
- Create: `README.md` — Root project documentation, setup/CLI/demo instructions, architecture, Điều 10/11/15/22 compliance, and OSS attribution summary.

## Tasks & Steps

- [x] Write and run `scripts/generate-oss-notices.ps1` to generate `web/src/generated/oss-licenses.json` and `docs/oss-licenses.json`; verify SPDX `OR`/`AND` parsing excludes workspace crates, tags runtime vs dev-only (`MPL-2.0` `lightningcss`), and enforces `0` strong-copyleft (`GPL`/`AGPL`/`SSPL`) or unlicensed third-party violations.
- [x] Implement `web/src/components/ComplianceDrawer.tsx` (covering Điều 10.3, Điều 11, Điều 15, Điều 22) and wire the revision-gated provenance pill + session override audit log from Phase 4's `ProvenanceStats` in `web/src/App.tsx`.
- [x] Add component/unit tests in `web/src/components/ComplianceDrawer.test.ts` (or `oss-licenses` schema test) verifying non-empty Cargo & pnpm license entries and provenance state transitions (`AI Auto-Nested` / `External Import` -> `Human-Guided HITL` on drag/rotate/lock).
- [x] Write and run `scripts/export-b3-b5-report.ps1` to execute `nesting-cli bench` over all `1,000` files in `data/ITHackathon/train` (`--timeout-ms 250 --seed 42 --json-out docs/bench-1000.json`, `invalid_count == 0` mandatory gate) + stratified `50`-file `Fast5s` (`--preset fast --stride 20 --seed 42`) benchmark, producing `docs/benchmark-report.md` and `docs/bench-1000.json`.
- [x] Write root `README.md` with exact build/run commands, zero-network CLI evaluation syntax, Web CAD Studio + HITL demo script, verified benchmark metrics from `docs/benchmark-report.md`, Final Round (Điều 9) extension architecture, and Điều 10/11/15/22 compliance summary.
- [x] Execute the full **Submission Verification Gate**: root & server Rust tests, root `Cargo.lock` + CLI zero-network audit, `pnpm build`, owned-PID single-server smoke check on `http://127.0.0.1:3001/api/health` and `/`, and clean `git status` check.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/generate-oss-notices.ps1
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/export-b3-b5-report.ps1
cargo test --workspace --release
cargo test --manifest-path crates/nesting-server/Cargo.toml --release
cargo build --manifest-path crates/nesting-server/Cargo.toml --release
cargo tree -p nesting-cli
if (Select-String -Path Cargo.lock -Pattern 'name = "(tokio|hyper|axum|reqwest|mio|socket2)"') { throw "Network crate leaked into root Cargo.lock!" }
cd web
pnpm typecheck
pnpm test
pnpm build
cd ..

# Owned-PID production single-binary smoke test (never kills foreign processes)
if (Get-NetTCPConnection -LocalPort 3001 -State Listen -ErrorAction SilentlyContinue) { throw "Port 3001 already in use before smoke test" }
$srv = Start-Process -FilePath "crates/nesting-server/target/release/nesting-server.exe" -PassThru -NoNewWindow
try {
  Start-Sleep -Seconds 2
  $health = Invoke-RestMethod -Uri "http://127.0.0.1:3001/api/health"
  if ($health.status -ne "ok") { throw "Health check failed" }
  $page = Invoke-WebRequest -Uri "http://127.0.0.1:3001/" -UseBasicParsing
  if ($page.StatusCode -ne 200) { throw "SPA static serve failed" }
} finally {
  if ($srv -and !$srv.HasExited) { Stop-Process -Id $srv.Id -Force }
}
```

**Expected Pass Criteria**:
- `scripts/generate-oss-notices.ps1` exits `0`, writing `web/src/generated/oss-licenses.json` & `docs/oss-licenses.json` with `0` strong-copyleft/unlicensed violations.
- `scripts/export-b3-b5-report.ps1` exits `0`, confirming `1000/1000` official training files solved with `invalid_count: 0` and generating `docs/bench-1000.json` (`< 500 KB`) & `docs/benchmark-report.md`.
- `cargo test --workspace --release`, `cargo test --manifest-path crates/nesting-server/Cargo.toml --release`, `pnpm typecheck`, `pnpm test`, and `pnpm build` all exit `0`.
- `cargo tree -p nesting-cli` and root `Cargo.lock` confirm zero network dependencies in the standalone CLI binary.
- Live single-binary smoke check returns `status: "ok"` and HTTP `200`, then cleanly terminates `$srv` leaving port `3001` free.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *`pnpm licenses list --json` output shape varies across pnpm major versions (`pnpm 10.33.2`)*: *Break signal*: PowerShell JSON property lookup misses license array grouping (`{ "MIT": [ ... ] }` vs flat list). *Pre-decided response*: handle `pnpm 10` license-keyed map format (`PSObject.Properties` iterating license SPDX keys -> package arrays) with fallback inspection of `node_modules/*/package.json` if needed, asserted non-empty (`count >= 5`) in `generate-oss-notices.ps1`.
  2. *Last-minute documentation drift from actual CLI flags*: *Break signal*: a command in `README.md` fails copy-paste execution. *Pre-decided response*: verify every `nesting-cli --help` flag and execute each `README.md` command verbatim during the final submission gate before marking Phase 6 complete.
- **Rollback Strategy**: Regenerate `oss-licenses.json` and `docs/benchmark-report.md` deterministically via their scripts at any time; `ComplianceDrawer.tsx` is an isolated read-only UI surface that cannot regress solver or checker correctness.
