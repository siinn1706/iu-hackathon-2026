# IT Hackathon 2026 — Benchmark Report & Registration Dossier (Sections B3 & B5)

Generated automatically from verified release execution receipts (`nesting-cli bench`, exact IEEE-754 post-serialization validation gate) on **2026-12-20 07:15:07 UTC**.

---

## Section B3 — System Architecture & Core Nesting Algorithm

1. **Single Mathematical Authority (`nesting-core`, Pure Rust)**:
   - Exact IEEE-754 double-precision verifier (`ε = 1e-6 mm`, `g = 1.0 mm`): algebraic `SO(2)` Procrustes rigid-fit (`det(Rot) = +1`, forbidding mirror reflections/scaling even on symmetric polygons), exact sheet containment `[-ε, L + ε] x [-ε, W + ε]`, complete-set cardinality, and analytical solid Euclidean distance (`polygon-polygon`, true analytical `polygon-circle` and `circle-circle` with zero polygonization, plus concave interior containment).
   - Accelerated with flat `EdgeBvh` trees and a bounded uniform `SpatialIndex` (`<= 65,536` grid cells with zero-clone `rollback_to`), validating dense `200`-piece x `96`-vertex layouts in `< 5 ms`.
2. **Multi-Stage Anytime Nesting Engine**:
   - **OBB Principal Alignment**: Andrew's monotone-chain convex hull + minimum-height OBB angle normalization aligning arbitrary curved garment panels horizontally before generating OBB-aligned orientation banks.
   - **Phase-0 Guaranteed Seed**: Immediately after preprocessing, a single-thread sequential pack of one complete set (widening to four poses on narrow `L < W` sheets) is replicated across the empty sheet and held in memory as a guaranteed fallback, so even the shortest budget never returns an empty layout on a feasible instance.
   - **Y-Band Contact Slicing**: Leftward slides query only the spatial-grid rows overlapping the moving piece's vertical band and bracket contact using exact clipped polygon spans and circle chords (`x_span_in_y_band`), emitting anchors on both sides of each obstacle instead of whole-shape bounding boxes.
   - **Periodic Super-Block Tiling + L-Shaped Completion**: Optimizes compact `1`-set and `2`-set complementary-interlocked (`θ`, `θ + π`) super-blocks across vertical row subdivisions, compacts them inside each sub-band, tiles verified copies across the sheet with `g_safe = 1.005 mm` pitch, seals the filled interior grid as static obstacles, and packs additional complete sets into both the top horizontal band above the tiled grid and the right tail strip.
   - **Parallel Portfolio & Anytime Strip Compaction (`rayon`)**: Runs deterministic ordering strategies in parallel (falling back to sequential strategies on very short budgets), followed by target `(n_best + 1)` Ruin-and-Recreate / stateful Simulated Annealing epochs and centroid-pivoted `(dx, dy, dθ)` micro-compaction under a hard `110s` search cutoff (well inside the `120s` limit) with immediate early exit on `n == n_max` or strip plateau to win `< 0.01 mm²` execution-time tie-breakers.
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
| **Full Corpus (`250 ms/file`, `seed=42`)** | 1000 | **100.00%** (1000/1000) | **0** | 16.4 | 16405 | **70.55%** | 70.38% | 2650612.3 | 192 ms | 205 ms | 247 ms |
| **Stratified `Fast5s` (`50 files`, `stride=20`, `seed=42`)** | 50 | **100.00%** (50/50) | **0** | 15.84 | 792 | **72.03%** | 71.63% | 2517084.6 | 2438 ms | 3625 ms | 4426 ms |

- Preset artifact `docs/bench-1000.json` size: **244.6 KB** (compact scalar records served live by `GET /api/bench/preset`).
- Competition timeout cap (`120,000 ms`): **0 breaches** (`max_ms = 4426 ms` under `Fast5s` and `247 ms` under full 1,000-file sweep).

### Sample Top-5 Utilization Instances (Full 1,000-File Run @ 250 ms)

| File | Complexity | Sets (`n / n_max`) | Utilization | Wasted Area (mm²) | Runtime | Checker |
|---|---|---:|---:|---:|---:|---|
| `set_000957.json` | 15 types / 35 pcs | 28 / 33 | 84.81% | 1366687 | 162 ms | VALID |
| `set_000895.json` | 13 types / 26 pcs | 36 / 42 | 84.2% | 1422037 | 164 ms | VALID |
| `set_000409.json` | 10 types / 25 pcs | 37 / 44 | 83.42% | 1491918 | 176 ms | VALID |
| `set_000295.json` | 12 types / 33 pcs | 30 / 36 | 82.61% | 1564988 | 180 ms | VALID |
| `set_000707.json` | 10 types / 22 pcs | 33 / 40 | 82.02% | 1618509 | 191 ms | VALID |

### Sample Challenging Instances (Full 1,000-File Run @ 250 ms)

| File | Complexity | Sets (`n / n_max`) | Utilization | Wasted Area (mm²) | Runtime | Checker |
|---|---|---:|---:|---:|---:|---|
| `set_000499.json` | 15 types / 30 pcs | 5 / 8 | 59.2% | 3671779 | 204 ms | VALID |
| `set_000083.json` | 15 types / 40 pcs | 6 / 10 | 58.97% | 3692746 | 205 ms | VALID |
| `set_000612.json` | 11 types / 26 pcs | 7 / 11 | 58.64% | 3722360 | 206 ms | VALID |
| `set_000685.json` | 12 types / 27 pcs | 6 / 10 | 58.04% | 3776379 | 207 ms | VALID |
| `set_000536.json` | 15 types / 37 pcs | 4 / 6 | 57.37% | 3836425 | 202 ms | VALID |

---

## Reproducibility Commands

```powershell
# 1. Fetch & verify official 1,000-file corpus
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/fetch-dataset.ps1
cargo run --release -p nesting-cli -- validate-dataset --dir data/ITHackathon/train

# 2. Reproduce both benchmark tables and docs/bench-1000.json
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/export-b3-b5-report.ps1
```
