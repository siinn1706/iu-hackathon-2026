---
phase: 1
title: "Checker, Geometry Soundness & Điều 9 Schema"
status: completed
priority: P1
effort: "2.5h"
dependencies: []
---

# Phase 1: Checker, Geometry Soundness & Điều 9 Schema

## Goal

Eliminate the unconditional oversized-circle `f64::clamp` panic, close the mirror-reflected CW sliver and micro-segment precision loopholes, emit exact `worst_idx` rigid-fit witnesses and sub-quadratic `>= 1.05 mm` minimum clearance telemetry, add optional `BenchSummary::job_id`, and expose backward-compatible optional Final Round (Điều 9) `forbidden_zones` and `allowed_angles_deg` fields on `InputSpec` / `PieceDef` as the sole validated constraint carrier.

## Context & Audit Coverage

<!-- Updated: Red Team Review - Single InputSpec constraint carrier, drop det(H) cancellation, exact 44 struct literals & line map, BenchSummary::job_id, and cancellable sub-quadratic min_clearance_mm -->
- Addresses verified `--ultra` review findings `U-A1`, `U-A2` (Rust), `U-A6`, `U-A17`, `U-A18`, and `U-B8` (model & checker).
- Preserves public `procrustes_rigid_fit_so2` 4-tuple return signature (`(Vec<[f64; 2]>, f64, [f64; 2], f64)`) and 100% Preliminary Round JSON schema compatibility when optional fields are omitted.
- **Single Constraint Carrier (Red-Team Verified)**: `InputSpec::forbidden_zones` and `PieceDef::allowed_angles_deg` are the ONLY authoritative Điều 9 constraint fields (no duplicate `SolverConfig` overrides), guaranteeing identical validation across CLI, `POST /api/solve`, `validate_locked_placements`, `verify_candidate_roundtrip`, and `POST /api/validate`.

## Files to Create / Modify

- Modify: `crates/nesting-core/src/model.rs` — Add `ObstacleZone` (`Polygon { vertices }` | `Circle { center, radius }`), optional `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub forbidden_zones: Vec<ObstacleZone>` on `InputSpec` (`#[derive(Default)]`), optional `#[serde(default, skip_serializing_if = "Option::is_none")] pub allowed_angles_deg: Option<Vec<[f64; 2]>>` on `PieceDef` (`RawPieceDef` lines `38-60` + dynamic map length `Some(3 + usize::from(self.allowed_angles_deg.is_some()))` in `PieceDef::serialize` at line `79`), optional `#[serde(default, skip_serializing_if = "Option::is_none")] pub job_id: Option<u64>` on `BenchSummary` (`lines 369-384`), `pub fn safe_sheet_area(l: f64, w: f64) -> f64` shared finite guard, and `ForbiddenZoneViolation` / `AngleConstraintViolation` variants on `ViolationKind` (`lines 228-235`).
- Modify: `crates/nesting-core/src/geom.rs` — Fix dimensionless `scale > 1e-30 && rxs.abs() > 1e-12 * scale` and strict `(0.0..=1.0)` interior parameter checks in `segments_intersect_witness` (`lines 205-244`).
- Modify: `crates/nesting-core/src/checker.rs` — Fix `f64::clamp` oversized-circle panic (`lines 542-545`); add `procrustes_rigid_fit_so2_with_witness` enforcing `signed_area(q) > 0.0` (without cancellation-prone `det(H) > 0.0`) + returning `worst_idx` (`lines 91-147, 417-444`); add `validate_exact_cancellable` / `validate_locked_cancellable` accepting `Option<&AtomicBool>` plus sub-quadratic 2D-pruned `min_clearance_mm` fallback in pairwise clearance loop (`lines 672-769`); validate `forbidden_zones` & `allowed_angles_deg` (normalized to canonical `(start_rad, arc_len_rad)` with wrap-around support and `ANGLE_EPS_RAD = 1e-5`) in `validate_input_spec` and `validate_internal`; update all 16 struct literals (`InputSpec` at `819, 857, 891, 942, 1009, 1113, 1200` + `PieceDef` at `822, 860, 894, 946, 953, 1013, 1018, 1116, 1203`).
- Modify: `crates/nesting-core/src/solver.rs` — Update all 12 `InputSpec` / `PieceDef` test struct literals (`1963, 1966, 2032, 2036, 2043, 2129, 2132, 2195, 2199, 2206, 2241, 2244`) setting `forbidden_zones: Vec::new()` and `allowed_angles_deg: None` explicitly (do NOT implement `Default` on `PieceShape`).
- Modify: `crates/nesting-server/src/routes.rs` — Update 3 test struct literals (`InputSpec` at `676`, `PieceDef` at `680, 687`) so the isolated server crate compiles cleanly.

## Tasks & Steps

- [x] Extend `crates/nesting-core/src/model.rs`:
  - Add `ObstacleZone` enforcing XOR between `vertices: Vec<[f64; 2]>` and `center: [f64; 2] + radius: f64`.
  - Add `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub forbidden_zones: Vec<ObstacleZone>` to `InputSpec` (`#[derive(Default)]`) and `#[serde(default, skip_serializing_if = "Option::is_none")] pub allowed_angles_deg: Option<Vec<[f64; 2]>>` to `PieceDef` (updating `RawPieceDef` deserialization at lines `52, 57` and dynamic `serialize_map(Some(3 + usize::from(self.allowed_angles_deg.is_some())))` at line `79`).
  - Add `#[serde(default, skip_serializing_if = "Option::is_none")] pub job_id: Option<u64>` to `BenchSummary` (`lines 369-384`), a shared `pub fn safe_sheet_area(l: f64, w: f64) -> f64`, and `ForbiddenZoneViolation` / `AngleConstraintViolation` on `ViolationKind`.
- [x] Update all `31` `InputSpec` / `PieceDef` struct literals across `checker.rs` (`16` sites), `solver.rs` (`12` sites), and `crates/nesting-server/src/routes.rs` (`3` sites), explicitly passing `allowed_angles_deg: None` on `PieceDef` literals (never adding a bogus `Default` on `PieceShape`).
- [x] Fix `crates/nesting-core/src/geom.rs` `segments_intersect_witness` (`lines 205-244`): replace `scale.max(1.0)` with `scale > 1e-30 && rxs.abs() > 1e-12 * scale`, restrict interior parameter check to `(0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)`, and keep the four Euclidean `point_on_segment(..., 1e-12)` endpoint checks.
- [x] Fix `crates/nesting-core/src/checker.rs` oversized-circle clamp panic (`lines 542-545`) via `clamp_circle_axis(c, r, dim) = if 2.0 * r <= dim { c.clamp(r, dim - r) } else { 0.5 * dim }`.
- [x] Add `pub fn procrustes_rigid_fit_so2_with_witness` in `checker.rs` (`lines 91-147`) enforcing `signed_area(q) > 0.0` (never cancellation-prone `det(H) > 0.0`) and returning `worst_idx` (with `procrustes_rigid_fit_so2` delegating to preserve its 4-tuple signature); update `validate_internal` (`lines 417-444`) to emit `witness_a = q_verts.get(worst_idx).copied()` and `witness_b = q_hat.get(worst_idx).copied()`.
- [x] Add cancellable entrypoints (`validate_exact_cancellable`, `validate_locked_cancellable` taking `Option<&AtomicBool>`) and a sub-quadratic `min_clearance_mm` fallback in `validate_internal` (`lines 672-769`) when `min_clearance.is_none() && items.len() >= 2`:
  - Seed `best_d` AND initialize `min_clearance = Some(seed_d)` from the exact `exact_shape_distance_witness` of adjacent pairs in BOTH X-sorted and Y-sorted orders (`O(N log N)`).
  - Sweep along the wider spread axis (`X` vs `Y`), pruning inner pairs whenever `dx >= best_d || dy >= best_d`, polling `cancel` every `4,096` pairs, and tightening `(best_d, min_clearance)` via `CanonicalGeom::distance_below(&other, best_d)`.
- [x] Enforce optional `forbidden_zones` and `allowed_angles_deg` inside `validate_input_spec` and `validate_internal`:
  - `forbidden_zones.len() <= 64`: polygons pass `is_simple_polygon`; circles enforce finite `|center[0]|, |center[1]| <= MAX_COORD_ABS` and finite `0.0 < radius <= MAX_RADIUS`; every placed piece must satisfy `>= 1.0 - EPS` solid clearance from every forbidden zone (`ForbiddenZoneViolation`).
  - `allowed_angles_deg`: `1..=16` finite `[lo_deg, hi_deg]` windows with `lo_deg, hi_deg ∈ [-360.0, 720.0]`, normalizing wrap-around (`if hi < lo { hi + 360.0 }`, verifying `0.0 <= span <= 360.0`) into canonical `(start_rad, arc_len_rad)` (ignored for `PieceShape::Circle`); verify reconstructed Procrustes `theta` falls within any normalized window with modular tolerance `ANGLE_EPS_RAD = 1e-5` (`AngleConstraintViolation`).
- [x] Write unit tests in `crates/nesting-core/src/geom.rs` and `checker.rs` covering: oversized circle `L=500, W=80, r=50` returns `OutOfBounds` without panicking; mirror-reflected thin CW triangle (`signed_area < 0`, height `1.001e-6 mm`) fails rigid-fit while valid `10,000 × 2e-5 mm` rotated `45°` identity polygon PASSES; `8e-7 mm` crossing micro-segments fail `is_simple_polygon`; `RigidFitError` on vertex `3` points `witness_a/b` to vertex `3`; valid 2-piece layout spaced `5.0 mm` apart AND vertically stacked `500`-piece column spaced `2.0 mm` apart report exact `min_clearance_mm` fast; and `forbidden_zones` + wrapped `[357.0, 3.0]` / `[-3.0, 3.0]` `allowed_angles_deg` validation.

## Verification

```powershell
cargo test --workspace --release
cargo test --manifest-path crates/nesting-server/Cargo.toml --release
```

**Expected Pass Criteria**:
- Both root workspace (`nesting-core` + `nesting-cli`) and isolated `nesting-server` compile with `0` warnings and pass 100% of existing + new unit tests.
- Dense `200 × 96` release validation test remains `< 5 ms`.
- Preliminary Round JSON fixtures without `forbidden_zones` / `allowed_angles_deg` deserialize and serialize identically.

## Risk Assessment & Rollback

- **Risk**: `signed_area(q) > 0.0` could reject an invalid degenerate polygon if any training input were CW. **Mitigation**: All 1,000 official `ITHackathon` polygons already pass `is_simple_polygon` (`signed_area > 1e-6`); run `nesting-cli validate-dataset` after Phase 1 to verify `1000/1000 valid`.
- **Rollback**: Revert changes to `model.rs`, `geom.rs`, `checker.rs`, `solver.rs`, and `routes.rs` test literals.
