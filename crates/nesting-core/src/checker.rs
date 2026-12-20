use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::PI;

use crate::geom::{
    circle_circle_distance_witness, is_simple_polygon, polygon_centroid_vertices, signed_area,
    Aabb, EdgeBvh,
};
use crate::model::{
    InputSpec, OutputSpec, PieceDef, PieceShape, Placement, PlacementShape, ValidationReport,
    Violation, ViolationKind, MAX_PIECE_TYPES, MAX_RADIUS, MAX_SHEET_DIM, MAX_TOTAL_QTY,
};

pub const EPS: f64 = 1e-6;
pub const MIN_GAP: f64 = 1.0;
pub const MAX_PLACEMENTS: usize = 20_000;
pub const MAX_VIOLATIONS: usize = 256;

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
    Ok(set_area)
}

pub fn procrustes_rigid_fit_so2(
    p: &[[f64; 2]],
    q: &[[f64; 2]],
) -> Result<(Vec<[f64; 2]>, f64, [f64; 2], f64), String> {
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
    for i in 0..p.len() {
        let px = p[i][0] - p_bar[0];
        let py = p[i][1] - p_bar[1];
        let rx = q_bar[0] + cos_t * px - sin_t * py;
        let ry = q_bar[1] + sin_t * px + cos_t * py;
        q_hat.push([rx, ry]);
        let err = (q[i][0] - rx).hypot(q[i][1] - ry);
        if !err.is_finite() || err > max_residual {
            max_residual = err;
        }
    }

    Ok((q_hat, max_residual, q_bar, theta))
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

fn validate_internal(
    input: &InputSpec,
    placements: &[Placement],
    require_complete_sets: bool,
) -> ValidationReport {
    let sheet_area = if input.l.is_finite() && input.w.is_finite() && input.l > 0.0 && input.w > 0.0
    {
        input.l * input.w
    } else {
        0.0
    };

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

    let piece_map: HashMap<&str, &PieceDef> = input
        .pieces
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect();

    let mut violations = Vec::new();
    let mut truncated = false;
    let mut has_violation = false;

    let mut set_counts: BTreeMap<u32, HashMap<&str, u32>> = BTreeMap::new();
    let mut items: Vec<ReconstructedItem> = Vec::with_capacity(placements.len());

    for (idx, placement) in placements.iter().enumerate() {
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

        let Some(&piece_def) = piece_map.get(placement.piece_id.as_str()) else {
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
            ) => match procrustes_rigid_fit_so2(p_verts, q_verts) {
                Ok((q_hat, max_residual, _, _)) => {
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
                                witness_a: q_verts.first().copied(),
                                witness_b: q_hat.first().copied(),
                                distance_mm: Some(max_residual),
                            },
                        );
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
                        center[0].clamp(r, (input.l - r).max(0.0)),
                        center[1].clamp(r, (input.w - r).max(0.0)),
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

    // Accelerated exact pairwise clearance validation (bounded grid <= 65_536 cells + EdgeBvh)
    let mut min_clearance: Option<f64> = None;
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
    validate_internal(input, &output.placements, true)
}

pub fn validate_locked_placements(input: &InputSpec, locked: &[Placement]) -> ValidationReport {
    validate_internal(input, locked, false)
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

    #[test]
    fn test_reflected_symmetric_and_asymmetric_polygons_fail_rigid_fit() {
        let sq = rect_ccw(20.0, 20.0);
        let input_sq = InputSpec {
            l: 100.0,
            w: 100.0,
            pieces: vec![PieceDef {
                id: "S1".into(),
                quantity: 1,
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
            pieces: vec![PieceDef {
                id: "L1".into(),
                quantity: 1,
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
            pieces: vec![PieceDef {
                id: "W1".into(),
                quantity: 1,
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
            pieces: vec![
                PieceDef {
                    id: "C".into(),
                    quantity: 1,
                    shape: PieceShape::Polygon {
                        vertices: c_poly.clone(),
                    },
                },
                PieceDef {
                    id: "B".into(),
                    quantity: 1,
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
            pieces: vec![
                PieceDef {
                    id: "C1".into(),
                    quantity: 2,
                    shape: PieceShape::Circle { radius: 20.0 },
                },
                PieceDef {
                    id: "R1".into(),
                    quantity: 1,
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
            pieces: vec![PieceDef {
                id: "R1".into(),
                quantity: 2,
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
            pieces: vec![PieceDef {
                id: "P96".into(),
                quantity: 1,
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
