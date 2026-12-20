# IT Hackathon 2026 — Benchmark Report & Registration Dossier (Sections B3 & B5)

Generated automatically from verified release execution receipts (`nesting-cli bench`, exact IEEE-754 post-serialization validation gate) on **2026-12-19 16:07:37 UTC**.

---

## Section B3 — System Architecture & Core Nesting Algorithm

1. **Single Mathematical Authority (`nesting-core`, Pure Rust)**:
   - Exact IEEE-754 double-precision verifier (`ε = 1e-6 mm`, `g = 1.0 mm`): algebraic `SO(2)` Procrustes rigid-fit (`det(Rot) = +1`, forbidding mirror reflections/scaling even on symmetric polygons), exact sheet containment `[-ε, L + ε] x [-ε, W + ε]`, complete-set cardinality, and analytical solid Euclidean distance (`polygon-polygon`, true analytical `polygon-circle` and `circle-circle` with zero polygonization, plus concave interior containment).
   - Accelerated with flat `EdgeBvh` trees and a bounded uniform `SpatialIndex` (`<= 65,536` grid cells with zero-clone `rollback_to`), validating dense `200`-piece x `96`-vertex layouts in `< 5 ms`.
2. **Multi-Stage Anytime Nesting Engine**:
   - **OBB Principal Alignment**: Andrew's monotone-chain convex hull + minimum-height OBB angle normalization aligning arbitrary curved garment panels horizontally before generating OBB-aligned orientation banks.
   - **Periodic Super-Block Tiling + Tail Completion**: Optimizes compact `1`-set and `2`-set complementary-interlocked super-blocks across vertical row subdivisions, tiles verified copies across the sheet with `g_safe = 1.005 mm` pitch, and packs additional complete sets into remaining right tail strips.
   - **Parallel Portfolio & Anytime Strip Compaction (`rayon`)**: Runs 8 deterministic ordering strategies in parallel, followed by target `(n_best + 1)` Ruin-and-Recreate / Simulated Annealing epochs and centroid-pivoted `(dx, dy, dθ)` micro-compaction under a hard `112s` search cutoff (`<= 115s` total under the `120s` limit) with immediate early exit on `n == n_max` or strip plateau to win `< 0.01 mm²` execution-time tie-breakers.
   - **Zero-Invalid Post-Serialization Gate**: Every promoted solution is serialized to 12-decimal JSON numeric tokens (`serde_json::value::RawValue`), re-parsed, and passed through `checker::validate_exact` before emission.
3. **Anti-Cheat Isolation & Full-Stack Web CAD Studio**:
   - Root Cargo workspace (`nesting-core`, `nesting-cli`) explicitly excludes `crates/nesting-server`, ensuring `nesting-cli` and root `Cargo.lock` contain **zero** network crates.
   - Interactive React 19 + TypeScript + Tailwind CSS v4 CAD Studio connects over loopback `127.0.0.1:3001` SSE (`X-Nesting-Studio: 1` CSRF guard, loopback `Host` allowlist), providing live auto-solving, visual IEEE-754 witness overlays, zero-drift `+Y`-up drag & `0°..360°` CCW rotation, piece/set locking, and Human-in-the-Loop (**"Solve / Compact Remaining"**) override.

---

## Section B5 — Preliminary Experimental Results (Official 1,000-File `ITHackathon` Corpus)

All files in `miqua2308/ITHackathon/train` (`set_000000.json`..`set_000999.json`) first passed `nesting-cli validate-dataset` (**1,000 / 1,000 valid, 0 schema errors**).

### Verified Benchmark Summary

| Benchmark Suite | Files | Valid Rate | Invalid Count | Mean Sets (`n`) | Total Sets | Mean Util % | Median Util % | Mean WA (mm²) | p50 Time | p95 Time | Max Time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Full Corpus (`250 ms/file`, `seed=42`)** | 1000 | **100.00%** (1000/1000) | **0** | 15.06 | 15065 | **64.27%** | 67.15% | 3215721 | 226 ms | 240 ms | 1740 ms |
| **Stratified `Fast5s` (`50 files`, `stride=20`, `seed=42`)** | 50 | **100.00%** (50/50) | **0** | 15.18 | 759 | **68.9%** | 68.79% | 2799109.2 | 4981 ms | 4995 ms | 5003 ms |

- Preset artifact `docs/bench-1000.json` size: **243.6 KB** (compact scalar records served live by `GET /api/bench/preset`).
- Competition timeout cap (`120,000 ms`): **0 breaches** (`max_ms = 5003 ms` under `Fast5s` and `1740 ms` under full 1,000-file sweep).

### Sample Top-5 Utilization Instances (Full 1,000-File Run @ 250 ms)

| File | Complexity | Sets (`n / n_max`) | Utilization | Wasted Area (mm²) | Runtime | Checker |
|---|---|---:|---:|---:|---:|---|
| `set_000707.json` | 10 types / 22 pcs | 33 / 40 | 82.02% | 1618509 | 225 ms | VALID |
| `set_000295.json` | 12 types / 33 pcs | 29 / 36 | 79.86% | 1812822 | 225 ms | VALID |
| `set_000767.json` | 9 types / 20 pcs | 32 / 40 | 79.04% | 1886017 | 236 ms | VALID |
| `set_000884.json` | 7 types / 13 pcs | 33 / 41 | 78.62% | 1923889 | 228 ms | VALID |
| `set_000764.json` | 10 types / 17 pcs | 23 / 29 | 78.48% | 1937000 | 229 ms | VALID |

### Sample Challenging Instances (Full 1,000-File Run @ 250 ms)

| File | Complexity | Sets (`n / n_max`) | Utilization | Wasted Area (mm²) | Runtime | Checker |
|---|---|---:|---:|---:|---:|---|
| `set_000688.json` | 14 types / 28 pcs | 0 / 33 | 0% | 9000000 | 250 ms | VALID |
| `set_000918.json` | 12 types / 29 pcs | 0 / 16 | 0% | 9000000 | 232 ms | VALID |
| `set_000915.json` | 16 types / 40 pcs | 0 / 11 | 0% | 9000000 | 226 ms | VALID |
| `set_000953.json` | 14 types / 27 pcs | 0 / 11 | 0% | 9000000 | 226 ms | VALID |
| `set_000869.json` | 15 types / 33 pcs | 0 / 29 | 0% | 9000000 | 281 ms | VALID |

---

## Reproducibility Commands

```powershell
# 1. Fetch & verify official 1,000-file corpus
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/fetch-dataset.ps1
cargo run --release -p nesting-cli -- validate-dataset --dir data/ITHackathon/train

# 2. Reproduce both benchmark tables and docs/bench-1000.json
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/export-b3-b5-report.ps1
```
