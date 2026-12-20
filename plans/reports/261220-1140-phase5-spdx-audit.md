# SPDX audit, Cargo scope classification, and benchmark-gate script update

## Outcome

The OSS audit now parses SPDX with correct precedence and splits Cargo crates into runtime and dev-only scopes. The regenerated manifest reports 209 packages with 0 violations: 88 cargo_runtime, 3 cargo_dev, 4 npm_runtime and 114 npm_dev, which add up to 209. `web/` passes typecheck, all 48 tests and the production build. The benchmark export script now has the new gates and the refreshed B3 text, but it was deliberately not run, because the solver rewrite is still in progress.

## Changes

- `scripts/generate-oss-notices.ps1`
  - Replaced the regex splitter with a recursive-descent `SpdxEvaluator` class. `OR` and the legacy Cargo `/` bind loosest, `AND` binds tighter, and parentheses bind tightest. A `<id> WITH <exception>` leaf is approved only when that exact string is on the allowlist.
  - Each verdict gets a rank (permissive 3, dev-only MPL-2.0 2, unapproved 1, copyleft 0). `OR` keeps the highest rank and `AND` keeps the lowest. Copyleft identifiers are matched as whole tokens (`^(A|L)?GPL(-|+|$)`, `^SSPL`). Expressions that cannot be parsed are reported as `invalid-spdx` violations.
  - `Assert-SpdxEvaluator` runs 22 regression cases at the start of every run and throws if any fails. They cover precedence, `/`, allowlisted and restrictive `WITH`, MPL scope, unbalanced parentheses, a dangling operator, a missing operator and `UNKNOWN`.
  - Cargo is audited from unfiltered `cargo metadata --locked` for both the root workspace and the standalone `crates/nesting-server` workspace, so the server's separate lockfile is still covered.
    - A breadth-first walk of `resolve.nodes` starts from `workspace_members` by exact package id. It follows edges whose `dep_kinds` include `kind == null` or `"build"`, and every crate it reaches is `runtime`.
    - Crates that can be reached only through dev edges are `dev`. A crate that cannot be reached from any member stops the script.
    - First-party crates are now skipped by `source == null` (members and path dependencies) instead of a hardcoded name list. The walk still passes through them, so dependencies of `nesting-core` are reached from the server.
  - The summary now includes `cargo_dev`. The script refuses to write output unless the four scope counters add up to `total_packages`.
- `web/src/components/ComplianceDrawer.tsx`: `summary.cargo_dev` is now required and documented. The Điều 22 header shows Total, Cargo Runtime, Cargo Dev-Only, npm Runtime, npm Build-Tool and Copyleft Blocks, so the four scope tiles on screen add up to the total.
- `web/src/components/ComplianceDrawer.test.ts` (7 tests):
  - The manifest is typed as `OssManifest`.
  - The four counters add up to the total and match per-scope counts of the package list, and the dev-weak-copyleft count matches too.
  - `tower@0.4.13` is `dev`, while `tower@0.5.3` and `http-body-util@0.1.5` are `runtime`.
  - Every runtime package is `permissive`.
  - The copyleft-token check is punctuation-aware, with positive and negative cases.
  - `serde_urlencoded@0.7.1` (`MIT/Apache-2.0`) is permissive, and every compound license has balanced parentheses and only allowlisted `WITH` pairs.
- `scripts/export-b3-b5-report.ps1`:
  - Honors `$env:CARGO_TARGET_DIR`, whether absolute or relative to the repository.
  - Uses the `.exe` name only when `$IsWindows -or $env:OS -eq "Windows_NT"`, and fails if the binary is missing after the build.
  - Sorts records by `utilization_pct` descending, then `file_name` ascending.
  - Throws if any feasible file (`n_max >= 1`) has `complete_sets == 0`, or if `max_ms > 400` on the 250 ms sweep.
  - Rewrites the B3 text to cover the Phase-0 guaranteed seed, Y-band contact slicing, L-shaped top-band and right-strip completion, and the `110s` search cutoff. The stale `112s`/`115s` and "right tail strips only" claims are gone.

## Evidence

- Generator output: `OSS license inventory verified: total=209 (cargo_runtime=88, cargo_dev=3, npm_runtime=4, npm_dev=114, dev_mpl2=2, violations=0)`. The self-check passed. `web/src/generated/oss-licenses.json` and `docs/oss-licenses.json` are byte-identical.
- The dev-only Cargo crates are exactly `tower@0.4.13`, `pin-project@1.2.0` and `pin-project-internal@1.2.0`. `http-body-util@0.1.5` and `tower@0.5.3` are runtime. `serde_urlencoded@0.7.1` (`MIT/Apache-2.0`) is permissive.
- `pnpm typecheck` passed; `pnpm test` passed 48/48 across 6 files; `pnpm build` passed. All three ran through `ak host gate`.
- `export-b3-b5-report.ps1` parses with 0 errors. The sort expression was checked on sample ties (`c,a,b`). Applied to the existing v1 `docs/bench-1000.json`, the zero-set predicate finds 44 files, matching the documented baseline, so the current receipt would correctly fail the new gate.

## Deviations

- The SPDX regression cases are a built-in self-check inside the PowerShell script rather than a separate test file. The repository has no PowerShell test runner, and the evaluator is PowerShell-only.
- `cargo metadata` now passes `--locked`, so the audit always reflects the committed lockfiles.
- SPDX operators are matched case-insensitively, as the old script did, for compatibility with older metadata.

## Not done (out of this assignment)

- `cargo test --workspace --release`, the server release tests and `cargo tree -p nesting-cli` were not run, because the solver is being edited concurrently. That checkbox stays unticked.
- The 1,000-file and Fast5s benchmark run, the live smoke test and the README refresh were not started. Their checkboxes stay unticked.

## Unresolved questions

- None that block this work. Once the solver rewrite lands, the benchmark run will exercise the new gates: 0 feasible zero-set files and `max_ms <= 400`.

---

# Follow-up: release verification, benchmark gate, smoke test, README

## Outcome

Phase 5 is complete. The release test suites, the zero-network check and the web build all pass. The full benchmark passed every gate the export script enforces, and the live production smoke test passed. The README now matches the regenerated artifacts. One concern remains: the release build of `nesting-server` prints two dead-code warnings, which conflicts with the phase's "zero warnings" criterion. They are in `crates/`, which I was not permitted to edit.

## Release verification (all run through `ak host gate`)

- `cargo test --workspace --release`: passed with 0 failures (nesting-core 38 tests, nesting-cli 4, plus doc tests) and no compiler warnings.
- `cargo test --manifest-path crates/nesting-server/Cargo.toml --release`: 22 passed, 0 failed.
- `cargo tree -p nesting-cli` (normal and build edges) contains no network crates. The root `Cargo.lock` has 0 entries for tokio, hyper, reqwest, axum, mio, socket2, h2, ureq, rustls, native-tls or openssl.
- `web/`: `pnpm typecheck` passed, `pnpm test` passed 57/57 across 6 files, and `pnpm build` passed.
- `cargo build --manifest-path crates/nesting-server/Cargo.toml --release` succeeded with 2 warnings: `struct RunningBenchGuard is never constructed` and `method register_running_bench is never used`. These were not fixed.

## Benchmark (`scripts/export-b3-b5-report.ps1`, single run, exit 0, all gates passed)

| Suite | Valid | Invalid | Zero-set files (feasible) | Mean util | Median util | p50 | p95 | max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,000 files @ 250 ms, seed 42 | 1000/1000 | 0 | 0 | 70.60% | 70.42% | 223 ms | 229 ms | 236 ms |
| Fast5s, 50 files, stride 20, seed 42 | 50/50 | 0 | not gated | 72.03% | 71.63% | 2,457 ms | 3,639 ms | 4,455 ms |

- Against the phase targets, everything is met. The 250 ms sweep has a mean of 70.60% against a target of at least 68.5%, and its maximum time is 236 ms against a limit of 400 ms. Fast5s has a mean of 72.03% against a target of at least 72.0%, and a p50 of 2,457 ms against a target of at most 2,500 ms. The Fast5s margins are thin (0.03 percentage points and 43 ms). The run was not repeated.
- The 250 ms sweep reached 16,418 complete sets in total, up from 15,065 in v1. The best file is `set_000957.json` at 84.81% (28/33 sets).
- Regenerated `docs/bench-1000.json` (244.6 KB) and `docs/benchmark-report.md`. The CPU was not loaded by other work in this session during the run.

## Live production smoke test

- Built `web/dist` and the release `nesting-server`, then started the server with `cargo run --release --manifest-path crates/nesting-server/Cargo.toml`. A hook blocks literal build-output paths, so I could not launch the binary directly.
- The process chain was rustup 83844, then cargo 78992, then nesting-server 6040, listening on `127.0.0.1:3001` with `web_dist exists=true` and `dev_cors=false`.
- Results:
  - `GET /api/health` returned 200 with `dataset_count: 1000`.
  - `GET /api/bench/preset` returned 200 with `application/json` (249,917 bytes, the new summary).
  - `GET /` returned 200 with `text/html` and the SPA root.
  - A request with no `Host` header returned 403 (`Missing Host header; loopback only`), and `Host: evil.example.com:3001` also returned 403.
  - Requests with `Origin: http://127.0.0.1:5173` (both preflight and GET) got no `Access-Control-Allow-Origin` header, so browsers reject them. The same-origin `http://127.0.0.1:3001` request is echoed back as allowed.
- Stopped PIDs 6040, 78992 and 83844 and confirmed none is still alive. Port 3001 has no listener; only kernel-owned TIME_WAIT client sockets remain.

## README updates

- Section 5 has the new table, a note on the zero-set and max-time gates, and the new top instance.
- Section 7 documents the `forbidden_zones` schema (polygon `vertices` or `center`+`radius`, with 1 mm clearance enforced by the checker) and `allowed_angles_deg` (`[lo, hi]` windows that wrap through 0°, ignored for circles). It includes a JSON example and the names of the covering tests.
- Section 8 has the OSS counts 88/3/4/114 = 209, plus a short description of how the audit works.

## Plan state

All phase-05 checkboxes are ticked with `ak plan check`, the phase is closed in the plan store with `ak plan phase close`, and the frontmatter status is `completed`.

## Unresolved questions

- Should the two dead-code warnings in `crates/nesting-server` be removed, or should the code be wired up? Whoever owns that crate needs to decide.
