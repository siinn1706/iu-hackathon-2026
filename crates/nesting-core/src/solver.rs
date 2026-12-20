use std::collections::{BTreeMap, HashMap};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rayon::prelude::*;

use crate::checker::{
    procrustes_rigid_fit_so2, validate_exact, validate_input_spec, validate_locked_placements,
    MAX_PLACEMENTS,
};
use crate::geom::{
    min_height_obb_angle, polygon_centroid_vertices, polygon_perimeter, signed_area, Aabb,
    CandRef, CandTemplate, EdgeBvh, SpatialIndex, SpatialShape,
};
use crate::model::{
    InputSpec, OutputSpec, PieceDef, PieceShape, Placement, PlacementShape, SolveError,
    SolveOutcome, SolveProgress, SolverConfig, ValidationReport,
};

pub const G_SAFE: f64 = 1.005;
pub const DEFAULT_DELTA_SHEET: f64 = 0.002;
const HARD_SEARCH_CAP_MS: u64 = 112_000;

#[derive(Debug, Clone)]
pub struct PoseTemplate {
    pub piece_idx: usize,
    pub local_vertices: Vec<[f64; 2]>,
    pub centroid_offset: [f64; 2],
    pub bvh: EdgeBvh,
    pub aabb_w: f64,
    pub aabb_h: f64,
    pub theta: f64,
    pub interval_idx: usize,
    pub is_circle: bool,
    pub radius: f64,
}

impl PoseTemplate {
    #[inline]
    fn as_cand_template(&self) -> CandTemplate<'_> {
        if self.is_circle {
            CandTemplate::Circle {
                radius: self.radius,
            }
        } else {
            CandTemplate::Polygon {
                local_vertices: &self.local_vertices,
                bvh: &self.bvh,
                aabb_w: self.aabb_w,
                aabb_h: self.aabb_h,
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct PiecePreprocess {
    pub piece_idx: usize,
    pub area: f64,
    pub perimeter: f64,
    pub obb_angle: f64,
    pub candidate_angles: Vec<(f64, f64)>,
    pub poses: Vec<PoseTemplate>,
    pub fast_pose_count: usize,
    pub p_bar: [f64; 2],
}

#[derive(Debug, Clone)]
struct PlacedInstance {
    set_id: u32,
    piece_idx: usize,
    pose_idx: usize,
    /// Origin (local AABB min) in sheet space
    ox: f64,
    oy: f64,
    /// Effective angle (may differ from poses[pose_idx].theta after continuous dtheta compaction)
    theta: f64,
    /// Centroid in sheet space
    cx: f64,
    cy: f64,
    spatial_id: usize,
    right_x: f64,
}

#[derive(Debug, Clone)]
struct PackingState {
    placed: Vec<PlacedInstance>,
    complete_sets: u32,
    l_used_unlocked: f64,
}

#[derive(Debug, Clone)]
struct LockedContext {
    placements: Vec<Placement>,
    obstacles: Vec<SpatialShape>,
    missing_items: Vec<(u32, usize)>, // (set_id, piece_idx) required to complete locked sets
    locked_set_count: u32,
    next_set_id: u32,
}

fn normalize_angle(theta: f64) -> f64 {
    let a = theta.rem_euclid(TAU);
    if (a - TAU).abs() < 1e-12 {
        0.0
    } else {
        a
    }
}

fn build_pose_template(
    piece: &PieceDef,
    piece_idx: usize,
    theta: f64,
    interval_idx: usize,
) -> PoseTemplate {
    match &piece.shape {
        PieceShape::Circle { radius } => PoseTemplate {
            piece_idx,
            local_vertices: Vec::new(),
            centroid_offset: [*radius, *radius],
            bvh: EdgeBvh::build(&[]),
            aabb_w: 2.0 * radius,
            aabb_h: 2.0 * radius,
            theta: 0.0,
            interval_idx,
            is_circle: true,
            radius: *radius,
        },
        PieceShape::Polygon { vertices } => {
            let p_bar = polygon_centroid_vertices(vertices);
            let t = normalize_angle(theta);
            let (s, c) = t.sin_cos();
            let mut rotated = Vec::with_capacity(vertices.len());
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for &[px, py] in vertices {
                let dx = px - p_bar[0];
                let dy = py - p_bar[1];
                let rx = c * dx - s * dy;
                let ry = s * dx + c * dy;
                min_x = min_x.min(rx);
                min_y = min_y.min(ry);
                max_x = max_x.max(rx);
                max_y = max_y.max(ry);
                rotated.push([rx, ry]);
            }
            for v in &mut rotated {
                v[0] -= min_x;
                v[1] -= min_y;
            }
            let bvh = EdgeBvh::build(&rotated);
            PoseTemplate {
                piece_idx,
                local_vertices: rotated,
                centroid_offset: [-min_x, -min_y],
                bvh,
                aabb_w: max_x - min_x,
                aabb_h: max_y - min_y,
                theta: t,
                interval_idx,
                is_circle: false,
                radius: 0.0,
            }
        }
    }
}

fn preprocess_pieces(
    input: &InputSpec,
    angle_overrides: Option<&[Vec<(f64, f64)>]>,
) -> Vec<PiecePreprocess> {
    input
        .pieces
        .iter()
        .enumerate()
        .map(|(idx, piece)| match &piece.shape {
            PieceShape::Circle { radius } => {
                let intervals = vec![(0.0, 0.0)];
                let poses = vec![build_pose_template(piece, idx, 0.0, 0)];
                PiecePreprocess {
                    piece_idx: idx,
                    area: PI * radius * radius,
                    perimeter: 2.0 * PI * radius,
                    obb_angle: 0.0,
                    candidate_angles: intervals,
                    poses,
                    fast_pose_count: 1,
                    p_bar: [0.0, 0.0],
                }
            }
            PieceShape::Polygon { vertices } => {
                let area = signed_area(vertices).abs();
                let perimeter = polygon_perimeter(vertices);
                let obb_angle = min_height_obb_angle(vertices);
                let p_bar = polygon_centroid_vertices(vertices);

                let intervals: Vec<(f64, f64)> = match angle_overrides.and_then(|o| o.get(idx)) {
                    Some(custom) if !custom.is_empty() => custom.clone(),
                    _ => vec![(0.0, TAU)],
                };

                let mut sampled: Vec<(f64, usize)> = Vec::new();
                let is_full_circle = intervals.len() == 1
                    && (intervals[0].1 - intervals[0].0) >= TAU - 1e-6;

                if is_full_circle {
                    // First 4 principal OBB-aligned angles (0, 180, 90, 270 deg) for fast Stage 1
                    let principal = [
                        obb_angle,
                        obb_angle + PI,
                        obb_angle + FRAC_PI_2,
                        obb_angle + 3.0 * FRAC_PI_2,
                    ];
                    for &a in &principal {
                        sampled.push((normalize_angle(a), 0));
                    }
                    // Also include raw cardinal 0/180/90/270 if distinct from OBB
                    for &a in &[0.0, PI, FRAC_PI_2, 3.0 * FRAC_PI_2] {
                        let na = normalize_angle(a);
                        if sampled.iter().all(|&(e, _)| angle_diff(e, na) > 0.03) {
                            sampled.push((na, 0));
                        }
                    }
                    let fast_count = sampled.len().min(6);
                    // Fill up to 16 evenly spaced angles around OBB for Stage 2 search
                    for k in 0..16 {
                        let a = normalize_angle(obb_angle + (k as f64) * (TAU / 16.0));
                        if sampled.iter().all(|&(e, _)| angle_diff(e, a) > 0.05) {
                            sampled.push((a, 0));
                        }
                    }
                    let poses: Vec<PoseTemplate> = sampled
                        .into_iter()
                        .map(|(a, iv)| build_pose_template(piece, idx, a, iv))
                        .collect();
                    PiecePreprocess {
                        piece_idx: idx,
                        area,
                        perimeter,
                        obb_angle,
                        candidate_angles: intervals,
                        fast_pose_count: fast_count.min(poses.len()),
                        poses,
                        p_bar,
                    }
                } else {
                    for (iv_idx, &(lo, hi)) in intervals.iter().enumerate() {
                        let span = (hi - lo).max(0.0);
                        if span <= 1e-9 {
                            sampled.push((normalize_angle(lo), iv_idx));
                        } else {
                            let steps = ((span / (TAU / 16.0)).ceil() as usize).clamp(1, 16);
                            for s in 0..=steps {
                                let a = lo + span * (s as f64) / (steps as f64);
                                sampled.push((normalize_angle(a), iv_idx));
                            }
                        }
                    }
                    let mut deduped: Vec<(f64, usize)> = Vec::new();
                    for (a, iv) in sampled {
                        if deduped.iter().all(|&(e, _)| angle_diff(e, a) > 1e-6) {
                            deduped.push((a, iv));
                        }
                    }
                    let poses: Vec<PoseTemplate> = deduped
                        .into_iter()
                        .map(|(a, iv)| build_pose_template(piece, idx, a, iv))
                        .collect();
                    let fast_count = poses.len();
                    PiecePreprocess {
                        piece_idx: idx,
                        area,
                        perimeter,
                        obb_angle,
                        candidate_angles: intervals,
                        fast_pose_count: fast_count,
                        poses,
                        p_bar,
                    }
                }
            }
        })
        .collect()
}

#[inline]
fn angle_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

fn synthesize_polygon_vertices(
    piece: &PieceDef,
    p_bar: [f64; 2],
    cx: f64,
    cy: f64,
    theta: f64,
) -> Vec<[f64; 2]> {
    let PieceShape::Polygon { vertices } = &piece.shape else {
        unreachable!()
    };
    let (s, c) = theta.sin_cos();
    vertices
        .iter()
        .map(|&[px, py]| {
            let dx = px - p_bar[0];
            let dy = py - p_bar[1];
            [cx + c * dx - s * dy, cy + s * dx + c * dy]
        })
        .collect()
}

fn instance_to_placement_and_shape(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    inst: &PlacedInstance,
) -> (Placement, SpatialShape) {
    let piece = &input.pieces[inst.piece_idx];
    match &piece.shape {
        PieceShape::Circle { radius } => {
            let center = [inst.cx, inst.cy];
            (
                Placement {
                    set_id: inst.set_id,
                    piece_id: piece.id.clone(),
                    shape: PlacementShape::Circle { center },
                },
                SpatialShape::circle(center, *radius),
            )
        }
        PieceShape::Polygon { .. } => {
            let verts =
                synthesize_polygon_vertices(piece, pre[inst.piece_idx].p_bar, inst.cx, inst.cy, inst.theta);
            (
                Placement {
                    set_id: inst.set_id,
                    piece_id: piece.id.clone(),
                    shape: PlacementShape::Polygon {
                        vertices: verts.clone(),
                    },
                },
                SpatialShape::polygon(verts),
            )
        }
    }
}

fn build_output_from_state(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    locked: &LockedContext,
    placed: &[PlacedInstance],
) -> OutputSpec {
    let mut placements = Vec::with_capacity(locked.placements.len() + placed.len());
    // Preserve exact user-locked Placement entries verbatim
    placements.extend(locked.placements.iter().cloned());
    for inst in placed {
        let (pl, _) = instance_to_placement_and_shape(input, pre, inst);
        placements.push(pl);
    }
    OutputSpec { placements }
}

fn build_locked_context(
    input: &InputSpec,
    locked_placements: &[Placement],
    extra_static_obstacles: &[SpatialShape],
) -> Result<LockedContext, SolveError> {
    if locked_placements.is_empty() && extra_static_obstacles.is_empty() {
        return Ok(LockedContext {
            placements: Vec::new(),
            obstacles: Vec::new(),
            missing_items: Vec::new(),
            locked_set_count: 0,
            next_set_id: 1,
        });
    }

    if !locked_placements.is_empty() {
        let rep = validate_locked_placements(input, locked_placements);
        if !rep.valid {
            return Err(SolveError::InvalidLockedPlacements(rep));
        }
    }

    let id_to_idx: HashMap<&str, usize> = input
        .pieces
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.as_str(), i))
        .collect();

    let mut obstacles = Vec::with_capacity(locked_placements.len() + extra_static_obstacles.len());
    obstacles.extend(extra_static_obstacles.iter().cloned());

    let mut set_counts: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut max_set_id: u32 = 0;

    for pl in locked_placements {
        max_set_id = max_set_id.max(pl.set_id);
        let piece_idx = id_to_idx[pl.piece_id.as_str()];
        let piece = &input.pieces[piece_idx];
        let counts = set_counts
            .entry(pl.set_id)
            .or_insert_with(|| vec![0u32; input.pieces.len()]);
        counts[piece_idx] += 1;

        match (&piece.shape, &pl.shape) {
            (PieceShape::Polygon { vertices: p_verts }, PlacementShape::Polygon { vertices: q_verts }) => {
                let (q_hat, _, _, _) = procrustes_rigid_fit_so2(p_verts, q_verts)
                    .map_err(|e| SolveError::InvalidInput(e))?;
                obstacles.push(SpatialShape::polygon(q_hat));
            }
            (PieceShape::Circle { radius }, PlacementShape::Circle { center }) => {
                obstacles.push(SpatialShape::circle(*center, *radius));
            }
            _ => unreachable!("already validated by validate_locked_placements"),
        }
    }

    let mut missing_items: Vec<(u32, usize)> = Vec::new();
    for (&set_id, counts) in &set_counts {
        for (piece_idx, piece) in input.pieces.iter().enumerate() {
            let have = counts[piece_idx];
            if have < piece.quantity {
                for _ in 0..(piece.quantity - have) {
                    missing_items.push((set_id, piece_idx));
                }
            }
        }
    }

    Ok(LockedContext {
        placements: locked_placements.to_vec(),
        obstacles,
        missing_items,
        locked_set_count: set_counts.len() as u32,
        next_set_id: max_set_id + 1,
    })
}

#[inline]
fn should_stop(deadline: Instant, cancel: Option<&AtomicBool>) -> bool {
    Instant::now() >= deadline || cancel.map_or(false, |c| c.load(Ordering::Relaxed))
}

fn create_spatial_index(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    locked: &LockedContext,
    strip_l: f64,
) -> SpatialIndex {
    let mean_dim = pre
        .iter()
        .map(|p| p.poses.first().map_or(100.0, |t| 0.5 * (t.aabb_w + t.aabb_h)))
        .sum::<f64>()
        / (pre.len().max(1) as f64);
    let mut index = SpatialIndex::new(strip_l.max(input.l), input.w, mean_dim);
    for obs in &locked.obstacles {
        index.insert_static_obstacle(obs.clone());
    }
    index
}

fn find_best_placement_for_piece(
    pre_piece: &PiecePreprocess,
    pose_limit: usize,
    pose_order: Option<&[usize]>,
    index: &SpatialIndex,
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max_sheet: f64,
    max_piece_area: f64,
    g_safe: f64,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<(usize, f64, f64, f64)> {
    // Returns (pose_idx, ox, oy, right_x)
    let mut best: Option<(f64, f64, usize, f64)> = None; // (right_x, oy, pose_idx, ox)
    let probe_pockets = pre_piece.area <= 0.55 * max_piece_area;

    let mut eval_count = 0usize;
    let default_indices: Vec<usize>;
    let indices: &[usize] = match pose_order {
        Some(custom) => custom,
        None => {
            default_indices = (0..pose_limit.min(pre_piece.poses.len())).collect();
            &default_indices
        }
    };

    for &pose_idx in indices {
        if pose_idx >= pre_piece.poses.len() {
            continue;
        }
        let tpl = &pre_piece.poses[pose_idx];
        let y_max = y_max_sheet - tpl.aabb_h;
        let eff_x_max = x_max - tpl.aabb_w;
        if y_max < y_min - 1e-9 || eff_x_max < x_min - 1e-9 {
            continue;
        }
        let y_max = y_max.max(y_min);
        let eff_x_max = eff_x_max.max(x_min);
        let cand_tpl = tpl.as_cand_template();

        // 1. Concave pocket probe for smaller pieces and circles
        if probe_pockets {
            let pocket_anchors = index.sample_concave_pocket_anchors(
                tpl.aabb_w,
                tpl.aabb_h,
                x_min,
                eff_x_max,
                y_min,
                y_max,
                g_safe,
            );
            for &[px, py] in &pocket_anchors {
                if !index.collides_at(&cand_tpl.at(px, py), g_safe) {
                    // Slide left inside pocket
                    let ox = index
                        .slide_left_exact(&cand_tpl, py, x_min, px, g_safe)
                        .unwrap_or(px);
                    let rx = ox + tpl.aabb_w;
                    let better = match best {
                        None => true,
                        Some((brx, by, _, _)) => {
                            rx < brx - 1e-6 || ((rx - brx).abs() <= 1e-6 && py < by)
                        }
                    };
                    if better {
                        best = Some((rx, py, pose_idx, ox));
                    }
                }
            }
        }

        // 2. Skyline Y-level contact-bracket left slide
        let y_levels = index.candidate_y_levels(tpl.aabb_h, y_min, y_max, g_safe);
        for &y in &y_levels {
            eval_count += 1;
            if eval_count % 16 == 0 && should_stop(deadline, cancel) {
                return best.map(|(rx, oy, pi, ox)| (pi, ox, oy, rx));
            }
            // Prune search right bound by current best right_x
            let local_x_max = match best {
                Some((brx, _, _, _)) => eff_x_max.min((brx - tpl.aabb_w).max(x_min)),
                None => eff_x_max,
            };
            if let Some(ox) = index.slide_left_exact(&cand_tpl, y, x_min, local_x_max, g_safe) {
                let rx = ox + tpl.aabb_w;
                let better = match best {
                    None => true,
                    Some((brx, by, _, _)) => {
                        rx < brx - 1e-6 || ((rx - brx).abs() <= 1e-6 && y < by)
                    }
                };
                if better {
                    best = Some((rx, y, pose_idx, ox));
                }
            }
        }
    }

    best.map(|(rx, oy, pi, ox)| (pi, ox, oy, rx))
}

#[derive(Clone, Copy)]
enum OrderingStrategy {
    AreaDesc,
    LengthDesc,
    HeightDesc,
    PerimeterDesc,
    ComplementaryPairs,
    CompactWidthFirst,
    SmallFirstPockets,
    SeededPerturbed(u64),
}

fn build_set_order(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    strategy: OrderingStrategy,
) -> Vec<(usize, Option<usize>)> {
    // Returns (piece_idx, preferred_pose_idx_hint)
    let mut items: Vec<(usize, usize)> = Vec::new();
    for (idx, piece) in input.pieces.iter().enumerate() {
        for copy in 0..piece.quantity as usize {
            items.push((idx, copy));
        }
    }

    match strategy {
        OrderingStrategy::AreaDesc => {
            items.sort_by(|&(a, _), &(b, _)| pre[b].area.total_cmp(&pre[a].area));
            items.into_iter().map(|(i, _)| (i, None)).collect()
        }
        OrderingStrategy::LengthDesc => {
            items.sort_by(|&(a, _), &(b, _)| {
                let wa = pre[a].poses[0].aabb_w.max(pre[a].poses[0].aabb_h);
                let wb = pre[b].poses[0].aabb_w.max(pre[b].poses[0].aabb_h);
                wb.total_cmp(&wa)
            });
            items.into_iter().map(|(i, _)| (i, None)).collect()
        }
        OrderingStrategy::HeightDesc => {
            items.sort_by(|&(a, _), &(b, _)| {
                let ha = pre[a].poses[0].aabb_h;
                let hb = pre[b].poses[0].aabb_h;
                hb.total_cmp(&ha)
            });
            items.into_iter().map(|(i, _)| (i, None)).collect()
        }
        OrderingStrategy::PerimeterDesc => {
            items.sort_by(|&(a, _), &(b, _)| pre[b].perimeter.total_cmp(&pre[a].perimeter));
            items.into_iter().map(|(i, _)| (i, None)).collect()
        }
        OrderingStrategy::ComplementaryPairs => {
            items.sort_by(|&(a, ca), &(b, cb)| {
                pre[b]
                    .area
                    .total_cmp(&pre[a].area)
                    .then_with(|| ca.cmp(&cb))
            });
            // Alternate 0° and 180° hint for paired pieces (e.g. left/right trouser legs)
            items
                .into_iter()
                .map(|(i, copy)| {
                    let hint = if pre[i].poses.len() >= 2 {
                        Some(copy % 2)
                    } else {
                        None
                    };
                    (i, hint)
                })
                .collect()
        }
        OrderingStrategy::CompactWidthFirst => {
            items.sort_by(|&(a, _), &(b, _)| {
                let wa = pre[a].poses[0].aabb_w;
                let wb = pre[b].poses[0].aabb_w;
                wb.total_cmp(&wa)
            });
            items.into_iter().map(|(i, _)| (i, None)).collect()
        }
        OrderingStrategy::SmallFirstPockets => {
            // Place large concave pieces first, then small pieces, then medium pieces
            let max_area = pre.iter().map(|p| p.area).fold(0.0_f64, f64::max);
            items.sort_by(|&(a, _), &(b, _)| {
                let rank = |idx: usize| -> (u8, f64) {
                    let pa = pre[idx].area;
                    if pa >= 0.45 * max_area {
                        (0, -pa)
                    } else if pa <= 0.15 * max_area {
                        (1, -pa)
                    } else {
                        (2, -pa)
                    }
                };
                let ra = rank(a);
                let rb = rank(b);
                ra.0.cmp(&rb.0).then_with(|| ra.1.total_cmp(&rb.1))
            });
            items.into_iter().map(|(i, _)| (i, None)).collect()
        }
        OrderingStrategy::SeededPerturbed(seed) => {
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut scored: Vec<(usize, f64)> = items
                .into_iter()
                .map(|(i, _)| {
                    let noise = 0.75 + 0.5 * rng.f64();
                    (i, pre[i].area * noise)
                })
                .collect();
            scored.sort_by(|a, b| b.1.total_cmp(&a.1));
            scored.into_iter().map(|(i, _)| (i, None)).collect()
        }
    }
}

fn pack_greedy_sets(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    locked: &LockedContext,
    strategy: OrderingStrategy,
    delta_sheet: f64,
    n_max: u32,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<PackingState> {
    let max_piece_area = pre.iter().map(|p| p.area).fold(0.0_f64, f64::max);
    let mut index = create_spatial_index(input, pre, locked, input.l);
    let mut committed: Vec<PlacedInstance> = Vec::new();
    let mut l_used_unlocked = 0.0_f64;

    // 1. Complete any partially locked sets FIRST inside [delta_sheet, L - delta_sheet]
    if !locked.missing_items.is_empty() {
        let mut missing = locked.missing_items.clone();
        missing.sort_by(|a, b| pre[b.1].area.total_cmp(&pre[a.1].area));
        for (set_id, piece_idx) in missing {
            if should_stop(deadline, cancel) {
                return None;
            }
            let pre_piece = &pre[piece_idx];
            let Some((pose_idx, ox, oy, rx)) = find_best_placement_for_piece(
                pre_piece,
                pre_piece.poses.len(),
                None,
                &index,
                delta_sheet,
                input.l - delta_sheet,
                delta_sheet,
                input.w - delta_sheet,
                max_piece_area,
                G_SAFE,
                deadline,
                cancel,
            ) else {
                return None;
            };
            let tpl = &pre_piece.poses[pose_idx];
            let cx = ox + tpl.centroid_offset[0];
            let cy = oy + tpl.centroid_offset[1];
            let mut inst = PlacedInstance {
                set_id,
                piece_idx,
                pose_idx,
                ox,
                oy,
                theta: tpl.theta,
                cx,
                cy,
                spatial_id: 0,
                right_x: rx,
            };
            let (_, shape) = instance_to_placement_and_shape(input, pre, &inst);
            inst.spatial_id = index.insert_piece(shape);
            l_used_unlocked = l_used_unlocked.max(rx);
            committed.push(inst);
        }
    }

    let mut complete_sets = locked.locked_set_count;
    let mut next_set_id = locked.next_set_id;
    let set_order = build_set_order(input, pre, strategy);

    // 2. Greedily pack complete sets until sheet overflows or n_max reached (in-place rollback, zero grid clones)
    while complete_sets < n_max {
        if should_stop(deadline, cancel) {
            break;
        }
        let saved_idx_len = index.len();
        let mut trial_items: Vec<PlacedInstance> = Vec::with_capacity(set_order.len());
        let mut trial_l_used = l_used_unlocked;
        let mut set_ok = true;

        for &(piece_idx, pose_hint) in &set_order {
            if should_stop(deadline, cancel) {
                set_ok = false;
                break;
            }
            let pre_piece = &pre[piece_idx];
            let mut custom_order = Vec::new();
            let pose_slice = if let Some(h) = pose_hint {
                custom_order.push(h);
                for k in 0..pre_piece.fast_pose_count.min(4) {
                    if k != h {
                        custom_order.push(k);
                    }
                }
                Some(custom_order.as_slice())
            } else {
                None
            };

            let Some((pose_idx, ox, oy, rx)) = find_best_placement_for_piece(
                pre_piece,
                pre_piece.fast_pose_count.min(4),
                pose_slice,
                &index,
                delta_sheet,
                input.l - delta_sheet,
                delta_sheet,
                input.w - delta_sheet,
                max_piece_area,
                G_SAFE,
                deadline,
                cancel,
            ) else {
                set_ok = false;
                break;
            };
            let tpl = &pre_piece.poses[pose_idx];
            let cx = ox + tpl.centroid_offset[0];
            let cy = oy + tpl.centroid_offset[1];
            let mut inst = PlacedInstance {
                set_id: next_set_id,
                piece_idx,
                pose_idx,
                ox,
                oy,
                theta: tpl.theta,
                cx,
                cy,
                spatial_id: 0,
                right_x: rx,
            };
            let (_, shape) = instance_to_placement_and_shape(input, pre, &inst);
            inst.spatial_id = index.insert_piece(shape);
            trial_l_used = trial_l_used.max(rx);
            trial_items.push(inst);
        }

        if set_ok {
            committed.extend(trial_items);
            l_used_unlocked = trial_l_used;
            complete_sets += 1;
            next_set_id += 1;
        } else {
            index.rollback_to(saved_idx_len);
            break;
        }
    }

    Some(PackingState {
        placed: committed,
        complete_sets,
        l_used_unlocked,
    })
}

/// High-`n` Periodic Super-Block Tiling Fast Path (`n_max > 40`, unlocked sheet).
/// Optimizes compact `1`-set and `2`-set super-blocks across vertical row subdivisions `m_y`,
/// replicates verified copies with `G_SAFE` pitch across the sheet in O(n), and packs extra
/// complete sets into the remaining right and top tail strips.
fn try_periodic_superblock_tiling(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    delta_sheet: f64,
    n_max: u32,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<PackingState> {
    let w_eff = input.w - 2.0 * delta_sheet;
    let l_eff = input.l - 2.0 * delta_sheet;
    if w_eff <= 0.0 || l_eff <= 0.0 {
        return None;
    }

    let min_piece_h = pre
        .iter()
        .map(|p| {
            p.poses
                .iter()
                .map(|t| t.aabb_h)
                .fold(f64::INFINITY, f64::min)
        })
        .fold(f64::INFINITY, f64::min)
        .max(1.0);
    let max_piece_area = pre.iter().map(|p| p.area).fold(0.0_f64, f64::max);
    let max_rows = (((w_eff + G_SAFE) / (min_piece_h + G_SAFE)).floor() as usize).clamp(1, 24);

    let set_order = build_set_order(input, pre, OrderingStrategy::ComplementaryPairs);
    let empty_locked = LockedContext {
        placements: Vec::new(),
        obstacles: Vec::new(),
        missing_items: Vec::new(),
        locked_set_count: 0,
        next_set_id: 1,
    };

    let mut row_cands: Vec<usize> = (1..=max_rows.min(6)).collect();
    if max_rows > 6 {
        row_cands.push(max_rows);
        row_cands.push((max_rows + 6) / 2);
    }
    row_cands.sort_unstable();
    row_cands.dedup();

    struct BlockCandidate {
        k_sets: u32,
        items: Vec<PlacedInstance>,
        bx: f64,
        by: f64,
        m_x: u32,
        m_y: u32,
        total_sets: u32,
        x_end: f64,
        task_idx: usize,
    }

    let remaining_ms = deadline.saturating_duration_since(Instant::now()).as_millis() as u64;
    // Always run lightweight k=1 (up to 4 row subdivisions) first to prevent k=2 contention
    // from starving short budgets (e.g. 250ms batch sweeps).
    let mut k1_tasks: Vec<(u32, usize)> = row_cands.iter().take(4).map(|&r| (1u32, r)).collect();
    if let Some(&last_r) = row_cands.last() {
        if !k1_tasks.iter().any(|&(_, r)| r == last_r) {
            k1_tasks.push((1u32, last_r));
        }
    }

    let eval_block = |(task_idx, (k_sets, target_rows)): (usize, (u32, usize))| -> Option<BlockCandidate> {
        if should_stop(deadline, cancel) {
            return None;
        }
        let h_sub = (w_eff - ((target_rows - 1) as f64) * G_SAFE) / (target_rows as f64);
        if h_sub < min_piece_h - 1e-6 {
            return None;
        }
        let mut idx = SpatialIndex::new(l_eff, h_sub.max(1.0), min_piece_h.max(32.0));
        let mut block_items = Vec::with_capacity(set_order.len() * (k_sets as usize));
        let mut max_x = 0.0_f64;
        let mut max_y = 0.0_f64;

        for local_set in 0..k_sets {
            for &(piece_idx, pose_hint) in &set_order {
                if should_stop(deadline, cancel) {
                    return None;
                }
                let pre_piece = &pre[piece_idx];
                let mut custom_order = Vec::new();
                let pose_slice = if let Some(h) = pose_hint {
                    custom_order.push(h);
                    for k in 0..pre_piece.fast_pose_count.min(4) {
                        if k != h {
                            custom_order.push(k);
                        }
                    }
                    Some(custom_order.as_slice())
                } else {
                    None
                };
                let (pose_idx, ox, oy, rx) = find_best_placement_for_piece(
                    pre_piece,
                    pre_piece.fast_pose_count.min(4),
                    pose_slice,
                    &idx,
                    0.0,
                    l_eff,
                    0.0,
                    h_sub,
                    max_piece_area,
                    G_SAFE,
                    deadline,
                    cancel,
                )?;
                let tpl = &pre_piece.poses[pose_idx];
                let cx = ox + tpl.centroid_offset[0];
                let cy = oy + tpl.centroid_offset[1];
                let mut inst = PlacedInstance {
                    set_id: local_set,
                    piece_idx,
                    pose_idx,
                    ox,
                    oy,
                    theta: tpl.theta,
                    cx,
                    cy,
                    spatial_id: 0,
                    right_x: rx,
                };
                let (_, shape) = instance_to_placement_and_shape(input, pre, &inst);
                let a = *shape.aabb();
                max_x = max_x.max(a.max_x);
                max_y = max_y.max(a.max_y);
                inst.spatial_id = idx.insert_piece(shape);
                block_items.push(inst);
            }
        }

        if max_x <= 0.0 || max_y <= 0.0 || max_x > l_eff || max_y > w_eff {
            return None;
        }
        let m_x = ((l_eff + G_SAFE) / (max_x + G_SAFE)).floor().max(0.0) as u32;
        let m_y = ((w_eff + G_SAFE) / (max_y + G_SAFE)).floor().max(0.0) as u32;
        let total_sets = k_sets.saturating_mul(m_x).saturating_mul(m_y).min(n_max);
        if total_sets == 0 {
            return None;
        }
        let x_end =
            delta_sheet + (m_x as f64) * max_x + ((m_x.saturating_sub(1)) as f64) * G_SAFE;
        Some(BlockCandidate {
            k_sets,
            items: block_items,
            bx: max_x,
            by: max_y,
            m_x,
            m_y,
            total_sets,
            x_end,
            task_idx,
        })
    };

    let mut candidates: Vec<BlockCandidate> = if remaining_ms <= 80 {
        k1_tasks
            .into_iter()
            .take(2)
            .enumerate()
            .filter_map(eval_block)
            .collect()
    } else {
        k1_tasks
            .into_par_iter()
            .enumerate()
            .filter_map(eval_block)
            .collect()
    };

    // Only attempt 2-set interlocking super-blocks when ample sub-budget remains (> 250 ms)
    let rem_after_k1 = deadline.saturating_duration_since(Instant::now()).as_millis() as u64;
    if n_max <= 150 && rem_after_k1 > 250 && !should_stop(deadline, cancel) {
        let k2_tasks: Vec<(u32, usize)> = row_cands.iter().take(3).map(|&r| (2u32, r)).collect();
        let k2_offset = candidates.len() + 10;
        let k2_cands: Vec<BlockCandidate> = k2_tasks
            .into_par_iter()
            .enumerate()
            .filter_map(|(i, t)| eval_block((k2_offset + i, t)))
            .collect();
        candidates.extend(k2_cands);
    }

    let best_block = candidates.into_iter().min_by(|a, b| {
        b.total_sets
            .cmp(&a.total_sets)
            .then_with(|| a.x_end.total_cmp(&b.x_end))
            .then_with(|| a.task_idx.cmp(&b.task_idx))
    });

    let block = best_block?;
    let pitch_x = block.bx + G_SAFE;
    let pitch_y = block.by + G_SAFE;

    let cap_items = (block.total_sets as usize)
        .saturating_mul(set_order.len())
        .min(MAX_PLACEMENTS);
    let mut placed = Vec::with_capacity(cap_items);
    let mut next_set_id = 1u32;
    let mut complete_sets = 0u32;
    let mut l_used = 0.0_f64;

    for col in 0..block.m_x {
        let tx = delta_sheet + (col as f64) * pitch_x;
        for row in 0..block.m_y {
            if complete_sets + block.k_sets > n_max {
                break;
            }
            let ty = delta_sheet + (row as f64) * pitch_y;
            let base_set_id = next_set_id;
            for item in &block.items {
                let ox = item.ox + tx;
                let oy = item.oy + ty;
                let cx = item.cx + tx;
                let cy = item.cy + ty;
                let rx = item.right_x + tx;
                l_used = l_used.max(rx);
                placed.push(PlacedInstance {
                    set_id: base_set_id + item.set_id,
                    piece_idx: item.piece_idx,
                    pose_idx: item.pose_idx,
                    ox,
                    oy,
                    theta: item.theta,
                    cx,
                    cy,
                    spatial_id: 0,
                    right_x: rx,
                });
            }
            next_set_id += block.k_sets;
            complete_sets += block.k_sets;
        }
    }

    // Tail-strip completion in remaining right strip [l_used + G_SAFE, L - delta_sheet]
    if complete_sets < n_max && !should_stop(deadline, cancel) {
        let tail_x_start = l_used + G_SAFE;
        if input.l - delta_sheet - tail_x_start >= min_piece_h {
            let mut tail_index = create_spatial_index(input, pre, &empty_locked, input.l);
            // Only insert rightmost column of tiled pieces as obstacles for fast tail check
            let cutoff_x = (l_used - block.bx - 2.0 * G_SAFE).max(0.0);
            for inst in &placed {
                if inst.right_x >= cutoff_x {
                    let (_, shape) = instance_to_placement_and_shape(input, pre, inst);
                    tail_index.insert_static_obstacle(shape);
                }
            }
            while complete_sets < n_max && !should_stop(deadline, cancel) {
                let saved_len = tail_index.len();
                let mut trial_items = Vec::with_capacity(set_order.len());
                let mut trial_l = l_used;
                let mut ok = true;
                for &(piece_idx, _) in &set_order {
                    if should_stop(deadline, cancel) {
                        ok = false;
                        break;
                    }
                    let pre_piece = &pre[piece_idx];
                    let Some((pose_idx, ox, oy, rx)) = find_best_placement_for_piece(
                        pre_piece,
                        pre_piece.fast_pose_count.min(4),
                        None,
                        &tail_index,
                        tail_x_start,
                        input.l - delta_sheet,
                        delta_sheet,
                        input.w - delta_sheet,
                        max_piece_area,
                        G_SAFE,
                        deadline,
                        cancel,
                    ) else {
                        ok = false;
                        break;
                    };
                    let tpl = &pre_piece.poses[pose_idx];
                    let cx = ox + tpl.centroid_offset[0];
                    let cy = oy + tpl.centroid_offset[1];
                    let mut inst = PlacedInstance {
                        set_id: next_set_id,
                        piece_idx,
                        pose_idx,
                        ox,
                        oy,
                        theta: tpl.theta,
                        cx,
                        cy,
                        spatial_id: 0,
                        right_x: rx,
                    };
                    let (_, shape) = instance_to_placement_and_shape(input, pre, &inst);
                    inst.spatial_id = tail_index.insert_piece(shape);
                    trial_l = trial_l.max(rx);
                    trial_items.push(inst);
                }
                if ok {
                    placed.extend(trial_items);
                    l_used = trial_l;
                    complete_sets += 1;
                    next_set_id += 1;
                } else {
                    tail_index.rollback_to(saved_len);
                    break;
                }
            }
        }
    }

    Some(PackingState {
        placed,
        complete_sets,
        l_used_unlocked: l_used,
    })
}

/// Evaluates an open-strip placement of a sequence of `(set_id, piece_idx, pose_idx_pref)` on `[0, +inf) x [0, W]`,
/// returning `(placed_instances, spatial_index, l_used_unlocked)`.
fn pack_open_strip_sequence(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    locked: &LockedContext,
    seq: &[(u32, usize, Option<usize>)],
    delta_sheet: f64,
    strip_cap: f64,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<(Vec<PlacedInstance>, SpatialIndex, f64)> {
    let max_piece_area = pre.iter().map(|p| p.area).fold(0.0_f64, f64::max);
    let mut index = create_spatial_index(input, pre, locked, strip_cap);
    let mut placed = Vec::with_capacity(seq.len());
    let mut l_used = 0.0_f64;

    for &(set_id, piece_idx, pref_pose) in seq {
        if should_stop(deadline, cancel) {
            return None;
        }
        let pre_piece = &pre[piece_idx];
        let mut custom_order = Vec::new();
        let pose_slice = if let Some(h) = pref_pose {
            let h = h % pre_piece.poses.len();
            custom_order.push(h);
            for k in 0..pre_piece.fast_pose_count.min(pre_piece.poses.len()) {
                if k != h {
                    custom_order.push(k);
                }
            }
            Some(custom_order.as_slice())
        } else {
            None
        };

        let (pose_idx, ox, oy, rx) = find_best_placement_for_piece(
            pre_piece,
            pre_piece.poses.len().min(8),
            pose_slice,
            &index,
            delta_sheet,
            strip_cap - delta_sheet,
            delta_sheet,
            input.w - delta_sheet,
            max_piece_area,
            G_SAFE,
            deadline,
            cancel,
        )?;
        let tpl = &pre_piece.poses[pose_idx];
        let cx = ox + tpl.centroid_offset[0];
        let cy = oy + tpl.centroid_offset[1];
        let mut inst = PlacedInstance {
            set_id,
            piece_idx,
            pose_idx,
            ox,
            oy,
            theta: tpl.theta,
            cx,
            cy,
            spatial_id: 0,
            right_x: rx,
        };
        let (_, shape) = instance_to_placement_and_shape(input, pre, &inst);
        inst.spatial_id = index.insert_piece(shape);
        l_used = l_used.max(rx);
        placed.push(inst);
    }

    Some((placed, index, l_used))
}

/// Centroid-pivoted coordinate-descent local compaction `(dx, dy, dtheta)` on bottleneck unlocked pieces,
/// respecting `PiecePreprocess::candidate_angles` intervals strictly (discrete point intervals disable `dtheta`).
fn local_compact_bottleneck(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    placed: &mut [PlacedInstance],
    index: &mut SpatialIndex,
    delta_sheet: f64,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> f64 {
    if placed.is_empty() {
        return 0.0;
    }

    // Sort indices by decreasing right_x (focus on rightmost bottleneck pieces)
    let mut order: Vec<usize> = (0..placed.len()).collect();
    order.sort_by(|&a, &b| placed[b].right_x.total_cmp(&placed[a].right_x));
    let focus_count = order.len().min(20);

    for _pass in 0..2 {
        let mut improved = false;
        for &idx in &order[..focus_count] {
            if should_stop(deadline, cancel) {
                break;
            }
            let inst = &placed[idx];
            let piece = &input.pieces[inst.piece_idx];
            let pre_piece = &pre[inst.piece_idx];
            let tpl = &pre_piece.poses[inst.pose_idx];
            let (iv_lo, iv_hi) = pre_piece.candidate_angles[tpl.interval_idx];
            let allow_dtheta = !tpl.is_circle && (iv_hi - iv_lo) > 1e-9;

            // Step 1: Leftward & vertical coordinate descent (dx, dy)
            let mut best_cx = inst.cx;
            let mut best_cy = inst.cy;
            let mut best_theta = inst.theta;
            let mut best_right = inst.right_x;
            let spatial_id = inst.spatial_id;

            for &step in &[2.0, 0.75, 0.25] {
                let deltas = [
                    (-step, 0.0),
                    (-step, step * 0.5),
                    (-step, -step * 0.5),
                    (0.0, -step),
                    (0.0, step),
                ];
                for (dx, dy) in deltas {
                    let ncx = best_cx + dx;
                    let ncy = best_cy + dy;
                    let valid_move = match &piece.shape {
                        PieceShape::Circle { radius } => {
                            let r = *radius;
                            if ncx - r < delta_sheet
                                || ncy - r < delta_sheet
                                || ncy + r > input.w - delta_sheet
                            {
                                None
                            } else {
                                let cand = CandRef::Circle {
                                    center: [ncx, ncy],
                                    radius: r,
                                };
                                if !index.collides_at_excluding(&cand, spatial_id, G_SAFE) {
                                    Some((ncx + r, SpatialShape::circle([ncx, ncy], r)))
                                } else {
                                    None
                                }
                            }
                        }
                        PieceShape::Polygon { .. } => {
                            let verts =
                                synthesize_polygon_vertices(piece, pre_piece.p_bar, ncx, ncy, best_theta);
                            let aabb = Aabb::from_polygon(&verts);
                            if aabb.min_x < delta_sheet
                                || aabb.min_y < delta_sheet
                                || aabb.max_y > input.w - delta_sheet
                            {
                                None
                            } else {
                                let bvh = EdgeBvh::build(&verts);
                                let cand = CandRef::Polygon {
                                    local_vertices: &verts,
                                    bvh: &bvh,
                                    local_w: aabb.width(),
                                    local_h: aabb.height(),
                                    offset: [0.0, 0.0],
                                };
                                // Note: verts already in world coords, so pass offset [0,0] with local_w/h shifted:
                                // Use world AABB check via explicit local-shifted vertices for CandRef
                                let local_v: Vec<[f64; 2]> = verts
                                    .iter()
                                    .map(|&[x, y]| [x - aabb.min_x, y - aabb.min_y])
                                    .collect();
                                let local_bvh = EdgeBvh::build(&local_v);
                                let _ = cand;
                                let world_cand = CandRef::Polygon {
                                    local_vertices: &local_v,
                                    bvh: &local_bvh,
                                    local_w: aabb.width(),
                                    local_h: aabb.height(),
                                    offset: [aabb.min_x, aabb.min_y],
                                };
                                if !index.collides_at_excluding(&world_cand, spatial_id, G_SAFE) {
                                    Some((aabb.max_x, SpatialShape::polygon(verts)))
                                } else {
                                    None
                                }
                            }
                        }
                    };
                    if let Some((new_right, new_shape)) = valid_move {
                        if new_right < best_right - 1e-4 {
                            best_cx = ncx;
                            best_cy = ncy;
                            best_right = new_right;
                            index.update_piece(spatial_id, new_shape);
                            improved = true;
                        }
                    }
                }
            }

            // Step 2: Centroid-pivoted micro-rotation dtheta (±3 deg) if interval permits
            if allow_dtheta {
                let dthetas = [0.0523599, -0.0523599, 0.0174533, -0.0174533]; // ±3°, ±1°
                for dth in dthetas {
                    let cand_theta = if (iv_hi - iv_lo) >= TAU - 1e-6 {
                        normalize_angle(best_theta + dth)
                    } else {
                        (best_theta + dth).clamp(iv_lo, iv_hi)
                    };
                    if (cand_theta - best_theta).abs() <= 1e-9 {
                        continue;
                    }
                    let verts =
                        synthesize_polygon_vertices(piece, pre_piece.p_bar, best_cx, best_cy, cand_theta);
                    let aabb = Aabb::from_polygon(&verts);
                    if aabb.max_x >= best_right - 1e-4 {
                        continue;
                    }
                    if aabb.min_x < delta_sheet
                        || aabb.min_y < delta_sheet
                        || aabb.max_y > input.w - delta_sheet
                    {
                        continue;
                    }
                    let local_v: Vec<[f64; 2]> = verts
                        .iter()
                        .map(|&[x, y]| [x - aabb.min_x, y - aabb.min_y])
                        .collect();
                    let local_bvh = EdgeBvh::build(&local_v);
                    let world_cand = CandRef::Polygon {
                        local_vertices: &local_v,
                        bvh: &local_bvh,
                        local_w: aabb.width(),
                        local_h: aabb.height(),
                        offset: [aabb.min_x, aabb.min_y],
                    };
                    if !index.collides_at_excluding(&world_cand, spatial_id, G_SAFE) {
                        best_theta = cand_theta;
                        best_right = aabb.max_x;
                        index.update_piece(spatial_id, SpatialShape::polygon(verts));
                        improved = true;
                    }
                }
            }

            let inst_mut = &mut placed[idx];
            inst_mut.cx = best_cx;
            inst_mut.cy = best_cy;
            inst_mut.theta = best_theta;
            inst_mut.right_x = best_right;
        }
        if !improved {
            break;
        }
    }

    placed
        .iter()
        .map(|p| p.right_x)
        .fold(0.0_f64, f64::max)
}

fn verify_candidate_roundtrip(
    input: &InputSpec,
    candidate: OutputSpec,
) -> Option<(OutputSpec, ValidationReport)> {
    let rt = candidate.roundtrip_12().ok()?;
    let report = validate_exact(input, &rt);
    if report.valid {
        Some((rt, report))
    } else {
        None
    }
}

pub fn solve_baseline(input: &InputSpec) -> Result<SolveOutcome, SolveError> {
    let cfg = SolverConfig {
        preset: crate::model::BudgetPreset::Fast5s,
        timeout_ms: Some(1_000),
        seed: 42,
        early_stop: true,
        locked_placements: Vec::new(),
    };
    solve_with_callback(input, &cfg, None, |_| {})
}

pub fn solve_with_callback<F>(
    input: &InputSpec,
    config: &SolverConfig,
    cancel: Option<&AtomicBool>,
    on_progress: F,
) -> Result<SolveOutcome, SolveError>
where
    F: FnMut(SolveProgress),
{
    solve_with_seam(input, config, cancel, &[], None, on_progress)
}

pub(crate) fn solve_with_seam<F>(
    input: &InputSpec,
    config: &SolverConfig,
    cancel: Option<&AtomicBool>,
    extra_static_obstacles: &[SpatialShape],
    angle_overrides: Option<&[Vec<(f64, f64)>]>,
    mut on_progress: F,
) -> Result<SolveOutcome, SolveError>
where
    F: FnMut(SolveProgress),
{
    let start = Instant::now();
    let set_area = validate_input_spec(input).map_err(SolveError::InvalidInput)?;
    let sheet_area = input.l * input.w;
    let n_max = (sheet_area / set_area).floor().max(0.0) as u32;

    let locked = build_locked_context(input, &config.locked_placements, extra_static_obstacles)?;
    let pieces_per_set: usize = input
        .pieces
        .iter()
        .map(|p| p.quantity as usize)
        .sum::<usize>()
        .max(1);
    let n_cap = n_max.min((MAX_PLACEMENTS / pieces_per_set) as u32);

    let budget_ms = config.effective_timeout_ms();
    let search_ms = if budget_ms > HARD_SEARCH_CAP_MS {
        HARD_SEARCH_CAP_MS
    } else {
        budget_ms.saturating_sub(25).max(10)
    };
    let deadline = start + Duration::from_millis(search_ms);

    let pre = preprocess_pieces(input, angle_overrides);

    // Check immediate cancellation before starting search
    if cancel.map_or(false, |c| c.load(Ordering::Relaxed)) {
        if !locked.missing_items.is_empty() {
            return Err(SolveError::UncompletableLockedSets(
                "cancelled before completing locked sets".to_string(),
            ));
        }
        let fallback = build_output_from_state(input, &pre, &locked, &[]);
        let (out, rep) = verify_candidate_roundtrip(input, fallback).unwrap_or_else(|| {
            let empty = OutputSpec::default();
            let rep = validate_exact(input, &empty);
            (empty, rep)
        });
        return Ok(SolveOutcome {
            output: out,
            report: rep,
            elapsed_ms: start.elapsed().as_millis() as u64,
        });
    }

    // Track best verified solution
    let mut best_output: Option<OutputSpec> = None;
    let mut best_report: Option<ValidationReport> = None;
    let mut best_state: Option<PackingState> = None;
    let mut best_delta = DEFAULT_DELTA_SHEET;

    let try_promote = |state: PackingState,
                           delta_used: f64,
                           best_output: &mut Option<OutputSpec>,
                           best_report: &mut Option<ValidationReport>,
                           best_state: &mut Option<PackingState>,
                           best_delta: &mut f64,
                           on_progress: &mut F| {
        let cur_n = best_report.as_ref().map_or(0, |r| r.complete_sets);
        let cur_l = best_state
            .as_ref()
            .map_or(f64::INFINITY, |s| s.l_used_unlocked);
        let potentially_better = best_report.is_none()
            || state.complete_sets > cur_n
            || (state.complete_sets == cur_n && state.l_used_unlocked < cur_l - 0.5);
        if !potentially_better {
            return;
        }
        let cand_output = build_output_from_state(input, &pre, &locked, &state.placed);
        if let Some((verified_out, verified_rep)) = verify_candidate_roundtrip(input, cand_output) {
            let better = best_report.is_none()
                || verified_rep.complete_sets > cur_n
                || (verified_rep.complete_sets == cur_n && state.l_used_unlocked < cur_l - 0.5);
            if better {
                let progress = SolveProgress {
                    complete_sets: verified_rep.complete_sets,
                    n_max,
                    wasted_area_mm2: verified_rep.wasted_area_mm2,
                    utilization_pct: verified_rep.utilization_pct,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                    strip_length_mm: state.l_used_unlocked,
                    best_output: verified_out.clone(),
                    validation_report: verified_rep.clone(),
                };
                *best_output = Some(verified_out);
                *best_report = Some(verified_rep);
                *best_state = Some(state);
                *best_delta = delta_used;
                on_progress(progress);
            }
        }
    };

    // Periodic Super-Block Tiling Fast Path: k=1 runs cleanly in parallel (<= 5 tasks) before
    // optional k=2, with generous short-budget allocation so 250ms sweeps finish k=1 without starvation.
    if n_cap >= 3 && locked.placements.is_empty() && locked.obstacles.is_empty() {
        let sb_ms = if search_ms <= 600 {
            (search_ms * 4 / 5).min(search_ms)
        } else {
            (search_ms / 3).clamp(250, 900).min(search_ms)
        };
        let sb_deadline = deadline.min(start + Duration::from_millis(sb_ms));
        for &delta in &[DEFAULT_DELTA_SHEET, 0.0] {
            if let Some(tiled) =
                try_periodic_superblock_tiling(input, &pre, delta, n_cap, sb_deadline, cancel)
            {
                try_promote(
                    tiled,
                    delta,
                    &mut best_output,
                    &mut best_report,
                    &mut best_state,
                    &mut best_delta,
                    &mut on_progress,
                );
                if best_report.as_ref().map_or(0, |r| r.complete_sets) > 0 {
                    break;
                }
            }
        }
    }

    // Fast sequential early check when n_cap == 1 (avoids rayon thread-pool contention overhead)
    if n_cap == 1 && !should_stop(deadline, cancel) {
        for &delta in &[DEFAULT_DELTA_SHEET, 1e-5, 0.0] {
            if let Some(st) = pack_greedy_sets(
                input,
                &pre,
                &locked,
                OrderingStrategy::AreaDesc,
                delta,
                1,
                deadline,
                cancel,
            ) {
                try_promote(
                    st,
                    delta,
                    &mut best_output,
                    &mut best_report,
                    &mut best_state,
                    &mut best_delta,
                    &mut on_progress,
                );
                if best_report.as_ref().map_or(0, |r| r.complete_sets) == 1 {
                    break;
                }
            }
        }
    }

    // Early exit if periodic tiling or n_cap==1 already hit upper bound
    if best_report.as_ref().map_or(0, |r| r.complete_sets) < n_cap
        && !should_stop(deadline, cancel)
    {
        // Stage 1: Parallel Portfolio over 8 heuristic orderings (deterministic barrier reduction)
        let strategies = [
            OrderingStrategy::AreaDesc,
            OrderingStrategy::LengthDesc,
            OrderingStrategy::HeightDesc,
            OrderingStrategy::PerimeterDesc,
            OrderingStrategy::ComplementaryPairs,
            OrderingStrategy::CompactWidthFirst,
            OrderingStrategy::SmallFirstPockets,
            OrderingStrategy::SeededPerturbed(config.seed ^ 0x9E37_79B9_7F4A_7C15),
        ];

        // Skip slow O(M^2) full-sheet greedy Stage 1 when superblock already packed >= 20 sets under short budget
        let skip_full_greedy = n_cap > 25
            && best_report.as_ref().map_or(0, |r| r.complete_sets) >= 20
            && budget_ms <= 1_000;

        if !skip_full_greedy {
            let mut try_insets = vec![DEFAULT_DELTA_SHEET];
            let near_exact_fit = pre.iter().any(|p| {
                p.poses.iter().any(|t| {
                    t.aabb_h >= input.w - 0.02 || t.aabb_w >= input.l - 0.02
                })
            });
            if near_exact_fit {
                try_insets.push(1e-5);
                try_insets.push(0.0);
            }

            let mut tried_zero = try_insets.contains(&0.0);
            for delta in try_insets {
                let results: Vec<(usize, Option<PackingState>)> = if search_ms <= 80 {
                    vec![(
                        0,
                        pack_greedy_sets(
                            input,
                            &pre,
                            &locked,
                            OrderingStrategy::AreaDesc,
                            delta,
                            n_cap,
                            deadline,
                            cancel,
                        ),
                    )]
                } else {
                    strategies
                        .par_iter()
                        .enumerate()
                        .map(|(worker_id, &strat)| {
                            let st = pack_greedy_sets(
                                input, &pre, &locked, strat, delta, n_cap, deadline, cancel,
                            );
                            (worker_id, st)
                        })
                        .collect()
                };

                let best_stage1 = results
                    .into_iter()
                    .filter_map(|(wid, st)| st.map(|s| (wid, s)))
                    .min_by(|(wa, sa), (wb, sb)| {
                        sb.complete_sets
                            .cmp(&sa.complete_sets)
                            .then_with(|| sa.l_used_unlocked.total_cmp(&sb.l_used_unlocked))
                            .then_with(|| wa.cmp(wb))
                    });

                if let Some((_, st)) = best_stage1 {
                    try_promote(
                        st,
                        delta,
                        &mut best_output,
                        &mut best_report,
                        &mut best_state,
                        &mut best_delta,
                        &mut on_progress,
                    );
                }
                if best_report.as_ref().map_or(0, |r| r.complete_sets) >= n_cap {
                    break;
                }
            }

            if !tried_zero
                && (best_report.is_none()
                    || best_report.as_ref().map_or(0, |r| r.complete_sets) == 0)
                && !should_stop(deadline, cancel)
            {
                tried_zero = true;
                let _ = tried_zero;
                if let Some(st) = pack_greedy_sets(
                    input,
                    &pre,
                    &locked,
                    OrderingStrategy::AreaDesc,
                    0.0,
                    n_cap,
                    deadline,
                    cancel,
                ) {
                    try_promote(
                        st,
                        0.0,
                        &mut best_output,
                        &mut best_report,
                        &mut best_state,
                        &mut best_delta,
                        &mut on_progress,
                    );
                }
            }
        }
    }

    // If locked sets had missing pieces and we still failed to produce a valid completion, return explicit error
    if !locked.missing_items.is_empty() && best_report.is_none() {
        return Err(SolveError::UncompletableLockedSets(
            "could not place remaining pieces of partially locked sets within sheet bounds"
                .to_string(),
        ));
    }

    // Stage 2: Anytime Target-(n_best + 1) Strip Minimization Loop (LNS + SA + Centroid Compaction)
    let cur_n_init = best_report.as_ref().map_or(0, |r| r.complete_sets);
    if cur_n_init < n_cap
        && cur_n_init < 50
        && !should_stop(deadline, cancel)
    {
        let mut n_best = cur_n_init;
        let mut plateau_epochs = 0u32;
        let mut best_strip_for_target = f64::INFINITY;
        let mut epoch: u64 = 0;

        let base_set_order = build_set_order(input, &pre, OrderingStrategy::AreaDesc);

        while n_best < n_cap && !should_stop(deadline, cancel) {
            let n_target = n_best + 1;
            let extra_sets_needed = n_target.saturating_sub(locked.locked_set_count);

            // Build canonical target sequence (missing locked pieces + extra_sets_needed complete sets)
            let mut base_seq: Vec<(u32, usize, Option<usize>)> = Vec::new();
            for &(sid, pidx) in &locked.missing_items {
                base_seq.push((sid, pidx, None));
            }
            for s_off in 0..extra_sets_needed {
                let sid = locked.next_set_id + s_off;
                for &(pidx, hint) in &base_set_order {
                    base_seq.push((sid, pidx, hint));
                }
            }

            let num_workers = rayon::current_num_threads().clamp(2, 8);
            let strip_cap = (input.l * 2.25).max(input.l + 1000.0);
            let delta = best_delta;

            let epoch_results: Vec<(usize, Option<(Vec<PlacedInstance>, f64)>)> = (0..num_workers)
                .into_par_iter()
                .map(|wid| {
                    let worker_seed = config
                        .seed
                        .wrapping_add(epoch.wrapping_mul(0x517C_C1B7_2722_0A95))
                        .wrapping_add((wid as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    let mut rng = fastrand::Rng::with_seed(worker_seed);
                    let mut seq = base_seq.clone();

                    // Interleaved multi-set perturbation (Ruin-and-Recreate + SA swaps & pose mutations)
                    if wid % 3 == 0 {
                        // Interleave piece types across set boundaries for complementary packing
                        seq.sort_by(|a, b| {
                            pre[b.1]
                                .area
                                .total_cmp(&pre[a.1].area)
                                .then_with(|| a.0.cmp(&b.0))
                        });
                    }
                    let swaps = (seq.len() / 3).clamp(2, 16);
                    for _ in 0..swaps {
                        if seq.len() >= 2 {
                            let i = rng.usize(0..seq.len());
                            let j = rng.usize(0..seq.len());
                            seq.swap(i, j);
                        }
                    }
                    // Mutate preferred angles (using full 16-angle bank!)
                    for item in &mut seq {
                        if rng.u8(0..100) < 35 {
                            let pose_cnt = pre[item.1].poses.len();
                            if pose_cnt > 1 {
                                item.2 = Some(rng.usize(0..pose_cnt));
                            }
                        }
                    }

                    let (mut placed, mut idx, mut l_used) = match pack_open_strip_sequence(
                        input, &pre, &locked, &seq, delta, strip_cap, deadline, cancel,
                    ) {
                        Some(res) => res,
                        None => return (wid, None),
                    };

                    // Continuous local compaction when close to fitting sheet length L
                    if l_used > input.l - delta && l_used <= input.l * 1.08 && !should_stop(deadline, cancel)
                    {
                        l_used = local_compact_bottleneck(
                            input,
                            &pre,
                            &mut placed,
                            &mut idx,
                            delta,
                            deadline,
                            cancel,
                        );
                    }

                    (wid, Some((placed, l_used)))
                })
                .collect();

            // Deterministic barrier reduction across workers
            let best_worker = epoch_results
                .into_iter()
                .filter_map(|(wid, opt)| opt.map(|(pl, lu)| (wid, pl, lu)))
                .min_by(|(wa, _, la), (wb, _, lb)| la.total_cmp(lb).then_with(|| wa.cmp(wb)));

            if let Some((_, placed, l_used)) = best_worker {
                if l_used <= input.l - delta + 1e-9 {
                    let st = PackingState {
                        placed,
                        complete_sets: n_target,
                        l_used_unlocked: l_used,
                    };
                    try_promote(
                        st,
                        delta,
                        &mut best_output,
                        &mut best_report,
                        &mut best_state,
                        &mut best_delta,
                        &mut on_progress,
                    );
                    let new_n = best_report.as_ref().map_or(0, |r| r.complete_sets);
                    if new_n > n_best {
                        n_best = new_n;
                        best_strip_for_target = f64::INFINITY;
                        plateau_epochs = 0;
                        epoch += 1;
                        continue;
                    }
                }

                if l_used < best_strip_for_target - 0.5 {
                    best_strip_for_target = l_used;
                    plateau_epochs = 0;
                } else {
                    plateau_epochs += 1;
                }
            } else {
                plateau_epochs += 1;
            }

            if config.early_stop && plateau_epochs >= 6 && n_best >= 1 {
                break;
            }
            epoch += 1;
        }
    }

    let (final_output, final_report) = match (best_output, best_report) {
        (Some(out), Some(rep)) if rep.valid => (out, rep),
        _ => {
            if !locked.missing_items.is_empty() {
                return Err(SolveError::UncompletableLockedSets(
                    "unable to validate completion for locked sets".to_string(),
                ));
            }
            // Preserve valid user-locked complete sets if deadline/cancel hit before Stage 1 promoted
            if !locked.placements.is_empty() {
                let locked_only = build_output_from_state(input, &pre, &locked, &[]);
                if let Some((out, rep)) = verify_candidate_roundtrip(input, locked_only) {
                    (out, rep)
                } else {
                    let empty = OutputSpec::default();
                    let rep = validate_exact(input, &empty);
                    (empty, rep)
                }
            } else {
                let empty = OutputSpec::default();
                let rep = validate_exact(input, &empty);
                (empty, rep)
            }
        }
    };

    Ok(SolveOutcome {
        output: final_output,
        report: final_report,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::BudgetPreset;

    fn rect_ccw(w: f64, h: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
    }

    #[test]
    fn test_anytime_beats_or_equals_baseline() {
        let raw = include_str!("../tests/fixtures/sample_trouser_and_circle.json");
        let input: InputSpec = serde_json::from_str(raw).expect("parse sample fixture");
        let base = solve_baseline(&input).expect("baseline");

        let cfg = SolverConfig {
            preset: BudgetPreset::Fast5s,
            timeout_ms: Some(1500),
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        };
        let mut progress_count = 0usize;
        let outcome = solve_with_callback(&input, &cfg, None, |p| {
            assert!(p.validation_report.valid);
            progress_count += 1;
        })
        .expect("anytime solve");

        assert!(outcome.report.valid);
        assert!(progress_count >= 1);
        assert!(
            outcome.report.complete_sets >= base.report.complete_sets,
            "anytime ({}) should match or beat baseline ({})",
            outcome.report.complete_sets,
            base.report.complete_sets
        );
    }

    #[test]
    fn test_early_exit_on_n_max() {
        // Exact-fit sheet L=100, W=50 with single 100x50 piece -> n_max = 1
        let input = InputSpec {
            l: 100.0,
            w: 50.0,
            pieces: vec![PieceDef {
                id: "EXACT".into(),
                quantity: 1,
                shape: PieceShape::Polygon {
                    vertices: rect_ccw(100.0, 50.0),
                },
            }],
        };
        let cfg = SolverConfig {
            preset: BudgetPreset::Balanced30s,
            timeout_ms: Some(30_000),
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        };
        let outcome = solve_with_callback(&input, &cfg, None, |_| {}).expect("solve exact fit");
        assert!(outcome.report.valid, "{:?}", outcome.report.violations);
        assert_eq!(outcome.report.complete_sets, 1);
        assert_eq!(outcome.report.n_max, 1);
        assert!(
            outcome.elapsed_ms < 200,
            "expected early exit < 200ms on n_max=1, took {}ms",
            outcome.elapsed_ms
        );
    }

    #[test]
    fn test_cancellation_and_deadline_cap() {
        let raw = include_str!("../tests/fixtures/sample_trouser_and_circle.json");
        let input: InputSpec = serde_json::from_str(raw).expect("parse");

        // Pre-cancelled flag returns immediately with valid empty fallback
        let cancel = AtomicBool::new(true);
        let cfg = SolverConfig {
            preset: BudgetPreset::Max115s,
            timeout_ms: Some(30_000),
            seed: 42,
            early_stop: false,
            locked_placements: Vec::new(),
        };
        let t0 = Instant::now();
        let outcome = solve_with_callback(&input, &cfg, Some(&cancel), |_| {}).expect("cancelled");
        assert!(outcome.report.valid);
        assert!(t0.elapsed().as_millis() < 100);

        // Tight 50ms timeout terminates promptly with valid output
        let cfg_short = SolverConfig {
            preset: BudgetPreset::Custom,
            timeout_ms: Some(50),
            seed: 42,
            early_stop: false,
            locked_placements: Vec::new(),
        };
        let t1 = Instant::now();
        let outcome_short =
            solve_with_callback(&input, &cfg_short, None, |_| {}).expect("short timeout");
        assert!(outcome_short.report.valid);
        assert!(
            t1.elapsed().as_millis() < 400,
            "tight 50ms budget overran excessively: {:?}",
            t1.elapsed()
        );
    }

    #[test]
    fn test_hitl_locked_partial_set_completion() {
        let input = InputSpec {
            l: 300.0,
            w: 150.0,
            pieces: vec![
                PieceDef {
                    id: "A".into(),
                    quantity: 2,
                    shape: PieceShape::Polygon {
                        vertices: rect_ccw(50.0, 40.0),
                    },
                },
                PieceDef {
                    id: "B".into(),
                    quantity: 1,
                    shape: PieceShape::Circle { radius: 20.0 },
                },
            ],
        };

        // Lock 2 pieces of set_id = 2, including one touching right boundary x = 300.0
        let locked_a = Placement {
            set_id: 2,
            piece_id: "A".into(),
            shape: PlacementShape::Polygon {
                vertices: vec![
                    [250.0, 10.0],
                    [300.0, 10.0],
                    [300.0, 50.0],
                    [250.0, 50.0],
                ],
            },
        };
        let locked_b = Placement {
            set_id: 2,
            piece_id: "B".into(),
            shape: PlacementShape::Circle {
                center: [270.0, 120.0],
            },
        };

        let cfg = SolverConfig {
            preset: BudgetPreset::Fast5s,
            timeout_ms: Some(800),
            seed: 42,
            early_stop: true,
            locked_placements: vec![locked_a.clone(), locked_b.clone()],
        };
        let outcome = solve_with_callback(&input, &cfg, None, |_| {}).expect("HITL solve");
        assert!(outcome.report.valid, "{:?}", outcome.report.violations);
        assert!(
            outcome.report.complete_sets >= 2,
            "should complete locked set 2 and pack extra sets starting at set_id=3"
        );

        // Verify locked poses preserved verbatim within <= 1e-9 mm
        let found_locked_a = outcome.output.placements.iter().any(|p| {
            p.set_id == 2
                && p.piece_id == "A"
                && match &p.shape {
                    PlacementShape::Polygon { vertices } => {
                        (vertices[0][0] - 250.0).abs() <= 1e-9
                            && (vertices[1][0] - 300.0).abs() <= 1e-9
                    }
                    _ => false,
                }
        });
        assert!(found_locked_a, "locked polygon pose must be preserved");
        let found_set_3 = outcome.output.placements.iter().any(|p| p.set_id == 3);
        assert!(found_set_3, "new complete sets must start at max_locked_set_id + 1 (3)");

        // Over-quantity lock must return Err(SolveError::InvalidLockedPlacements) without underflow panic
        let over_cfg = SolverConfig {
            locked_placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "B".into(),
                    shape: PlacementShape::Circle {
                        center: [30.0, 30.0],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "B".into(),
                    shape: PlacementShape::Circle {
                        center: [90.0, 30.0],
                    },
                },
            ],
            ..cfg
        };
        let err = solve_with_callback(&input, &over_cfg, None, |_| {}).unwrap_err();
        assert!(matches!(err, SolveError::InvalidLockedPlacements(_)));
    }

    #[test]
    fn test_locked_obstacle_and_restricted_angle_seam() {
        let poly = vec![[0.0, 0.0], [80.0, 0.0], [80.0, 20.0], [20.0, 20.0], [20.0, 40.0], [0.0, 40.0]];
        let input = InputSpec {
            l: 300.0,
            w: 150.0,
            pieces: vec![PieceDef {
                id: "GRAIN".into(),
                quantity: 1,
                shape: PieceShape::Polygon {
                    vertices: poly.clone(),
                },
            }],
        };

        // Central static obstacle (models fabric defect zone)
        let obstacle_verts = vec![
            [110.0, 40.0],
            [190.0, 40.0],
            [190.0, 110.0],
            [110.0, 110.0],
        ];
        let obstacle = SpatialShape::polygon(obstacle_verts.clone());
        let angle_overrides = vec![vec![(0.0, 0.0), (PI, PI)]];

        let cfg = SolverConfig {
            preset: BudgetPreset::Fast5s,
            timeout_ms: Some(600),
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        };
        let outcome = solve_with_seam(
            &input,
            &cfg,
            None,
            &[obstacle],
            Some(&angle_overrides),
            |_| {},
        )
        .expect("seam solve");

        assert!(outcome.report.valid);
        assert!(outcome.report.complete_sets >= 1);

        // Verify every placed piece respects >= 1.0 mm clearance from central obstacle AND angle in {0, PI}
        for pl in &outcome.output.placements {
            let PlacementShape::Polygon { vertices } = &pl.shape else {
                panic!("expected polygon");
            };
            let (d, _, _) = crate::geom::polygon_polygon_distance_witness(vertices, &obstacle_verts);
            assert!(
                d >= 1.0 - 1e-6,
                "placed piece violated static obstacle clearance: d={d}"
            );
            let (_, _, _, theta) = procrustes_rigid_fit_so2(&poly, vertices).expect("procrustes");
            let nt = normalize_angle(theta);
            let dist_0 = angle_diff(nt, 0.0);
            let dist_pi = angle_diff(nt, PI);
            assert!(
                dist_0.min(dist_pi) <= 1e-6,
                "reconstructed angle {nt} rad outside restricted {{0, PI}}"
            );
        }
    }

    #[test]
    fn test_high_n_periodic_superblock_tiling() {
        // Small set (circle r=25 + 40x20 rect) on 6000x1500 sheet -> n_max > 2000
        let input = InputSpec {
            l: 6000.0,
            w: 1500.0,
            pieces: vec![
                PieceDef {
                    id: "SMALL_RECT".into(),
                    quantity: 1,
                    shape: PieceShape::Polygon {
                        vertices: rect_ccw(40.0, 20.0),
                    },
                },
                PieceDef {
                    id: "SMALL_CIRCLE".into(),
                    quantity: 1,
                    shape: PieceShape::Circle { radius: 25.0 },
                },
            ],
        };
        let cfg = SolverConfig {
            preset: BudgetPreset::Fast5s,
            timeout_ms: Some(500),
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        };
        let t0 = Instant::now();
        let outcome = solve_with_callback(&input, &cfg, None, |_| {}).expect("high-n tiling");
        let elapsed = t0.elapsed();
        assert!(outcome.report.valid, "{:?}", outcome.report.violations);
        assert!(outcome.report.n_max > 80);
        assert!(
            outcome.report.complete_sets >= 40,
            "expected >= 40 complete sets from periodic tiling, got {}",
            outcome.report.complete_sets
        );
        if !cfg!(debug_assertions) {
            assert!(
                elapsed.as_millis() < 500,
                "expected high-n periodic tiling < 500ms in release, took {:?}",
                elapsed
            );
        }
    }

    #[test]
    fn test_large_sheet_small_circle_respects_max_placements_cap() {
        let input = InputSpec {
            l: 1_000_000.0,
            w: 1_000_000.0,
            pieces: vec![PieceDef {
                id: "TINY".into(),
                quantity: 1,
                shape: PieceShape::Circle { radius: 1.0 },
            }],
        };
        let cfg = SolverConfig {
            preset: BudgetPreset::Custom,
            timeout_ms: Some(300),
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        };
        let outcome = solve_with_callback(&input, &cfg, None, |_| {}).expect("no OOM panic");
        assert!(outcome.report.valid);
        assert!(outcome.output.placements.len() <= MAX_PLACEMENTS);
        assert!(outcome.report.complete_sets >= 1_000);
    }
}
