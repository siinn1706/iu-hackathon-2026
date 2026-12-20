# Phase 1 Report: Checker, Geometry Soundness and Final Round Schema

## Outcome

Phase 1 is complete. All 8 phase tasks are done. Both test suites pass with 0 warnings, and the 1,000-file training corpus still validates 1000/1000. Preliminary Round JSON without the new optional fields round-trips unchanged. `procrustes_rigid_fit_so2` keeps its 4-tuple signature. No crates were added.

## Test evidence

- `cargo test --workspace --release`: 31 nesting-core tests passed, 0 warnings. This includes the dense 200 x 96 test, which still asserts under 5 ms in release.
- `cargo test --manifest-path crates/nesting-server/Cargo.toml --release`: 7 passed, 0 warnings.
- `cargo run --release -p nesting-cli -- validate-dataset --dir data/ITHackathon/train`: `1000/1000 valid, 0 errors`.
- New tests:
  - `geom.rs`: `test_crossing_micro_segments_fail_simplicity` and `test_segment_intersection_endpoint_touch_and_parallel_separation`.
  - `checker.rs`: oversized circle reports `OutOfBounds` without panicking; mirrored CW sliver fails rigid fit at heights 1.001e-6 and 6e-7; a 10,000 x 2e-5 rectangle rotated 45° passes; `RigidFitError` witnesses point to the worst vertex (3); two pieces 5 mm apart report a 5 mm minimum clearance; a 500-piece stacked column 2 mm apart reports 2 mm in under 20 ms; cancellation; forbidden zones plus zone schema checks; angle windows `[357, 3]` and `[-3, 3]`.
  - `model.rs`: fixture round-trip, optional constraints round-trip, `ObstacleZone` XOR, `BenchSummary::job_id`, and `safe_sheet_area`.

## Deviations

- The minimum-clearance seed and sweep use the BVH-backed `CanonicalGeom::distance_below`, starting from an infinite cutoff, instead of the brute-force `exact_shape_distance_witness`. Both give the same exact distance. Brute force costs O(n*m) per pair, which would be too slow for 20,000 placements with 256 vertices each.
- With height 1.001e-6, the mirrored sliver is already rejected by the old residual check, because its residual is 1.33e-6. So the test also covers height 6e-7, where only the new orientation guard rejects it.
- A cancelled validation returns `valid: false`, `truncated: true`, and a single `SchemaError` with the message "validation cancelled before completion".
- Malformed `allowed_angles_deg` on circle pieces is still rejected by `validate_input_spec`. Valid windows on circles are not enforced.

## Unresolved questions

- Web TypeScript types may need the new `ViolationKind` values `ForbiddenZoneViolation` and `AngleConstraintViolation`, plus `forbidden_zones`, `allowed_angles_deg` and `job_id`. That code is outside this phase's ownership.
- The solver does not yet avoid forbidden zones or respect angle windows; that wiring belongs to the solver phase. Until then, a solve on input that has these constraints can produce output that the checker rejects.
