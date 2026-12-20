use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::geom::{
    circle_circle_distance_witness, is_simple_polygon, polygon_centroid_vertices, signed_area,
    Aabb, EdgeBvh,
};
use crate::model::{
    safe_sheet_area, InputSpec, ObstacleZone, OutputSpec, PieceDef, PieceShape, Placement,
    PlacementShape, ValidationReport, Violation, ViolationKind, MAX_ANGLE_WINDOWS,
    MAX_COORD_ABS, MAX_FORBIDDEN_ZONES, MAX_PIECE_TYPES, MAX_RADIUS, MAX_SHEET_DIM,
    MAX_TOTAL_QTY,
};

pub const EPS: f64 = 1e-6;
pub const MIN_GAP: f64 = 1.0;
pub const MAX_PLACEMENTS: usize = 20_000;
pub const MAX_VIOLATIONS: usize = 256;
/// Modular tolerance (radians) when matching a reconstructed rotation to a grainline window.
pub const ANGLE_EPS_RAD: f64 = 1e-5;
pub const MIN_ANGLE_DEG: f64 = -360.0;
pub const MAX_ANGLE_DEG: f64 = 720.0;
/// Pairs examined between cancellation polls in the clearance passes.
const CANCEL_POLL_PAIRS: usize = 4_096;

pub fn validate_input_spec(input: &InputSpec) -> Result<f64, String> {
    if !input.l.is_finite()
        || !input.w.is_finite()
        || input.l < 1.0
        || input.w < 1.0
        || input.l > MAX_SHEET_DIM
        || input.w > MAX_SHEET_DIM
        || input.l.fract() != 0.0
        || input.w.fract() != 0.0
    {
        return Err(format!(
            "sheet dimensions L={}, W={} must be integers in [1, {}]",
            input.l, input.w, MAX_SHEET_DIM as u64
        ));
    }
    if input.pieces.is_empty() || input.pieces.len() > MAX_PIECE_TYPES {
        return Err(format!(
            "piece type count {} out of allowed range [1, {MAX_PIECE_TYPES}]",
            input.pieces.len()
        ));
    }

    let mut seen_ids = HashSet::with_capacity(input.pieces.len());
    let mut total_qty: u32 = 0;
    let mut set_area = 0.0;

    for piece in &input.pieces {
        if piece.id.trim().is_empty() {
            return Err("piece id must be non-empty".to_string());
        }
        if !seen_ids.insert(piece.id.as_str()) {
            return Err(format!("duplicate piece id '{}'", piece.id));
        }
        if piece.quantity == 0 {
            return Err(format!("piece '{}' quantity must be >= 1", piece.id));
        }
        if let Some(windows) = &piece.allowed_angles_deg {
            normalize_angle_windows(windows).map_err(|e| format!("piece '{}' {e}", piece.id))?;
        }
        total_qty = total_qty.saturating_add(piece.quantity);
        if total_qty > MAX_TOTAL_QTY {
            return Err(format!(
                "total piece quantity per set ({total_qty}) exceeds maximum {MAX_TOTAL_QTY}"
            ));
        }

        let area = match &piece.shape {
            PieceShape::Polygon { vertices } => {
                is_simple_polygon(vertices)
                    .map_err(|e| format!("piece '{}' invalid polygon: {e}", piece.id))?;
                signed_area(vertices)
            }
            PieceShape::Circle { radius } => {
                if !radius.is_finite()
                    || *radius < 1.0
                    || *radius > MAX_RADIUS
                    || radius.fract() != 0.0
                {
                    return Err(format!(
                        "piece '{}' circle radius {} must be an integer in [1, {}]",
                        piece.id, *radius, MAX_RADIUS as u64
                    ));
                }
                PI * radius * radius
            }
        };
        set_area += (piece.quantity as f64) * area;
    }

    if !(set_area.is_finite() && set_area > 0.0) {
        return Err("computed set area must be positive and finite".to_string());
    }

    if input.forbidden_zones.len() > MAX_FORBIDDEN_ZONES {
        return Err(format!(
            "forbidden zone count {} exceeds maximum {MAX_FORBIDDEN_ZONES}",
            input.forbidden_zones.len()
        ));
    }
    for (idx, zone) in input.forbidden_zones.iter().enumerate() {
        validate_forbidden_zone(idx, zone)?;
    }
    Ok(set_area)
}

/// Exact `SO(2)` rigid fit of a placed polygon `q` onto its definition `p`.
#[derive(Debug, Clone)]
pub struct RigidFit {
    /// Definition vertices mapped by the best-fit rotation + translation.
    pub q_hat: Vec<[f64; 2]>,
    /// Largest per-vertex distance between `q` and `q_hat`.
    pub max_residual: f64,
    /// Vertex centroid of `q`.
    pub centroid: [f64; 2],
    /// Best-fit CCW rotation angle in radians, in `[-PI, PI]`.
    pub theta: f64,
    /// Index of the vertex attaining `max_residual`.
    pub worst_idx: usize,
}

/// Rigid fit that also reports the worst-residual vertex. Rejects placements whose
/// signed area is not strictly positive, since a proper rotation preserves the CCW
/// orientation of a valid definition polygon (mirror images and collapsed slivers fail).
pub fn procrustes_rigid_fit_so2_with_witness(
    p: &[[f64; 2]],
    q: &[[f64; 2]],
) -> Result<RigidFit, String> {
    if p.len() != q.len() || p.len() < 3 {
        return Err(format!(
            "vertex count mismatch: expected {}, got {}",
            p.len(),
            q.len()
        ));
    }
    for &[x, y] in q {
        if !x.is_finite() || !y.is_finite() {
            return Err("non-finite vertex coordinate in placement".to_string());
        }
    }
    let q_area = signed_area(q);
    if !(q_area > 0.0) {
        return Err(format!(
            "reflected or degenerate placement polygon (signed area {q_area:.9} <= 0)"
        ));
    }

    let p_bar = polygon_centroid_vertices(p);
    let q_bar = polygon_centroid_vertices(q);

    let mut c = 0.0;
    let mut s = 0.0;
    for i in 0..p.len() {
        let px = p[i][0] - p_bar[0];
        let py = p[i][1] - p_bar[1];
        let qx = q[i][0] - q_bar[0];
        let qy = q[i][1] - q_bar[1];
        c += px * qx + py * qy;
        s += px * qy - py * qx;
    }

    let r = c.hypot(s);
    if !r.is_finite() || r <= 1e-15 {
        return Err("degenerate or reflected polygon rigid fit (R <= 1e-15)".to_string());
    }

    let cos_t = c / r;
    let sin_t = s / r;
    let theta = s.atan2(c);

    let mut q_hat = Vec::with_capacity(p.len());
    let mut max_residual = 0.0_f64;
    let mut worst_idx = 0usize;
    for i in 0..p.len() {
        let px = p[i][0] - p_bar[0];
        let py = p[i][1] - p_bar[1];
        let rx = q_bar[0] + cos_t * px - sin_t * py;
        let ry = q_bar[1] + sin_t * px + cos_t * py;
        q_hat.push([rx, ry]);
        let err = (q[i][0] - rx).hypot(q[i][1] - ry);
        if !err.is_finite() || err > max_residual {
            max_residual = err;
            worst_idx = i;
        }
    }

    Ok(RigidFit {
        q_hat,
        max_residual,
        centroid: q_bar,
        theta,
        worst_idx,
    })
}

/// Returns `(q_hat, max_residual, centroid, theta)`; see [`procrustes_rigid_fit_so2_with_witness`].
pub fn procrustes_rigid_fit_so2(
    p: &[[f64; 2]],
    q: &[[f64; 2]],
) -> Result<(Vec<[f64; 2]>, f64, [f64; 2], f64), String> {
    procrustes_rigid_fit_so2_with_witness(p, q)
        .map(|fit| (fit.q_hat, fit.max_residual, fit.centroid, fit.theta))
}

/// Normalizes `[lo_deg, hi_deg]` grainline windows into canonical
/// `(start_rad in [0, 2PI), arc_len_rad in [0, 2PI])` arcs. A window with `hi < lo`
/// wraps through 0° (e.g. `[357, 3]` is the 6° arc centred on 0°).
pub fn normalize_angle_windows(windows: &[[f64; 2]]) -> Result<Vec<(f64, f64)>, String> {
    if windows.is_empty() || windows.len() > MAX_ANGLE_WINDOWS {
        return Err(format!(
            "allowed_angles_deg must contain 1..={MAX_ANGLE_WINDOWS} windows (got {})",
            windows.len()
        ));
    }
    let mut out = Vec::with_capacity(windows.len());
    for (k, &[lo, hi]) in windows.iter().enumerate() {
        if !lo.is_finite()
            || !hi.is_finite()
            || !(MIN_ANGLE_DEG..=MAX_ANGLE_DEG).contains(&lo)
            || !(MIN_ANGLE_DEG..=MAX_ANGLE_DEG).contains(&hi)
        {
            return Err(format!(
                "allowed_angles_deg window #{k} [{lo}, {hi}] must be finite degrees in [{MIN_ANGLE_DEG}, {MAX_ANGLE_DEG}]"
            ));
        }
        let hi_unwrapped = if hi < lo { hi + 360.0 } else { hi };
        let span = hi_unwrapped - lo;
        if !(0.0..=360.0).contains(&span) {
            return Err(format!(
                "allowed_angles_deg window #{k} [{lo}, {hi}] spans {span} degrees (must be within [0, 360])"
            ));
        }
        out.push((lo.rem_euclid(360.0).to_radians(), span.to_radians()));
    }
    Ok(out)
}

/// Whether rotation `theta_rad` lies in any canonical window, with modular tolerance
/// [`ANGLE_EPS_RAD`] on both window ends.
pub fn angle_in_windows(theta_rad: f64, windows: &[(f64, f64)]) -> bool {
    if !theta_rad.is_finite() {
        return false;
    }
    let tau = 2.0 * PI;
    windows.iter().any(|&(start, arc)| {
        if arc >= tau - ANGLE_EPS_RAD {
            return true;
        }
        let offset = (theta_rad - start).rem_euclid(tau);
        offset <= arc + ANGLE_EPS_RAD || offset >= tau - ANGLE_EPS_RAD
    })
}

/// Validates a forbidden zone's geometry (shape bounds only; placement clearance is
/// checked during layout validation).
fn validate_forbidden_zone(idx: usize, zone: &ObstacleZone) -> Result<(), String> {
    match zone {
        ObstacleZone::Polygon { vertices } => is_simple_polygon(vertices)
            .map_err(|e| format!("forbidden zone #{idx} invalid polygon: {e}")),
        ObstacleZone::Circle { center, radius } => {
            if !center[0].is_finite()
                || !center[1].is_finite()
                || center[0].abs() > MAX_COORD_ABS
                || center[1].abs() > MAX_COORD_ABS
            {
                return Err(format!(
                    "forbidden zone #{idx} circle center must be finite with |x|, |y| <= {MAX_COORD_ABS}"
                ));
            }
            if !(radius.is_finite() && *radius > 0.0 && *radius <= MAX_RADIUS) {
                return Err(format!(
                    "forbidden zone #{idx} circle radius {radius} must be finite in (0, {MAX_RADIUS}]"
                ));
            }
            Ok(())
        }
    }
}

/// Center coordinate nearest to `c` keeping a radius-`r` disc inside `[0, dim]`; the
/// mid-line when the disc is wider than the sheet.
#[inline]
fn clamp_circle_axis(c: f64, r: f64, dim: f64) -> f64 {
    if 2.0 * r <= dim {
        c.clamp(r, dim - r)
    } else {
        0.5 * dim
    }
}

enum CanonicalGeom {
    Polygon {
        vertices: Vec<[f64; 2]>,
        aabb: Aabb,
        bvh: OnceCell<EdgeBvh>,
    },
    Circle {
        center: [f64; 2],
        radius: f64,
        aabb: Aabb,
    },
}

impl CanonicalGeom {
    #[inline]
    fn aabb(&self) -> &Aabb {
        match self {
            CanonicalGeom::Polygon { aabb, .. } => aabb,
            CanonicalGeom::Circle { aabb, .. } => aabb,
        }
    }

    #[inline]
    fn distance_below(&self, other: &Self, cutoff: f64) -> Option<(f64, [f64; 2], [f64; 2])> {
        if self.aabb().aabb_distance(other.aabb()) >= cutoff {
            return None;
        }
        match (self, other) {
            (
                CanonicalGeom::Circle {
                    center: ca,
                    radius: ra,
                    ..
                },
                CanonicalGeom::Circle {
                    center: cb,
                    radius: rb,
                    ..
                },
            ) => {
                let (d, wa, wb) = circle_circle_distance_witness(*ca, *ra, *cb, *rb);
                if d < cutoff {
                    Some((d, wa, wb))
                } else {
                    None
                }
            }
            (
                CanonicalGeom::Polygon { vertices, bvh, .. },
                CanonicalGeom::Circle { center, radius, .. },
            ) => bvh
                .get_or_init(|| EdgeBvh::build(vertices))
                .polygon_circle_distance_below(vertices, [0.0, 0.0], *center, *radius, cutoff),
            (
                CanonicalGeom::Circle { center, radius, .. },
                CanonicalGeom::Polygon { vertices, bvh, .. },
            ) => bvh
                .get_or_init(|| EdgeBvh::build(vertices))
                .polygon_circle_distance_below(vertices, [0.0, 0.0], *center, *radius, cutoff)
                .map(|(d, w_poly, w_circ)| (d, w_circ, w_poly)),
            (
                CanonicalGeom::Polygon {
                    vertices: va,
                    bvh: bvha,
                    ..
                },
                CanonicalGeom::Polygon {
                    vertices: vb,
                    bvh: bvhb,
                    ..
                },
            ) => EdgeBvh::polygon_polygon_distance_below(
                bvha.get_or_init(|| EdgeBvh::build(va)),
                va,
                [0.0, 0.0],
                bvhb.get_or_init(|| EdgeBvh::build(vb)),
                vb,
                [0.0, 0.0],
                cutoff,
            ),
        }
    }
}

struct ReconstructedItem {
    placement_index: usize,
    set_id: u32,
    piece_id: String,
    geom: CanonicalGeom,
}

fn push_violation(
    violations: &mut Vec<Violation>,
    truncated: &mut bool,
    has_violation: &mut bool,
    v: Violation,
) {
    *has_violation = true;
    if violations.len() < MAX_VIOLATIONS {
        violations.push(v);
    } else {
        *truncated = true;
    }
}

fn piece_violation(
    kind: ViolationKind,
    message: String,
    idx: usize,
    placement: &Placement,
    witness_a: Option<[f64; 2]>,
    witness_b: Option<[f64; 2]>,
    distance_mm: Option<f64>,
) -> Violation {
    Violation {
        kind,
        message,
        placement_index_a: Some(idx),
        placement_index_b: None,
        set_id_a: Some(placement.set_id),
        piece_id_a: Some(placement.piece_id.clone()),
        set_id_b: None,
        piece_id_b: None,
        witness_a,
        witness_b,
        distance_mm,
    }
}

/// Marker for a validation pass aborted through its cancel flag.
struct Cancelled;

#[inline]
fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

/// Report returned when validation is aborted: never valid, flagged `truncated`.
fn cancelled_report(n_max: u32, sheet_area: f64, set_area: f64) -> ValidationReport {
    ValidationReport {
        valid: false,
        complete_sets: 0,
        n_max,
        sheet_area_mm2: sheet_area,
        set_area_mm2: set_area,
        wasted_area_mm2: sheet_area,
        utilization_pct: 0.0,
        min_clearance_mm: None,
        truncated: true,
        violations: vec![Violation {
            kind: ViolationKind::SchemaError,
            message: "validation cancelled before completion".to_string(),
            placement_index_a: None,
            placement_index_b: None,
            set_id_a: None,
            piece_id_a: None,
            set_id_b: None,
            piece_id_b: None,
            witness_a: None,
            witness_b: None,
            distance_mm: None,
        }],
    }
}

fn canonical_zone(zone: &ObstacleZone) -> CanonicalGeom {
    match zone {
        ObstacleZone::Polygon { vertices } => CanonicalGeom::Polygon {
            vertices: vertices.clone(),
            aabb: Aabb::from_polygon(vertices),
            bvh: OnceCell::new(),
        },
        ObstacleZone::Circle { center, radius } => CanonicalGeom::Circle {
            center: *center,
            radius: *radius,
            aabb: Aabb::from_circle(*center, *radius),
        },
    }
}

/// Exact minimum pairwise solid distance, used when no pair lies within the grid query
/// cutoff. Seeds the bound from adjacent neighbours in X- and Y-sorted order, then sweeps
/// along the axis of wider spread, pruning pairs whose AABB gap on either axis already
/// reaches the bound.
fn min_clearance_sweep(
    items: &[ReconstructedItem],
    cancel: Option<&AtomicBool>,
) -> Result<Option<f64>, Cancelled> {
    let n = items.len();
    if n < 2 {
        return Ok(None);
    }
    let aabb = |i: usize| items[i].geom.aabb();
    let mut by_x: Vec<usize> = (0..n).collect();
    by_x.sort_by(|&a, &b| aabb(a).min_x.total_cmp(&aabb(b).min_x));
    let mut by_y: Vec<usize> = (0..n).collect();
    by_y.sort_by(|&a, &b| aabb(a).min_y.total_cmp(&aabb(b).min_y));

    let mut best = f64::INFINITY;
    let mut pairs = 0usize;
    for order in [&by_x, &by_y] {
        for w in order.windows(2) {
            pairs += 1;
            if pairs % CANCEL_POLL_PAIRS == 0 && is_cancelled(cancel) {
                return Err(Cancelled);
            }
            if let Some((d, _, _)) = items[w[0]].geom.distance_below(&items[w[1]].geom, best) {
                if d.is_finite() {
                    best = d;
                }
            }
        }
    }

    let (mut lo_x, mut hi_x, mut lo_y, mut hi_y) =
        (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for item in items {
        let a = item.geom.aabb();
        let cx = 0.5 * (a.min_x + a.max_x);
        let cy = 0.5 * (a.min_y + a.max_y);
        lo_x = lo_x.min(cx);
        hi_x = hi_x.max(cx);
        lo_y = lo_y.min(cy);
        hi_y = hi_y.max(cy);
    }
    let sweep_x = (hi_x - lo_x) >= (hi_y - lo_y);
    let order = if sweep_x { &by_x } else { &by_y };

    for (pos, &a) in order.iter().enumerate() {
        let aa = aabb(a);
        for &b in &order[pos + 1..] {
            let ab = aabb(b);
            let (gap_sweep, gap_cross) = if sweep_x {
                (ab.min_x - aa.max_x, (ab.min_y - aa.max_y).max(aa.min_y - ab.max_y))
            } else {
                (ab.min_y - aa.max_y, (ab.min_x - aa.max_x).max(aa.min_x - ab.max_x))
            };
            // Sorted by min on the sweep axis, so every later item is at least as far.
            if gap_sweep >= best {
                break;
            }
            if gap_cross >= best {
                continue;
            }
            pairs += 1;
            if pairs % CANCEL_POLL_PAIRS == 0 && is_cancelled(cancel) {
                return Err(Cancelled);
            }
            if let Some((d, _, _)) = items[a].geom.distance_below(&items[b].geom, best) {
                if d.is_finite() {
                    best = d;
                }
            }
        }
    }

    Ok(best.is_finite().then_some(best))
}

fn validate_internal(
    input: &InputSpec,
    placements: &[Placement],
    require_complete_sets: bool,
    cancel: Option<&AtomicBool>,
) -> ValidationReport {
    let sheet_area = safe_sheet_area(input.l, input.w);

    let set_area = match validate_input_spec(input) {
        Ok(area) => area,
        Err(msg) => {
            return ValidationReport {
                valid: false,
                complete_sets: 0,
                n_max: 0,
                sheet_area_mm2: sheet_area,
                set_area_mm2: 0.0,
                wasted_area_mm2: sheet_area,
                utilization_pct: 0.0,
                min_clearance_mm: None,
                truncated: false,
                violations: vec![Violation {
                    kind: ViolationKind::SchemaError,
                    message: msg,
                    placement_index_a: None,
                    placement_index_b: None,
                    set_id_a: None,
                    piece_id_a: None,
                    set_id_b: None,
                    piece_id_b: None,
                    witness_a: None,
                    witness_b: None,
                    distance_mm: None,
                }],
            };
        }
    };

    let n_max = if set_area > 0.0 {
        (sheet_area / set_area).floor().max(0.0) as u32
    } else {
        0
    };

    if placements.len() > MAX_PLACEMENTS {
        return ValidationReport {
            valid: false,
            complete_sets: 0,
            n_max,
            sheet_area_mm2: sheet_area,
            set_area_mm2: set_area,
            wasted_area_mm2: sheet_area,
            utilization_pct: 0.0,
            min_clearance_mm: None,
            truncated: false,
            violations: vec![Violation {
                kind: ViolationKind::SchemaError,
                message: format!(
                    "placement count {} exceeds maximum {MAX_PLACEMENTS}",
                    placements.len()
                ),
                placement_index_a: None,
                placement_index_b: None,
                set_id_a: None,
                piece_id_a: None,
                set_id_b: None,
                piece_id_b: None,
                witness_a: None,
                witness_b: None,
                distance_mm: None,
            }],
        };
    }

    if is_cancelled(cancel) {
        return cancelled_report(n_max, sheet_area, set_area);
    }

    if placements.is_empty() {
        return ValidationReport {
            valid: true,
            complete_sets: 0,
            n_max,
            sheet_area_mm2: sheet_area,
            set_area_mm2: set_area,
            wasted_area_mm2: sheet_area,
            utilization_pct: 0.0,
            min_clearance_mm: None,
            truncated: false,
            violations: Vec::new(),
        };
    }

    // Grainline windows were already checked by `validate_input_spec`; circles are
    // rotation-invariant so their windows are not enforced.
    let piece_map: HashMap<&str, (&PieceDef, Option<Vec<(f64, f64)>>)> = input
        .pieces
        .iter()
        .map(|p| {
            let windows = match (&p.shape, &p.allowed_angles_deg) {
                (PieceShape::Polygon { .. }, Some(w)) => normalize_angle_windows(w).ok(),
                _ => None,
            };
            (p.id.as_str(), (p, windows))
        })
        .collect();

    let mut violations = Vec::new();
    let mut truncated = false;
    let mut has_violation = false;

    let mut set_counts: BTreeMap<u32, HashMap<&str, u32>> = BTreeMap::new();
    let mut items: Vec<ReconstructedItem> = Vec::with_capacity(placements.len());

    for (idx, placement) in placements.iter().enumerate() {
        if idx % 256 == 255 && is_cancelled(cancel) {
            return cancelled_report(n_max, sheet_area, set_area);
        }
        if placement.set_id == 0 {
            push_violation(
                &mut violations,
                &mut truncated,
                &mut has_violation,
                Violation {
                    kind: ViolationKind::SchemaError,
                    message: format!("placement #{idx} has invalid set_id 0 (must be >= 1)"),
                    placement_index_a: Some(idx),
                    placement_index_b: None,
                    set_id_a: Some(placement.set_id),
                    piece_id_a: Some(placement.piece_id.clone()),
                    set_id_b: None,
                    piece_id_b: None,
                    witness_a: None,
                    witness_b: None,
                    distance_mm: None,
                },
            );
            continue;
        }

        let Some((piece_def, angle_windows)) = piece_map.get(placement.piece_id.as_str()) else {
            push_violation(
                &mut violations,
                &mut truncated,
                &mut has_violation,
                Violation {
                    kind: ViolationKind::SchemaError,
                    message: format!(
                        "placement #{idx} references unknown piece_id '{}'",
                        placement.piece_id
                    ),
                    placement_index_a: Some(idx),
                    placement_index_b: None,
                    set_id_a: Some(placement.set_id),
                    piece_id_a: Some(placement.piece_id.clone()),
                    set_id_b: None,
                    piece_id_b: None,
                    witness_a: None,
                    witness_b: None,
                    distance_mm: None,
                },
            );
            continue;
        };

        *set_counts
            .entry(placement.set_id)
            .or_default()
            .entry(piece_def.id.as_str())
            .or_insert(0) += 1;

        match (&piece_def.shape, &placement.shape) {
            (
                PieceShape::Polygon { vertices: p_verts },
                PlacementShape::Polygon { vertices: q_verts },
            ) => match procrustes_rigid_fit_so2_with_witness(p_verts, q_verts) {
                Ok(RigidFit {
                    q_hat,
                    max_residual,
                    centroid,
                    theta,
                    worst_idx,
                }) => {
                    if !(max_residual <= EPS) {
                        push_violation(
                            &mut violations,
                            &mut truncated,
                            &mut has_violation,
                            Violation {
                                kind: ViolationKind::RigidFitError,
                                message: format!(
                                    "set {} piece '{}' rigid transform residual {:.9} mm exceeds {:.1e} mm",
                                    placement.set_id, placement.piece_id, max_residual, EPS
                                ),
                                placement_index_a: Some(idx),
                                placement_index_b: None,
                                set_id_a: Some(placement.set_id),
                                piece_id_a: Some(placement.piece_id.clone()),
                                set_id_b: None,
                                piece_id_b: None,
                                witness_a: q_verts.get(worst_idx).copied(),
                                witness_b: q_hat.get(worst_idx).copied(),
                                distance_mm: Some(max_residual),
                            },
                        );
                    }

                    if let Some(windows) = angle_windows {
                        if !angle_in_windows(theta, windows) {
                            push_violation(
                                &mut violations,
                                &mut truncated,
                                &mut has_violation,
                                piece_violation(
                                    ViolationKind::AngleConstraintViolation,
                                    format!(
                                        "set {} piece '{}' rotation {:.6} deg is outside allowed_angles_deg {:?}",
                                        placement.set_id,
                                        placement.piece_id,
                                        theta.to_degrees().rem_euclid(360.0),
                                        piece_def.allowed_angles_deg.as_deref().unwrap_or(&[])
                                    ),
                                    idx,
                                    placement,
                                    Some(centroid),
                                    None,
                                    None,
                                ),
                            );
                        }
                    }

                    let mut oob_vertex: Option<[f64; 2]> = None;
                    for &[x, y] in &q_hat {
                        if !(x >= -EPS && x <= input.l + EPS && y >= -EPS && y <= input.w + EPS) {
                            oob_vertex = Some([x, y]);
                            break;
                        }
                    }
                    if let Some(v) = oob_vertex {
                        let clamped = [v[0].clamp(0.0, input.l), v[1].clamp(0.0, input.w)];
                        push_violation(
                            &mut violations,
                            &mut truncated,
                            &mut has_violation,
                            Violation {
                                kind: ViolationKind::OutOfBounds,
                                message: format!(
                                    "set {} piece '{}' vertex ({:.4}, {:.4}) outside sheet [0, {}] x [0, {}]",
                                    placement.set_id, placement.piece_id, v[0], v[1], input.l, input.w
                                ),
                                placement_index_a: Some(idx),
                                placement_index_b: None,
                                set_id_a: Some(placement.set_id),
                                piece_id_a: Some(placement.piece_id.clone()),
                                set_id_b: None,
                                piece_id_b: None,
                                witness_a: Some(v),
                                witness_b: Some(clamped),
                                distance_mm: Some((v[0] - clamped[0]).hypot(v[1] - clamped[1])),
                            },
                        );
                    }

                    let aabb = Aabb::from_polygon(&q_hat);
                    items.push(ReconstructedItem {
                        placement_index: idx,
                        set_id: placement.set_id,
                        piece_id: placement.piece_id.clone(),
                        geom: CanonicalGeom::Polygon {
                            vertices: q_hat,
                            aabb,
                            bvh: OnceCell::new(),
                        },
                    });
                }
                Err(msg) => {
                    push_violation(
                        &mut violations,
                        &mut truncated,
                        &mut has_violation,
                        Violation {
                            kind: ViolationKind::RigidFitError,
                            message: format!(
                                "set {} piece '{}' rigid fit failed: {msg}",
                                placement.set_id, placement.piece_id
                            ),
                            placement_index_a: Some(idx),
                            placement_index_b: None,
                            set_id_a: Some(placement.set_id),
                            piece_id_a: Some(placement.piece_id.clone()),
                            set_id_b: None,
                            piece_id_b: None,
                            witness_a: q_verts.first().copied(),
                            witness_b: None,
                            distance_mm: None,
                        },
                    );
                }
            },
            (PieceShape::Circle { radius }, PlacementShape::Circle { center }) => {
                if !center[0].is_finite() || !center[1].is_finite() {
                    push_violation(
                        &mut violations,
                        &mut truncated,
                        &mut has_violation,
                        Violation {
                            kind: ViolationKind::SchemaError,
                            message: format!(
                                "set {} circle '{}' has non-finite center",
                                placement.set_id, placement.piece_id
                            ),
                            placement_index_a: Some(idx),
                            placement_index_b: None,
                            set_id_a: Some(placement.set_id),
                            piece_id_a: Some(placement.piece_id.clone()),
                            set_id_b: None,
                            piece_id_b: None,
                            witness_a: None,
                            witness_b: None,
                            distance_mm: None,
                        },
                    );
                    continue;
                }
                let r = *radius;
                if !(center[0] - r >= -EPS
                    && center[0] + r <= input.l + EPS
                    && center[1] - r >= -EPS
                    && center[1] + r <= input.w + EPS)
                {
                    let clamped_c = [
                        clamp_circle_axis(center[0], r, input.l),
                        clamp_circle_axis(center[1], r, input.w),
                    ];
                    push_violation(
                        &mut violations,
                        &mut truncated,
                        &mut has_violation,
                        Violation {
                            kind: ViolationKind::OutOfBounds,
                            message: format!(
                                "set {} circle '{}' (center=({:.4}, {:.4}), r={}) outside sheet [0, {}] x [0, {}]",
                                placement.set_id, placement.piece_id, center[0], center[1], r, input.l, input.w
                            ),
                            placement_index_a: Some(idx),
                            placement_index_b: None,
                            set_id_a: Some(placement.set_id),
                            piece_id_a: Some(placement.piece_id.clone()),
                            set_id_b: None,
                            piece_id_b: None,
                            witness_a: Some(*center),
                            witness_b: Some(clamped_c),
                            distance_mm: Some(
                                (center[0] - clamped_c[0]).hypot(center[1] - clamped_c[1]),
                            ),
                        },
                    );
                }
                let aabb = Aabb::from_circle(*center, r);
                items.push(ReconstructedItem {
                    placement_index: idx,
                    set_id: placement.set_id,
                    piece_id: placement.piece_id.clone(),
                    geom: CanonicalGeom::Circle {
                        center: *center,
                        radius: r,
                        aabb,
                    },
                });
            }
            _ => {
                push_violation(
                    &mut violations,
                    &mut truncated,
                    &mut has_violation,
                    Violation {
                        kind: ViolationKind::SchemaError,
                        message: format!(
                            "set {} piece '{}' shape variant mismatch (polygon vs circle)",
                            placement.set_id, placement.piece_id
                        ),
                        placement_index_a: Some(idx),
                        placement_index_b: None,
                        set_id_a: Some(placement.set_id),
                        piece_id_a: Some(placement.piece_id.clone()),
                        set_id_b: None,
                        piece_id_b: None,
                        witness_a: None,
                        witness_b: None,
                        distance_mm: None,
                    },
                );
            }
        }
    }

    // Set completeness / cardinality validation
    let mut complete_set_count: u32 = 0;
    for (set_id, counts) in &set_counts {
        let mut set_complete = true;
        for piece in &input.pieces {
            let actual = counts.get(piece.id.as_str()).copied().unwrap_or(0);
            if require_complete_sets {
                if actual != piece.quantity {
                    set_complete = false;
                    push_violation(
                        &mut violations,
                        &mut truncated,
                        &mut has_violation,
                        Violation {
                            kind: ViolationKind::IncompleteSet,
                            message: format!(
                                "set {set_id} piece '{}' has count {actual}, required {}",
                                piece.id, piece.quantity
                            ),
                            placement_index_a: None,
                            placement_index_b: None,
                            set_id_a: Some(*set_id),
                            piece_id_a: Some(piece.id.clone()),
                            set_id_b: None,
                            piece_id_b: None,
                            witness_a: None,
                            witness_b: None,
                            distance_mm: None,
                        },
                    );
                }
            } else if actual > piece.quantity {
                set_complete = false;
                push_violation(
                    &mut violations,
                    &mut truncated,
                    &mut has_violation,
                    Violation {
                        kind: ViolationKind::IncompleteSet,
                        message: format!(
                            "locked set {set_id} piece '{}' has count {actual} exceeding quantity {}",
                            piece.id, piece.quantity
                        ),
                        placement_index_a: None,
                        placement_index_b: None,
                        set_id_a: Some(*set_id),
                        piece_id_a: Some(piece.id.clone()),
                        set_id_b: None,
                        piece_id_b: None,
                        witness_a: None,
                        witness_b: None,
                        distance_mm: None,
                    },
                );
            } else if actual < piece.quantity {
                set_complete = false;
            }
        }
        if set_complete {
            complete_set_count += 1;
        }
    }

    // Forbidden-zone clearance: every placed piece keeps >= 1 mm solid distance.
    if !input.forbidden_zones.is_empty() {
        let zones: Vec<CanonicalGeom> = input.forbidden_zones.iter().map(canonical_zone).collect();
        let zone_cutoff = MIN_GAP - EPS;
        for (k, item) in items.iter().enumerate() {
            if k % 256 == 255 && is_cancelled(cancel) {
                return cancelled_report(n_max, sheet_area, set_area);
            }
            for (z, zone) in zones.iter().enumerate() {
                if let Some((dist, wa, wb)) = item.geom.distance_below(zone, zone_cutoff) {
                    push_violation(
                        &mut violations,
                        &mut truncated,
                        &mut has_violation,
                        Violation {
                            kind: ViolationKind::ForbiddenZoneViolation,
                            message: format!(
                                "set {} piece '{}' is {:.6} mm from forbidden zone #{z} (< 1.0 mm)",
                                item.set_id, item.piece_id, dist
                            ),
                            placement_index_a: Some(item.placement_index),
                            placement_index_b: None,
                            set_id_a: Some(item.set_id),
                            piece_id_a: Some(item.piece_id.clone()),
                            set_id_b: None,
                            piece_id_b: None,
                            witness_a: Some(wa),
                            witness_b: Some(wb),
                            distance_mm: Some(dist),
                        },
                    );
                }
            }
        }
    }

    // Accelerated exact pairwise clearance validation (bounded grid <= 65_536 cells + EdgeBvh)
    let mut min_clearance: Option<f64> = None;
    let mut pairs_checked = 0usize;
    let query_cutoff = MIN_GAP + 0.05;
    if items.len() >= 2 {
        let mut mean_dim = 0.0;
        for item in &items {
            let a = item.geom.aabb();
            mean_dim += 0.5 * (a.width() + a.height());
        }
        mean_dim = (mean_dim / (items.len() as f64)).clamp(32.0, 2048.0);
        let mut cell_size = mean_dim;
        let min_for_cap = ((input.l * input.w) / 65_536.0).sqrt();
        if cell_size < min_for_cap {
            cell_size = min_for_cap;
        }
        let mut cols = ((input.l / cell_size).ceil() as usize).max(1);
        let mut rows = ((input.w / cell_size).ceil() as usize).max(1);
        while cols.saturating_mul(rows) > 65_536 {
            cell_size *= 1.25;
            cols = ((input.l / cell_size).ceil() as usize).max(1);
            rows = ((input.w / cell_size).ceil() as usize).max(1);
        }
        let inv = 1.0 / cell_size;
        let mut cells: Vec<Vec<usize>> = vec![Vec::new(); cols * rows];

        let cell_range = |aabb: &Aabb, pad: f64| -> (usize, usize, usize, usize) {
            let x0 = (((aabb.min_x - pad) * inv).floor() as isize).clamp(0, (cols - 1) as isize)
                as usize;
            let x1 = (((aabb.max_x + pad) * inv).floor() as isize).clamp(0, (cols - 1) as isize)
                as usize;
            let y0 = (((aabb.min_y - pad) * inv).floor() as isize).clamp(0, (rows - 1) as isize)
                as usize;
            let y1 = (((aabb.max_y + pad) * inv).floor() as isize).clamp(0, (rows - 1) as isize)
                as usize;
            (x0, x1, y0, y1)
        };

        for (i, item) in items.iter().enumerate() {
            let (x0, x1, y0, y1) = cell_range(item.geom.aabb(), 0.0);
            for ry in y0..=y1 {
                let row_off = ry * cols;
                for cx in x0..=x1 {
                    cells[row_off + cx].push(i);
                }
            }
        }

        let mut seen_stamp = vec![0usize; items.len()];
        for i in 0..items.len() {
            let stamp = i + 1;
            let (x0, x1, y0, y1) = cell_range(items[i].geom.aabb(), query_cutoff);
            for ry in y0..=y1 {
                let row_off = ry * cols;
                for cx in x0..=x1 {
                    for &j in &cells[row_off + cx] {
                        if j <= i || seen_stamp[j] == stamp {
                            continue;
                        }
                        seen_stamp[j] = stamp;
                        pairs_checked += 1;
                        if pairs_checked % CANCEL_POLL_PAIRS == 0 && is_cancelled(cancel) {
                            return cancelled_report(n_max, sheet_area, set_area);
                        }

                        if let Some((dist, wa, wb)) =
                            items[i].geom.distance_below(&items[j].geom, query_cutoff)
                        {
                            if dist.is_finite() && min_clearance.map_or(true, |cur| dist < cur) {
                                min_clearance = Some(dist);
                            }
                            if !(dist.is_finite() && dist >= MIN_GAP - EPS) {
                                push_violation(
                                    &mut violations,
                                    &mut truncated,
                                    &mut has_violation,
                                    Violation {
                                        kind: ViolationKind::ClearanceViolation,
                                        message: format!(
                                            "clearance {:.6} mm < 1.0 mm between (set {}, '{}') and (set {}, '{}')",
                                            dist,
                                            items[i].set_id,
                                            items[i].piece_id,
                                            items[j].set_id,
                                            items[j].piece_id
                                        ),
                                        placement_index_a: Some(items[i].placement_index),
                                        placement_index_b: Some(items[j].placement_index),
                                        set_id_a: Some(items[i].set_id),
                                        piece_id_a: Some(items[i].piece_id.clone()),
                                        set_id_b: Some(items[j].set_id),
                                        piece_id_b: Some(items[j].piece_id.clone()),
                                        witness_a: Some(wa),
                                        witness_b: Some(wb),
                                        distance_mm: Some(dist),
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // No pair lies within the grid query cutoff: report the exact minimum clearance anyway.
    if min_clearance.is_none() && items.len() >= 2 {
        match min_clearance_sweep(&items, cancel) {
            Ok(d) => min_clearance = d,
            Err(Cancelled) => return cancelled_report(n_max, sheet_area, set_area),
        }
    }

    let valid = !has_violation;
    let effective_sets = if valid { complete_set_count } else { 0 };
    let used_area = (effective_sets as f64) * set_area;
    let wasted_area = (sheet_area - used_area).max(0.0);
    let utilization_pct = if sheet_area > 0.0 {
        (used_area / sheet_area) * 100.0
    } else {
        0.0
    };

    ValidationReport {
        valid,
        complete_sets: effective_sets,
        n_max,
        sheet_area_mm2: sheet_area,
        set_area_mm2: set_area,
        wasted_area_mm2: wasted_area,
        utilization_pct,
        min_clearance_mm: min_clearance,
        truncated,
        violations,
    }
}

pub fn validate_exact(input: &InputSpec, output: &OutputSpec) -> ValidationReport {
    validate_internal(input, &output.placements, true, None)
}

/// [`validate_exact`] that aborts once `cancel` is set, returning an invalid report
/// flagged `truncated` with a single "validation cancelled" schema violation.
pub fn validate_exact_cancellable(
    input: &InputSpec,
    output: &OutputSpec,
    cancel: Option<&AtomicBool>,
) -> ValidationReport {
    validate_internal(input, &output.placements, true, cancel)
}

pub fn validate_locked_placements(input: &InputSpec, locked: &[Placement]) -> ValidationReport {
    validate_internal(input, locked, false, None)
}

/// [`validate_locked_placements`] with the same cancellation contract as
/// [`validate_exact_cancellable`].
pub fn validate_locked_cancellable(
    input: &InputSpec,
    locked: &[Placement],
    cancel: Option<&AtomicBool>,
) -> ValidationReport {
    validate_internal(input, locked, false, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn rect_ccw(w: f64, h: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
    }

    fn shift_poly(verts: &[[f64; 2]], dx: f64, dy: f64) -> Vec<[f64; 2]> {
        verts.iter().map(|&[x, y]| [x + dx, y + dy]).collect()
    }

    fn rotate_poly(verts: &[[f64; 2]], theta: f64, tx: f64, ty: f64) -> Vec<[f64; 2]> {
        let (s, c) = theta.sin_cos();
        verts
            .iter()
            .map(|&[x, y]| [c * x - s * y + tx, s * x + c * y + ty])
            .collect()
    }

    fn single_polygon_input(l: f64, w: f64, id: &str, vertices: Vec<[f64; 2]>) -> InputSpec {
        InputSpec {
            l,
            w,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: id.into(),
                quantity: 1,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon { vertices },
            }],
        }
    }

    fn polygon_placement(set_id: u32, id: &str, vertices: Vec<[f64; 2]>) -> Placement {
        Placement {
            set_id,
            piece_id: id.into(),
            shape: PlacementShape::Polygon { vertices },
        }
    }

    fn kinds(rep: &ValidationReport) -> Vec<ViolationKind> {
        rep.violations.iter().map(|v| v.kind).collect()
    }

    #[test]
    fn test_oversized_circle_reports_out_of_bounds_without_panic() {
        let input = InputSpec {
            l: 500.0,
            w: 80.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "C".into(),
                quantity: 1,
                allowed_angles_deg: None,
                shape: PieceShape::Circle { radius: 50.0 },
            }],
        };
        let out = OutputSpec {
            placements: vec![Placement {
                set_id: 1,
                piece_id: "C".into(),
                shape: PlacementShape::Circle {
                    center: [10.0, 70.0],
                },
            }],
        };
        let rep = validate_exact(&input, &out);
        assert!(!rep.valid);
        let v = rep
            .violations
            .iter()
            .find(|v| v.kind == ViolationKind::OutOfBounds)
            .expect("oversized circle must be out of bounds");
        // X axis fits (clamped to r), Y axis is narrower than the disc (mid-line).
        assert_eq!(v.witness_b, Some([50.0, 40.0]));
        assert!(v.distance_mm.is_some_and(|d| d.is_finite()));
    }

    #[test]
    fn test_mirror_reflected_cw_sliver_fails_rigid_fit() {
        for h in [1.001e-6, 6e-7] {
            let tri = vec![[0.0, 0.0], [10.0, 0.0], [5.0, h]];
            let input = single_polygon_input(100.0, 100.0, "T", tri.clone());
            assert!(validate_input_spec(&input).is_ok());
            let mirrored: Vec<[f64; 2]> = tri.iter().map(|&[x, y]| [x + 20.0, 20.0 - y]).collect();
            assert!(signed_area(&mirrored) < 0.0);
            let rep = validate_exact(
                &input,
                &OutputSpec {
                    placements: vec![polygon_placement(1, "T", mirrored.clone())],
                },
            );
            assert!(!rep.valid, "mirror image with height {h} accepted");
            assert!(kinds(&rep).contains(&ViolationKind::RigidFitError));
            assert!(procrustes_rigid_fit_so2(&tri, &mirrored).is_err());
        }
    }

    #[test]
    fn test_high_aspect_rotated_polygon_passes_rigid_fit() {
        let rect = rect_ccw(10_000.0, 2e-5);
        let input = single_polygon_input(10_000.0, 10_000.0, "S", rect.clone());
        assert!(validate_input_spec(&input).is_ok());
        let theta = std::f64::consts::FRAC_PI_4;
        let placed = rotate_poly(&rect, theta, 1_000.0, 1_000.0);
        let fit = procrustes_rigid_fit_so2_with_witness(&rect, &placed).expect("rigid fit");
        assert!(fit.max_residual <= 1e-9, "residual {}", fit.max_residual);
        assert!((fit.theta - theta).abs() < 1e-9);
        let rep = validate_exact(
            &input,
            &OutputSpec {
                placements: vec![polygon_placement(1, "S", placed)],
            },
        );
        assert!(rep.valid, "violations: {:?}", rep.violations);
    }

    #[test]
    fn test_rigid_fit_error_witness_points_to_worst_vertex() {
        let l_shape = vec![
            [0.0, 0.0],
            [40.0, 0.0],
            [40.0, 10.0],
            [10.0, 10.0],
            [10.0, 30.0],
            [0.0, 30.0],
        ];
        let input = single_polygon_input(200.0, 200.0, "L", l_shape.clone());
        let mut placed = shift_poly(&l_shape, 50.0, 50.0);
        placed[3][0] += 1e-5;
        let rep = validate_exact(
            &input,
            &OutputSpec {
                placements: vec![polygon_placement(1, "L", placed.clone())],
            },
        );
        let v = rep
            .violations
            .iter()
            .find(|v| v.kind == ViolationKind::RigidFitError)
            .expect("perturbed vertex must fail rigid fit");
        let fit = procrustes_rigid_fit_so2_with_witness(&l_shape, &placed).expect("fit");
        assert_eq!(fit.worst_idx, 3);
        assert_eq!(v.witness_a, Some(placed[3]));
        assert_eq!(v.witness_b, Some(fit.q_hat[3]));
        assert_eq!(v.distance_mm, Some(fit.max_residual));
    }

    #[test]
    fn test_min_clearance_reported_beyond_grid_cutoff() {
        let sq = rect_ccw(20.0, 20.0);
        let input = InputSpec {
            l: 100.0,
            w: 100.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "S".into(),
                quantity: 2,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: sq.clone(),
                },
            }],
        };
        let out = OutputSpec {
            placements: vec![
                polygon_placement(1, "S", shift_poly(&sq, 10.0, 10.0)),
                polygon_placement(1, "S", shift_poly(&sq, 35.0, 10.0)),
            ],
        };
        let rep = validate_exact(&input, &out);
        assert!(rep.valid, "violations: {:?}", rep.violations);
        let d = rep.min_clearance_mm.expect("min clearance must be reported");
        assert!((d - 5.0).abs() < 1e-9, "min clearance {d}");
    }

    #[test]
    fn test_min_clearance_stacked_column_500_pieces_fast() {
        let sq = rect_ccw(10.0, 10.0);
        let input = single_polygon_input(100.0, 6_100.0, "S", sq.clone());
        let placements: Vec<Placement> = (0..500u32)
            .map(|k| polygon_placement(k + 1, "S", shift_poly(&sq, 40.0, 5.0 + 12.0 * k as f64)))
            .collect();
        let output = OutputSpec { placements };
        let mut best_elapsed = std::time::Duration::MAX;
        let mut report = None;
        for _ in 0..3 {
            let t0 = Instant::now();
            let rep = validate_exact(&input, &output);
            best_elapsed = best_elapsed.min(t0.elapsed());
            report = Some(rep);
        }
        let rep = report.expect("report");
        assert!(rep.valid, "violations: {:?}", rep.violations);
        assert_eq!(rep.complete_sets, 500);
        let d = rep.min_clearance_mm.expect("min clearance must be reported");
        assert!((d - 2.0).abs() < 1e-9, "min clearance {d}");
        if !cfg!(debug_assertions) {
            assert!(
                best_elapsed.as_millis() < 20,
                "stacked 500-piece clearance sweep took {best_elapsed:?}"
            );
        }
    }

    #[test]
    fn test_cancelled_validation_returns_invalid_truncated_report() {
        let sq = rect_ccw(10.0, 10.0);
        let input = single_polygon_input(100.0, 100.0, "S", sq.clone());
        let out = OutputSpec {
            placements: vec![polygon_placement(1, "S", shift_poly(&sq, 5.0, 5.0))],
        };
        let idle = AtomicBool::new(false);
        let rep = validate_exact_cancellable(&input, &out, Some(&idle));
        assert!(rep.valid);
        assert_eq!(rep.complete_sets, 1);

        let cancel = AtomicBool::new(true);
        let rep = validate_exact_cancellable(&input, &out, Some(&cancel));
        assert!(!rep.valid);
        assert!(rep.truncated);
        assert_eq!(rep.complete_sets, 0);
        assert!(rep.violations[0].message.contains("cancelled"));
        let rep = validate_locked_cancellable(&input, &out.placements, Some(&cancel));
        assert!(!rep.valid && rep.truncated);
        assert!(validate_locked_cancellable(&input, &out.placements, None).valid);
    }

    #[test]
    fn test_forbidden_zone_clearance_and_zone_schema() {
        let sq = rect_ccw(20.0, 20.0);
        let mut input = single_polygon_input(300.0, 200.0, "S", sq.clone());
        input.forbidden_zones = vec![
            ObstacleZone::Polygon {
                vertices: vec![[50.0, 0.0], [60.0, 0.0], [60.0, 10.0], [50.0, 10.0]],
            },
            ObstacleZone::Circle {
                center: [200.0, 100.0],
                radius: 10.0,
            },
        ];
        assert!(validate_input_spec(&input).is_ok());

        let check = |dx: f64, dy: f64| {
            validate_exact(
                &input,
                &OutputSpec {
                    placements: vec![polygon_placement(1, "S", shift_poly(&sq, dx, dy))],
                },
            )
        };
        // Exactly 1.0 mm from the polygon zone, far from the circle zone.
        let rep = check(29.0, 0.0);
        assert!(rep.valid, "violations: {:?}", rep.violations);
        // 0.5 mm from the polygon zone.
        let rep = check(29.5, 0.0);
        assert!(!rep.valid);
        let v = rep
            .violations
            .iter()
            .find(|v| v.kind == ViolationKind::ForbiddenZoneViolation)
            .expect("polygon zone violation");
        assert!((v.distance_mm.unwrap() - 0.5).abs() < 1e-9);
        // Overlapping the circle zone.
        let rep = check(185.0, 90.0);
        assert!(kinds(&rep).contains(&ViolationKind::ForbiddenZoneViolation));
        // Clear of the circle zone by exactly 1.0 mm on its left.
        assert!(check(169.0, 90.0).valid);

        let mut bad = input.clone();
        bad.forbidden_zones = vec![
            ObstacleZone::Circle {
                center: [10.0, 10.0],
                radius: 1.0,
            };
            MAX_FORBIDDEN_ZONES + 1
        ];
        assert!(validate_input_spec(&bad).is_err());
        for zone in [
            ObstacleZone::Circle {
                center: [10.0, 10.0],
                radius: 0.0,
            },
            ObstacleZone::Circle {
                center: [f64::NAN, 10.0],
                radius: 2.0,
            },
            ObstacleZone::Circle {
                center: [2e7, 10.0],
                radius: 2.0,
            },
            ObstacleZone::Circle {
                center: [10.0, 10.0],
                radius: MAX_RADIUS * 2.0,
            },
            ObstacleZone::Polygon {
                vertices: vec![[0.0, 0.0], [0.0, 10.0], [10.0, 0.0]],
            },
            ObstacleZone::Polygon { vertices: vec![] },
        ] {
            bad.forbidden_zones = vec![zone.clone()];
            assert!(validate_input_spec(&bad).is_err(), "accepted {zone:?}");
            let rep = validate_exact(&bad, &OutputSpec::default());
            assert_eq!(kinds(&rep), vec![ViolationKind::SchemaError]);
        }
    }

    #[test]
    fn test_allowed_angle_windows_wrap_around_zero() {
        let windows = normalize_angle_windows(&[[357.0, 3.0]]).expect("wrapped window");
        assert!((windows[0].0 - 357f64.to_radians()).abs() < 1e-12);
        assert!((windows[0].1 - 6f64.to_radians()).abs() < 1e-12);
        let symmetric = normalize_angle_windows(&[[-3.0, 3.0]]).expect("signed window");
        assert!((symmetric[0].0 - windows[0].0).abs() < 1e-12);
        assert!((symmetric[0].1 - windows[0].1).abs() < 1e-12);
        assert!(angle_in_windows(0.0, &windows));
        assert!(angle_in_windows(2.9f64.to_radians(), &windows));
        assert!(angle_in_windows(-2.9f64.to_radians(), &windows));
        assert!(angle_in_windows(3f64.to_radians() + 0.5 * ANGLE_EPS_RAD, &windows));
        assert!(!angle_in_windows(3.1f64.to_radians(), &windows));
        assert!(!angle_in_windows(PI, &windows));
        assert!(angle_in_windows(PI, &normalize_angle_windows(&[[0.0, 360.0]]).unwrap()));

        for bad in [
            vec![],
            vec![[0.0, 1.0]; MAX_ANGLE_WINDOWS + 1],
            vec![[f64::NAN, 1.0]],
            vec![[-361.0, 0.0]],
            vec![[0.0, 721.0]],
            vec![[0.0, 400.0]],
            vec![[700.0, -300.0]],
        ] {
            assert!(normalize_angle_windows(&bad).is_err(), "accepted {bad:?}");
        }

        let bar = rect_ccw(40.0, 10.0);
        for window in [[357.0, 3.0], [-3.0, 3.0]] {
            let mut input = single_polygon_input(300.0, 300.0, "B", bar.clone());
            input.pieces[0].allowed_angles_deg = Some(vec![window]);
            assert!(validate_input_spec(&input).is_ok());
            let at = |deg: f64| {
                validate_exact(
                    &input,
                    &OutputSpec {
                        placements: vec![polygon_placement(
                            1,
                            "B",
                            rotate_poly(&bar, deg.to_radians(), 100.0, 100.0),
                        )],
                    },
                )
            };
            for ok_deg in [0.0, 2.0, -2.0, 358.0] {
                let rep = at(ok_deg);
                assert!(rep.valid, "{window:?} rejected {ok_deg} deg: {:?}", rep.violations);
            }
            for bad_deg in [5.0, -5.0, 90.0, 180.0] {
                let rep = at(bad_deg);
                assert_eq!(
                    kinds(&rep),
                    vec![ViolationKind::AngleConstraintViolation],
                    "{window:?} accepted {bad_deg} deg"
                );
            }
        }

        let mut bad_input = single_polygon_input(300.0, 300.0, "B", bar);
        bad_input.pieces[0].allowed_angles_deg = Some(vec![[0.0, 400.0]]);
        assert!(validate_input_spec(&bad_input).is_err());

        // Circles are rotation-invariant: windows are validated but not enforced.
        let circle_input = InputSpec {
            l: 100.0,
            w: 100.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "C".into(),
                quantity: 1,
                allowed_angles_deg: Some(vec![[10.0, 20.0]]),
                shape: PieceShape::Circle { radius: 5.0 },
            }],
        };
        let rep = validate_exact(
            &circle_input,
            &OutputSpec {
                placements: vec![Placement {
                    set_id: 1,
                    piece_id: "C".into(),
                    shape: PlacementShape::Circle { center: [50.0, 50.0] },
                }],
            },
        );
        assert!(rep.valid, "violations: {:?}", rep.violations);
    }

    #[test]
    fn test_reflected_symmetric_and_asymmetric_polygons_fail_rigid_fit() {
        let sq = rect_ccw(20.0, 20.0);
        let input_sq = InputSpec {
            l: 100.0,
            w: 100.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "S1".into(),
                quantity: 1,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: sq.clone(),
                },
            }],
        };
        let reflected_sq: Vec<[f64; 2]> = sq.iter().map(|&[x, y]| [y + 10.0, x + 10.0]).collect();
        let rep = validate_exact(
            &input_sq,
            &OutputSpec {
                placements: vec![Placement {
                    set_id: 1,
                    piece_id: "S1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: reflected_sq,
                    },
                }],
            },
        );
        assert!(!rep.valid);
        assert!(rep
            .violations
            .iter()
            .any(|v| v.kind == ViolationKind::RigidFitError));

        let l_shape = vec![
            [0.0, 0.0],
            [40.0, 0.0],
            [40.0, 10.0],
            [10.0, 10.0],
            [10.0, 30.0],
            [0.0, 30.0],
        ];
        let input_l = InputSpec {
            l: 200.0,
            w: 200.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "L1".into(),
                quantity: 1,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: l_shape.clone(),
                },
            }],
        };
        let reflected_l: Vec<[f64; 2]> = l_shape.iter().map(|&[x, y]| [50.0 - x, y + 10.0]).collect();
        let rep_l = validate_exact(
            &input_l,
            &OutputSpec {
                placements: vec![Placement {
                    set_id: 1,
                    piece_id: "L1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: reflected_l,
                    },
                }],
            },
        );
        assert!(!rep_l.valid);
        assert!(rep_l
            .violations
            .iter()
            .any(|v| v.kind == ViolationKind::RigidFitError));
    }

    #[test]
    fn test_collinear_vertex_polygon_pass_and_2e6_drift_fail() {
        let poly = vec![[0.0, 0.0], [15.0, 0.0], [30.0, 0.0], [30.0, 10.0], [0.0, 10.0]];
        let input = InputSpec {
            l: 100.0,
            w: 100.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "W1".into(),
                quantity: 1,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: poly.clone(),
                },
            }],
        };
        let valid_out = OutputSpec {
            placements: vec![Placement {
                set_id: 1,
                piece_id: "W1".into(),
                shape: PlacementShape::Polygon {
                    vertices: shift_poly(&poly, 10.0, 10.0),
                },
            }],
        };
        assert!(validate_exact(&input, &valid_out).valid);

        let mut drifted = shift_poly(&poly, 10.0, 10.0);
        drifted[1][1] += 2e-6;
        let bad_out = OutputSpec {
            placements: vec![Placement {
                set_id: 1,
                piece_id: "W1".into(),
                shape: PlacementShape::Polygon { vertices: drifted },
            }],
        };
        let rep = validate_exact(&input, &bad_out);
        assert!(!rep.valid);
        assert!(rep
            .violations
            .iter()
            .any(|v| v.kind == ViolationKind::RigidFitError));
    }

    #[test]
    fn test_concave_c_pocket_valid_vs_solid_interior_invalid() {
        let c_poly = vec![
            [0.0, 0.0],
            [100.0, 0.0],
            [100.0, 20.0],
            [20.0, 20.0],
            [20.0, 80.0],
            [100.0, 80.0],
            [100.0, 100.0],
            [0.0, 100.0],
        ];
        let input = InputSpec {
            l: 200.0,
            w: 200.0,
            forbidden_zones: Vec::new(),
            pieces: vec![
                PieceDef {
                    id: "C".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
                    shape: PieceShape::Polygon {
                        vertices: c_poly.clone(),
                    },
                },
                PieceDef {
                    id: "B".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
                    shape: PieceShape::Circle { radius: 10.0 },
                },
            ],
        };
        let ok_out = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "C".into(),
                    shape: PlacementShape::Polygon {
                        vertices: c_poly.clone(),
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "B".into(),
                    shape: PlacementShape::Circle {
                        center: [31.05, 50.0],
                    },
                },
            ],
        };
        let rep_ok = validate_exact(&input, &ok_out);
        assert!(rep_ok.valid, "violations: {:?}", rep_ok.violations);

        let bad_out = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "C".into(),
                    shape: PlacementShape::Polygon { vertices: c_poly },
                },
                Placement {
                    set_id: 1,
                    piece_id: "B".into(),
                    shape: PlacementShape::Circle {
                        center: [10.0, 50.0],
                    },
                },
            ],
        };
        let rep_bad = validate_exact(&input, &bad_out);
        assert!(!rep_bad.valid);
        let cv = rep_bad
            .violations
            .iter()
            .find(|v| v.kind == ViolationKind::ClearanceViolation)
            .expect("must detect solid containment overlap");
        assert_eq!(cv.distance_mm, Some(0.0));
    }

    #[test]
    fn test_analytical_circle_clearances_0_999998_fail_vs_1_000000_pass() {
        let input = InputSpec {
            l: 300.0,
            w: 200.0,
            forbidden_zones: Vec::new(),
            pieces: vec![
                PieceDef {
                    id: "C1".into(),
                    quantity: 2,
                    allowed_angles_deg: None,
                    shape: PieceShape::Circle { radius: 20.0 },
                },
                PieceDef {
                    id: "R1".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
                    shape: PieceShape::Polygon {
                        vertices: rect_ccw(30.0, 30.0),
                    },
                },
            ],
        };

        let pass_out = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "C1".into(),
                    shape: PlacementShape::Circle {
                        center: [20.0, 50.0],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "C1".into(),
                    shape: PlacementShape::Circle {
                        center: [61.0, 50.0],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "R1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: shift_poly(&rect_ccw(30.0, 30.0), 82.0, 35.0),
                    },
                },
            ],
        };
        let rep_pass = validate_exact(&input, &pass_out);
        assert!(rep_pass.valid, "violations: {:?}", rep_pass.violations);

        let fail_cc = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "C1".into(),
                    shape: PlacementShape::Circle {
                        center: [20.0, 50.0],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "C1".into(),
                    shape: PlacementShape::Circle {
                        center: [60.999998, 50.0],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "R1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: shift_poly(&rect_ccw(30.0, 30.0), 100.0, 35.0),
                    },
                },
            ],
        };
        assert!(!validate_exact(&input, &fail_cc).valid);

        let fail_pc = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "C1".into(),
                    shape: PlacementShape::Circle {
                        center: [20.0, 50.0],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "C1".into(),
                    shape: PlacementShape::Circle {
                        center: [62.0, 50.0],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "R1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: shift_poly(&rect_ccw(30.0, 30.0), 82.999998, 35.0),
                    },
                },
            ],
        };
        assert!(!validate_exact(&input, &fail_pc).valid);
    }

    #[test]
    fn test_sheet_boundary_touch_and_partial_set() {
        let input = InputSpec {
            l: 100.0,
            w: 50.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "R1".into(),
                quantity: 2,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: rect_ccw(20.0, 50.0),
                },
            }],
        };

        let pass_out = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "R1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: rect_ccw(20.0, 50.0),
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "R1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: shift_poly(&rect_ccw(20.0, 50.0), 21.0, 0.0),
                    },
                },
            ],
        };
        assert!(validate_exact(&input, &pass_out).valid);

        let oob_out = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "R1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: shift_poly(&rect_ccw(20.0, 50.0), -2e-6, 0.0),
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "R1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: shift_poly(&rect_ccw(20.0, 50.0), 22.0, 0.0),
                    },
                },
            ],
        };
        let rep_oob = validate_exact(&input, &oob_out);
        assert!(!rep_oob.valid);
        assert!(rep_oob
            .violations
            .iter()
            .any(|v| v.kind == ViolationKind::OutOfBounds));

        let partial_out = OutputSpec {
            placements: vec![Placement {
                set_id: 1,
                piece_id: "R1".into(),
                shape: PlacementShape::Polygon {
                    vertices: rect_ccw(20.0, 50.0),
                },
            }],
        };
        let rep_partial = validate_exact(&input, &partial_out);
        assert!(!rep_partial.valid);
        assert!(rep_partial
            .violations
            .iter()
            .any(|v| v.kind == ViolationKind::IncompleteSet));

        let rep_locked = validate_locked_placements(&input, &partial_out.placements);
        assert!(rep_locked.valid);
    }

    #[test]
    fn test_validate_exact_dense_200_pieces_96_vertices_fast() {
        // Synthetic 96-vertex star-like CCW polygon
        let m = 96;
        let mut poly = Vec::with_capacity(m);
        for i in 0..m {
            let ang = 2.0 * PI * (i as f64) / (m as f64);
            let r = if i % 4 == 0 { 16.0 } else { 20.0 };
            poly.push([22.0 + r * ang.cos(), 22.0 + r * ang.sin()]);
        }
        let input = InputSpec {
            l: 2000.0,
            w: 1000.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "P96".into(),
                quantity: 1,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: poly.clone(),
                },
            }],
        };
        let mut placements = Vec::with_capacity(200);
        let mut set_id = 1u32;
        for row in 0..10 {
            for col in 0..20 {
                // Tight 1.02 mm horizontal gap (< query_cutoff=1.05 mm) exercises EdgeBvh narrow-phase
                let dx = 10.0 + (col as f64) * 41.02;
                let dy = 10.0 + (row as f64) * 44.0;
                placements.push(Placement {
                    set_id,
                    piece_id: "P96".into(),
                    shape: PlacementShape::Polygon {
                        vertices: shift_poly(&poly, dx, dy),
                    },
                });
                set_id += 1;
            }
        }
        let output = OutputSpec { placements };
        let mut best_elapsed = std::time::Duration::MAX;
        let mut last_report = None;
        for _ in 0..3 {
            let t0 = Instant::now();
            let report = validate_exact(&input, &output);
            best_elapsed = best_elapsed.min(t0.elapsed());
            last_report = Some(report);
        }
        let report = last_report.unwrap();
        assert!(report.valid, "violations: {:?}", report.violations);
        assert_eq!(report.complete_sets, 200);
        if !cfg!(debug_assertions) {
            assert!(
                best_elapsed.as_millis() < 5,
                "release dense 200x96 validation took {:?} (expected < 5ms)",
                best_elapsed
            );
        }
    }
}
