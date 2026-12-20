# Garment Nesting Studio — IT Hackathon 2026

High-performance 2D irregular garment pattern nesting engine, exact IEEE-754 vector verifier, zero-network offline CLI, and interactive React + TypeScript CAD Nesting Studio built in pure Rust (`nesting-core`, `nesting-cli`, `nesting-server`) and React 19 + Tailwind CSS v4 (`web/`).

---

## 1. Problem & Exact Mathematical Guarantees

- **Coordinate Space**: Rectangular fabric roll `L × W` mm (`L, W` positive integers), origin `(0, 0)` bottom-left, `+X` right, `+Y` up, continuous CCW rotation `θ ∈ [0, 2π)`. The SVG CAD viewport projects `(x_math, y_math) → (x_math, W - y_math)` so polygon chirality is never mirrored and labels remain upright.
- **Complete-Set Objective**: Maximizes integer complete sets `n` (`WA = L·W - n·A_set`; partial sets forbidden), exiting early when `n == floor((L·W)/A_set)` or strip length plateaus to win `< 0.01 mm²` execution-time tie-breakers, strictly bounded `<= 115s` (under the `120s` competition limit).
- **Exact IEEE-754 Checker (`ε = 1e-6 mm`, `g = 1.0 mm`)**:
  1. Algebraic `SO(2)` Procrustes rigid-fit (`det(Rot) = +1`, zero reflection, zero scaling — rejecting reflected polygons even for squares/triangles).
  2. Fail-closed sheet bounds `[-1e-6, L + 1e-6] × [-1e-6, W + 1e-6]` on reconstructed vertices $\hat{Q}$ and exact circles.
  3. Exact analytical solid Euclidean clearance `>= 1.0 - 1e-6 mm` across all pairs (`polygon-polygon` including concave hollows & solid interior containment, true analytical `polygon-circle` & `circle-circle` without polygonization), accelerated via flat `EdgeBvh` + bounded uniform grid (`< 5 ms` on 200 × 96-vertex layouts).
  4. 12-decimal numeric JSON output via `serde_json::value::RawValue` (zero scientific notation, `-0.0` normalized to `0.000000000000`), gated by post-JSON-roundtrip `checker::validate_exact` (structurally enforcing **0% invalid rate**).

---

## 2. System Architecture & Anti-Cheat Isolation

```text
├── Cargo.toml                  # Root workspace: [nesting-core, nesting-cli]; EXCLUDES nesting-server
├── crates/
│   ├── nesting-core/           # Pure-Rust geometry, EdgeBvh, SpatialIndex, exact checker & anytime solver
│   ├── nesting-cli/            # Standalone zero-network CLI (solve, check, validate-dataset, bench)
│   └── nesting-server/         # Isolated Cargo.lock Axum 0.7 loopback SSE server (127.0.0.1:3001)
├── web/                        # React 19 + TypeScript + Vite + Tailwind CSS v4 CAD Nesting Studio
├── scripts/
│   ├── fetch-dataset.ps1       # Clones & validates 1,000 official ITHackathon JSON files (gitignored)
│   ├── generate-oss-notices.ps1# SPDX OR/AND third-party license audit -> web/src/generated & docs/
│   └── export-b3-b5-report.ps1 # Reproduces 1,000-file + 50-file Fast5s benchmarks & B3/B5 report
└── docs/
    ├── bench-1000.json         # Compact 243.6 KB scalar results for all 1,000 official files
    ├── benchmark-report.md     # Copy-ready Registration Dossier tables (Sections B3 & B5)
    └── oss-licenses.json       # Verified third-party OSS license inventory (209 packages, 0 violations)
```

**Anti-Cheat Proof**:
- Root `Cargo.toml` sets `exclude = ["crates/nesting-server"]`, so root `Cargo.lock` and `cargo tree -p nesting-cli` contain **zero** network crates (`tokio`, `hyper`, `axum`, `reqwest`, `mio`, `socket2`).
- `nesting-core::solver` accepts `&InputSpec` value structs exclusively — never filenames, paths, or hashes.

---

## 3. Quickstart Build & Run

### Prerequisites
- Rust `1.91+` (`cargo`, `rustc`)
- Node.js `20+` and `pnpm 10+`
- PowerShell `pwsh` (Windows)

### Build Everything & Launch Single-Binary Production Studio

```powershell
# 1. Fetch official 1,000-file training corpus (gitignored under data/ITHackathon)
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/fetch-dataset.ps1

# 2. Build frontend production bundle (web/dist)
Push-Location web
pnpm install
pnpm build
Pop-Location

# 3. Build & launch standalone loopback server (serves API + web/dist on http://127.0.0.1:3001)
cargo build --manifest-path crates/nesting-server/Cargo.toml --release
.\crates\nesting-server\target\release\nesting-server.exe
```

Open **`http://127.0.0.1:3001`** in your browser. For hot-reload frontend development, run `pnpm dev` in `web/` (proxies `/api/*` to `http://127.0.0.1:3001`).

---

## 4. Zero-Network Offline CLI Commands

```powershell
# Validate all 1,000 official dataset files
cargo run --release -p nesting-cli -- validate-dataset --dir data/ITHackathon/train

# Solve a single input JSON (presets: fast=5s, balanced=30s, max=115s; --timeout-ms overrides --preset)
cargo run --release -p nesting-cli -- solve crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json --preset fast -o target/placements.json

# Verify any placements JSON with exact IEEE-754 checker
cargo run --release -p nesting-cli -- check crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json target/placements.json

# Run deterministic batch benchmark (exit code 2 on any invalid placement or > 120s breach)
cargo run --release -p nesting-cli -- bench --dir data/ITHackathon/train --stride 20 --timeout-ms 500 --seed 42 --csv-out target/bench_50.csv --json-out target/bench_50.json
```

---

## 5. Verified Official Benchmark Results (1,000-File `ITHackathon` Corpus)

Full breakdown and Registration Dossier tables are stored in [`docs/benchmark-report.md`](docs/benchmark-report.md) and [`docs/bench-1000.json`](docs/bench-1000.json).

| Suite | Files | Valid Rate | Invalid | Mean Sets (`n`) | Total Sets | Mean Util % | Median Util % | Mean WA (mm²) | p50 | p95 | Max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Full Corpus (`250 ms/file`, `seed=42`)** | 1,000 | **100.00%** (1000/1000) | **0** | 15.06 | 15,065 | **64.27%** | 67.15% | 3,215,721.0 | 226 ms | 240 ms | 1,740 ms |
| **Stratified `Fast5s` (`50 files`, `stride=20`)** | 50 | **100.00%** (50/50) | **0** | 15.18 | 759 | **68.90%** | 68.79% | 2,799,109.2 | 4,981 ms | 4,995 ms | 5,003 ms |

Top instances at `250 ms/file` reach **82.02% utilization** (`set_000707.json`, 33/40 sets, 10 piece types / 22 pcs per set, `0` violations).

---

## 6. 3-Minute Live Demo Script

1. **Auto-Solver & Live Streaming (45s)**: Open `http://127.0.0.1:3001`, pick `set_000295.json` or the built-in trouser + circle fixture, select **Fast 5s**, click **Run Auto-Solver** — watch real-time SSE layout updates, complete-set count `n / n_max`, and `IEEE-754 Verified ✓`.
2. **Exact Vector Checker & Interactive HITL CAD Editor (60s)**: Click any piece to drag it within `< 1.0 mm` of a neighbor — the Rust `EdgeBvh` checker immediately draws the high-contrast red witness line + `0.xxx mm` gap pill. Drag back to valid clearance, rotate continuously `0°..360°` CCW via the centroid handle (`Shift` snaps `15°`), press **`L`** to lock key pieces, and click **"Solve / Compact Remaining"** to re-pack unlocked pieces around your locked layout.
3. **1,000-File Analytics & Responsible AI Drawer (45s)**: Switch to **1000-File Benchmark** to inspect the pre-loaded 1,000-file SVG utilization histogram & scatter plot (click **Open in CAD** on any row), then open **Responsible AI & OSS** in the header to view the live Điều 10.3 human-override audit log, Điều 11 zero-PII proof, Điều 15 rubric map, and Điều 22 searchable OSS attribution table.

---

## 7. Final Round Extensibility (Điều 9)

The engine is designed for live Final Round requirement extensions without architectural rewrites:
- **Fabric Defect / Forbidden Zones**: `SpatialIndex::insert_static_obstacle` seeds arbitrary forbidden polygon/circle obstacles directly into broad-phase and `EdgeBvh` collision checks.
- **Per-Piece Grainline Angle Restrictions**: `PiecePreprocess::candidate_angles: Vec<(f64, f64)>` constrains both discrete orientation sampling and continuous `(dx, dy, dθ)` compaction to allowed angular windows (e.g., `[(0, 0), (π, π)]`), proven by `test_locked_obstacle_and_restricted_angle_seam`.

---

## 8. Responsible AI & Compliance (Điều 10.3, 11, 15, 22)

- **Điều 10.3 (AI Transparency & HITL)**: Every layout displays provenance (`AI Auto-Nested`, `Human-Guided HITL`, or `External Import`), logs every manual override and compaction event, and gates exports through the exact IEEE-754 checker.
- **Điều 11 (Zero-PII & Localhost Privacy)**: 100% offline/loopback (`127.0.0.1`), zero external trackers/CDNs, DNS-rebinding `Host` allowlist, strict CORS, and `X-Nesting-Studio: 1` CSRF protection.
- **Điều 22 (OSS Licensing)**: Regenerate and audit all third-party Rust & npm dependencies via `scripts/generate-oss-notices.ps1` (`209` packages verified: `91` Cargo runtime, `4` npm runtime, `114` build-tool devDependencies including `2` documented dev-only `MPL-2.0` Tailwind/lightningcss build packages; **0** strong-copyleft or runtime-copyleft violations).
