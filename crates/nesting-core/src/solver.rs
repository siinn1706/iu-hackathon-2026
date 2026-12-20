use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rayon::prelude::*;
use smallvec::SmallVec;

use crate::checker::{
    normalize_angle_windows, procrustes_rigid_fit_so2, validate_exact, validate_exact_cancellable,
    validate_input_spec, validate_locked_placements, MAX_PLACEMENTS,
};
use crate::geom::{
    longest_edge_angle, min_area_obb_angle, min_height_obb_angle, polygon_centroid_vertices,
    polygon_perimeter, signed_area, CandTemplate, EdgeBvh, SpatialIndex, SpatialShape,
};
use crate::model::{
    InputSpec, ObstacleZone, OutputSpec, PieceDef, PieceShape, Placement, PlacementShape,
    SolveError, SolveOutcome, SolveProgress, SolverConfig, ValidationReport,
};

pub const G_SAFE: f64 = 1.005;
/// Clearance used only by the final squeeze of near-fitting strips. It stays `5e-4 mm` above
/// the required `1.0 mm`, far beyond 12-decimal rounding error; every promoted layout is still
/// re-verified by the exact checker after the JSON round-trip.
const G_SAFE_TIGHT: f64 = 1.0005;
pub const DEFAULT_DELTA_SHEET: f64 = 0.002;
const HARD_SEARCH_CAP_MS: u64 = 110_000;
/// Remaining-time threshold below which the guaranteed one-set seed is promoted eagerly.
const SEED_EAGER_PROMOTE_MS: u64 = 60;
/// Remaining-time threshold below which the greedy portfolio runs sequentially.
const STAGE1_SEQUENTIAL_MS: u64 = 55;
/// Remaining-time threshold below which super-block candidates are evaluated sequentially.
const SUPERBLOCK_SEQUENTIAL_MS: u64 = 35;
/// Leading super-block candidates whose L-shaped tail is completed (in parallel) before choosing.
const SUPERBLOCK_TAIL_CANDIDATES: usize = 16;

#[derive(Debug, Clone)]
pub struct PoseTemplate {
    pub piece_idx: usize,
    pub local_vertices: Vec<[f64; 2]>,
    pub centroid_offset: [f64; 2],
    pub bvh: EdgeBvh,
    pub aabb_w: f64,
    pub aabb_h: f64,
    pub theta: f64,
    /// Index into `PiecePreprocess::candidate_angles` of the window containing `theta`.
    pub interval_idx: usize,
    pub is_circle: bool,
    pub radius: f64,
    /// Pose rotated by exactly `PI` relative to this one, when it is part of the pose bank.
    pub opposite_pose_idx: Option<usize>,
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
    /// Canonical rotation windows `(start_rad in [0, 2PI), arc_len_rad)`.
    pub candidate_angles: Vec<(f64, f64)>,
    pub poses: Vec<PoseTemplate>,
    /// Leading poses (paired `(theta, theta + PI)` priority orientations) used by fast greedy passes.
    pub fast_pose_count: usize,
    pub p_bar: [f64; 2],
    /// Smallest AABB height / width over the pose bank.
    pub min_h: f64,
    pub min_w: f64,
    /// AABB of the minimum-height pose, used by size-based ordering strategies.
    pub ref_w: f64,
    pub ref_h: f64,
    /// Largest AABB width over the fast poses.
    pub max_w: f64,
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
    top_y: f64,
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

// ---------------------------------------------------------------------------------------------
// Angles and pose bank
// ---------------------------------------------------------------------------------------------

fn normalize_angle(theta: f64) -> f64 {
    let a = theta.rem_euclid(TAU);
    if (a - TAU).abs() < 1e-12 {
        0.0
    } else {
        a
    }
}

#[inline]
fn angle_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

#[inline]
fn window_is_full(arc: f64) -> bool {
    arc >= TAU - 1e-9
}

/// Index of the first canonical window that contains `theta` (no tolerance beyond rounding).
fn window_index_of(theta: f64, windows: &[(f64, f64)]) -> Option<usize> {
    windows.iter().position(|&(start, arc)| {
        window_is_full(arc) || (theta - start).rem_euclid(TAU) <= arc + 1e-12
    })
}

/// Projects `theta` onto the canonical window `(start, arc)` along the shortest modular arc,
/// so windows straddling `0 / 2PI` (e.g. `[357°, 3°]`) clamp correctly.
fn clamp_to_window(theta: f64, window: (f64, f64)) -> f64 {
    let (start, arc) = window;
    if window_is_full(arc) {
        return normalize_angle(theta);
    }
    let off = (theta - start).rem_euclid(TAU);
    if off <= arc {
        return normalize_angle(theta);
    }
    let past_end = off - arc;
    let before_start = TAU - off;
    if past_end <= before_start {
        normalize_angle(start + arc)
    } else {
        normalize_angle(start)
    }
}

/// Converts a closed radian interval `[lo, hi]` (wrapping through `0 / 2PI` when `hi < lo`) into a
/// canonical `(start_rad, arc_len_rad)` window.
fn interval_to_window(lo: f64, hi: f64) -> (f64, f64) {
    let span = hi - lo;
    let arc = if span >= TAU {
        TAU
    } else if span < 0.0 {
        span.rem_euclid(TAU)
    } else {
        span
    };
    (normalize_angle(lo), arc)
}

/// Polygon rotated by `theta` about its vertex centroid and shifted so its AABB min is the origin.
#[derive(Debug, Clone)]
struct LocalGeom {
    vertices: Vec<[f64; 2]>,
    bvh: EdgeBvh,
    centroid_offset: [f64; 2],
    w: f64,
    h: f64,
}

impl LocalGeom {
    fn new(vertices: &[[f64; 2]], p_bar: [f64; 2], theta: f64) -> Self {
        let (s, c) = theta.sin_cos();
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
        Self {
            vertices: rotated,
            bvh,
            centroid_offset: [-min_x, -min_y],
            w: max_x - min_x,
            h: max_y - min_y,
        }
    }

    #[inline]
    fn as_cand_template(&self) -> CandTemplate<'_> {
        CandTemplate::Polygon {
            local_vertices: &self.vertices,
            bvh: &self.bvh,
            aabb_w: self.w,
            aabb_h: self.h,
        }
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
            opposite_pose_idx: None,
        },
        PieceShape::Polygon { vertices } => {
            let t = normalize_angle(theta);
            let geom = LocalGeom::new(vertices, polygon_centroid_vertices(vertices), t);
            PoseTemplate {
                piece_idx,
                local_vertices: geom.vertices,
                centroid_offset: geom.centroid_offset,
                bvh: geom.bvh,
                aabb_w: geom.w,
                aabb_h: geom.h,
                theta: t,
                interval_idx,
                is_circle: false,
                radius: 0.0,
                opposite_pose_idx: None,
            }
        }
    }
}

/// Unused height when stacking a pose of height `h` in columns across the usable sheet width.
fn column_waste(h: f64, w_eff: f64) -> f64 {
    let pitch = h + G_SAFE;
    let span = w_eff + G_SAFE;
    let n = (span / pitch).floor();
    if n < 1.0 {
        f64::INFINITY
    } else {
        span - n * pitch
    }
}

/// Builds the per-piece pose bank. `windows[i]` holds piece `i`'s canonical rotation windows.
///
/// Fast poses are `(theta, theta + PI)` pairs of the min-height OBB, min-area OBB, longest edge,
/// the perpendicular OBB and the raw cardinal axes (each kept only when inside the windows),
/// ordered by ascending column waste across the sheet width. The remaining bank holds 16 evenly
/// spaced angles (full rotation) or evenly sampled window angles (restricted rotation).
fn preprocess_pieces(input: &InputSpec, windows: &[Vec<(f64, f64)>]) -> Vec<PiecePreprocess> {
    let w_eff = (input.w - 2.0 * DEFAULT_DELTA_SHEET).max(1.0);
    input
        .pieces
        .iter()
        .enumerate()
        .map(|(idx, piece)| match &piece.shape {
            PieceShape::Circle { radius } => {
                let d = 2.0 * radius;
                PiecePreprocess {
                    piece_idx: idx,
                    area: PI * radius * radius,
                    perimeter: 2.0 * PI * radius,
                    obb_angle: 0.0,
                    candidate_angles: vec![(0.0, TAU)],
                    poses: vec![build_pose_template(piece, idx, 0.0, 0)],
                    fast_pose_count: 1,
                    p_bar: [0.0, 0.0],
                    min_h: d,
                    min_w: d,
                    ref_w: d,
                    ref_h: d,
                    max_w: d,
                }
            }
            PieceShape::Polygon { vertices } => {
                let area = signed_area(vertices).abs();
                let perimeter = polygon_perimeter(vertices);
                let obb_angle = min_height_obb_angle(vertices);
                let p_bar = polygon_centroid_vertices(vertices);
                let wins: Vec<(f64, f64)> = match windows.get(idx) {
                    Some(w) if !w.is_empty() => w.clone(),
                    _ => vec![(0.0, TAU)],
                };
                let full = wins.iter().any(|&(_, arc)| window_is_full(arc));

                // 1. Paired priority orientations.
                let bases = [
                    obb_angle,
                    min_area_obb_angle(vertices),
                    longest_edge_angle(vertices),
                    obb_angle + FRAC_PI_2,
                    0.0,
                    FRAC_PI_2,
                ];
                let mut seen: Vec<f64> = Vec::new();
                let mut groups: Vec<(f64, Vec<PoseTemplate>)> = Vec::new();
                for &b in &bases {
                    let mut members = Vec::new();
                    for t in [normalize_angle(b), normalize_angle(b + PI)] {
                        if seen.iter().any(|&e| angle_diff(e, t) <= 0.03) {
                            continue;
                        }
                        if let Some(iv) = window_index_of(t, &wins) {
                            seen.push(t);
                            members.push(build_pose_template(piece, idx, t, iv));
                        }
                    }
                    if let Some(first) = members.first() {
                        groups.push((column_waste(first.aabb_h, w_eff), members));
                    }
                }
                groups.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut poses: Vec<PoseTemplate> =
                    groups.into_iter().flat_map(|(_, m)| m).collect();
                let priority_count = poses.len();

                // 2. Extended bank for continuous search.
                let mut extra: Vec<(f64, usize)> = Vec::new();
                if full {
                    for k in 0..16 {
                        let a = normalize_angle(obb_angle + (k as f64) * (TAU / 16.0));
                        if let Some(iv) = window_index_of(a, &wins) {
                            extra.push((a, iv));
                        }
                    }
                } else {
                    for (iv, &(start, arc)) in wins.iter().enumerate() {
                        if arc <= 1e-9 {
                            extra.push((normalize_angle(start), iv));
                            continue;
                        }
                        let steps = ((arc / (TAU / 16.0)).ceil() as usize).clamp(1, 16);
                        for s in 0..=steps {
                            extra.push((normalize_angle(start + arc * (s as f64) / (steps as f64)), iv));
                        }
                    }
                }
                let min_sep = if full { 0.05 } else { 1e-6 };
                for (a, iv) in extra {
                    if poses.iter().all(|p| angle_diff(p.theta, a) > min_sep) {
                        poses.push(build_pose_template(piece, idx, a, iv));
                    }
                }

                // Pair every pose with its PI-rotated twin.
                let thetas: Vec<f64> = poses.iter().map(|p| p.theta).collect();
                for (i, pose) in poses.iter_mut().enumerate() {
                    let target = normalize_angle(thetas[i] + PI);
                    pose.opposite_pose_idx = thetas
                        .iter()
                        .enumerate()
                        .find(|&(j, &t)| j != i && angle_diff(t, target) < 1e-7)
                        .map(|(j, _)| j);
                }

                let fast_pose_count = if full {
                    priority_count.max(1)
                } else {
                    priority_count.max(poses.len().min(8))
                }
                .min(poses.len());
                let min_h = poses.iter().map(|p| p.aabb_h).fold(f64::INFINITY, f64::min);
                let min_w = poses.iter().map(|p| p.aabb_w).fold(f64::INFINITY, f64::min);
                let (ref_w, ref_h) = poses
                    .iter()
                    .min_by(|a, b| a.aabb_h.total_cmp(&b.aabb_h))
                    .map_or((0.0, 0.0), |p| (p.aabb_w, p.aabb_h));
                let max_w = poses[..fast_pose_count]
                    .iter()
                    .map(|p| p.aabb_w)
                    .fold(0.0_f64, f64::max);
                PiecePreprocess {
                    piece_idx: idx,
                    area,
                    perimeter,
                    obb_angle,
                    candidate_angles: wins,
                    poses,
                    fast_pose_count,
                    p_bar,
                    min_h,
                    min_w,
                    ref_w,
                    ref_h,
                    max_w,
                }
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Instance geometry
// ---------------------------------------------------------------------------------------------

fn synthesize_polygon_vertices(
    vertices: &[[f64; 2]],
    p_bar: [f64; 2],
    cx: f64,
    cy: f64,
    theta: f64,
) -> Vec<[f64; 2]> {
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

/// Output placement of an instance (vertex synthesis only; no spatial acceleration structures).
fn instance_to_placement(input: &InputSpec, pre: &[PiecePreprocess], inst: &PlacedInstance) -> Placement {
    let piece = &input.pieces[inst.piece_idx];
    let shape = match &piece.shape {
        PieceShape::Circle { .. } => PlacementShape::Circle {
            center: [inst.cx, inst.cy],
        },
        PieceShape::Polygon { vertices } => PlacementShape::Polygon {
            vertices: synthesize_polygon_vertices(
                vertices,
                pre[inst.piece_idx].p_bar,
                inst.cx,
                inst.cy,
                inst.theta,
            ),
        },
    };
    Placement {
        set_id: inst.set_id,
        piece_id: piece.id.clone(),
        shape,
    }
}

/// Collision shape of an instance (builds the edge BVH used by the spatial index).
fn instance_to_spatial_shape(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    inst: &PlacedInstance,
) -> SpatialShape {
    match &input.pieces[inst.piece_idx].shape {
        PieceShape::Circle { radius } => SpatialShape::circle([inst.cx, inst.cy], *radius),
        PieceShape::Polygon { vertices } => SpatialShape::polygon(synthesize_polygon_vertices(
            vertices,
            pre[inst.piece_idx].p_bar,
            inst.cx,
            inst.cy,
            inst.theta,
        )),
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
    placements.extend(placed.iter().map(|inst| instance_to_placement(input, pre, inst)));
    OutputSpec { placements }
}

fn zone_to_shape(zone: &ObstacleZone) -> SpatialShape {
    match zone {
        ObstacleZone::Polygon { vertices } => SpatialShape::polygon(vertices.clone()),
        ObstacleZone::Circle { center, radius } => SpatialShape::circle(*center, *radius),
    }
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
                let (q_hat, _, _, _) =
                    procrustes_rigid_fit_so2(p_verts, q_verts).map_err(SolveError::InvalidInput)?;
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

#[inline]
fn remaining_ms(deadline: Instant) -> u64 {
    deadline.saturating_duration_since(Instant::now()).as_millis() as u64
}

fn mean_piece_dim(pre: &[PiecePreprocess]) -> f64 {
    pre.iter().map(|p| 0.5 * (p.ref_w + p.ref_h)).sum::<f64>() / (pre.len().max(1) as f64)
}

fn create_spatial_index(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    locked: &LockedContext,
    strip_l: f64,
) -> SpatialIndex {
    let mut index = SpatialIndex::new(strip_l.max(input.l), input.w, mean_piece_dim(pre));
    for obs in &locked.obstacles {
        index.insert_static_obstacle(obs.clone());
    }
    index
}

// ---------------------------------------------------------------------------------------------
// Single-piece placement
// ---------------------------------------------------------------------------------------------

/// Orientation preference for one placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PosePref {
    /// Search the fast pose bank.
    Any,
    /// Try this pose first, then the fast pose bank.
    Hint(usize),
    /// Use only this pose; fall back to the fast bank only when it cannot fit anywhere.
    Commit(usize),
}

#[derive(Debug, Clone, Copy)]
enum PoseBudget {
    /// The piece's `fast_pose_count` leading poses.
    Fast,
    /// At most this many leading poses.
    Limit(usize),
    /// Every pose in the bank.
    All,
}

impl PoseBudget {
    #[inline]
    fn count(self, pre_piece: &PiecePreprocess) -> usize {
        let n = pre_piece.poses.len();
        match self {
            PoseBudget::Fast => pre_piece.fast_pose_count.min(n),
            PoseBudget::Limit(k) => k.max(1).min(n),
            PoseBudget::All => n,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Region {
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
}

#[derive(Debug, Clone, Copy)]
struct PlaceParams {
    region: Region,
    budget: PoseBudget,
    probe_pockets: bool,
    max_piece_area: f64,
}

#[derive(Debug, Clone, Copy)]
struct PlacementCand {
    pose_idx: usize,
    ox: f64,
    oy: f64,
    rx: f64,
}

/// Envelope-growth + gravity score (lower is better): penalizes pushing the strip envelope
/// `cur_strip` outward, then prefers low right edges, left origins and low rows.
#[inline]
fn placement_score(cur_strip: f64, rx: f64, ox: f64, oy: f64) -> f64 {
    0.65 * cur_strip.max(rx) + 0.25 * rx + 0.10 * ox + 0.005 * oy
}

/// Largest origin X at height `oy` whose score can still be below `best_score`
/// (the score is continuous and strictly increasing in X).
#[inline]
fn score_x_limit(best_score: f64, cur_strip: f64, w: f64, oy: f64) -> f64 {
    let x_far = best_score - 0.9 * w - 0.005 * oy;
    if x_far + w >= cur_strip {
        x_far
    } else {
        (best_score - 0.65 * cur_strip - 0.25 * w - 0.005 * oy) / 0.35
    }
}

fn pose_order(pre_piece: &PiecePreprocess, budget: PoseBudget, first: Option<usize>) -> SmallVec<[usize; 24]> {
    let mut order: SmallVec<[usize; 24]> = SmallVec::new();
    if let Some(f) = first.filter(|&f| f < pre_piece.poses.len()) {
        order.push(f);
    }
    for k in 0..budget.count(pre_piece) {
        if Some(k) != first {
            order.push(k);
        }
    }
    order
}

fn find_best_placement_for_piece(
    pre_piece: &PiecePreprocess,
    pref: PosePref,
    params: &PlaceParams,
    cur_strip: f64,
    index: &SpatialIndex,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<PlacementCand> {
    match pref {
        PosePref::Commit(p) if p < pre_piece.poses.len() => {
            search_poses(pre_piece, &[p], params, cur_strip, index, deadline, cancel).or_else(|| {
                let rest: SmallVec<[usize; 24]> = pose_order(pre_piece, params.budget, None)
                    .into_iter()
                    .filter(|&k| k != p)
                    .collect();
                search_poses(pre_piece, &rest, params, cur_strip, index, deadline, cancel)
            })
        }
        PosePref::Hint(p) => {
            let order = pose_order(pre_piece, params.budget, Some(p));
            search_poses(pre_piece, &order, params, cur_strip, index, deadline, cancel)
        }
        _ => {
            let order = pose_order(pre_piece, params.budget, None);
            search_poses(pre_piece, &order, params, cur_strip, index, deadline, cancel)
        }
    }
}

fn search_poses(
    pre_piece: &PiecePreprocess,
    order: &[usize],
    params: &PlaceParams,
    cur_strip: f64,
    index: &SpatialIndex,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<PlacementCand> {
    let r = params.region;
    let probe_pockets = params.probe_pockets && pre_piece.area <= 0.55 * params.max_piece_area;
    let mut best: Option<(f64, PlacementCand)> = None;

    let consider = |best: &mut Option<(f64, PlacementCand)>, pose_idx: usize, ox: f64, oy: f64, w: f64| {
        let rx = ox + w;
        let s = placement_score(cur_strip, rx, ox, oy);
        if best.map_or(true, |(bs, _)| s < bs - 1e-9) {
            *best = Some((s, PlacementCand { pose_idx, ox, oy, rx }));
        }
    };

    'poses: for &pose_idx in order {
        if pose_idx >= pre_piece.poses.len() {
            continue;
        }
        if should_stop(deadline, cancel) {
            break;
        }
        let tpl = &pre_piece.poses[pose_idx];
        let y_hi = r.y_max - tpl.aabb_h;
        let x_hi = r.x_max - tpl.aabb_w;
        if y_hi < r.y_min - 1e-9 || x_hi < r.x_min - 1e-9 {
            continue;
        }
        let y_hi = y_hi.max(r.y_min);
        let x_hi = x_hi.max(r.x_min);
        let cand = tpl.as_cand_template();

        // 1. Concave pocket probe for smaller pieces and circles
        if probe_pockets {
            let anchors = index.sample_concave_pocket_anchors(
                tpl.aabb_w, tpl.aabb_h, r.x_min, x_hi, r.y_min, y_hi, G_SAFE,
            );
            for (k, &[px, py]) in anchors.iter().enumerate() {
                if k % 4 == 3 && should_stop(deadline, cancel) {
                    break 'poses;
                }
                if !index.collides_at(&cand.at(px, py), G_SAFE) {
                    let ox = index
                        .slide_left_exact(&cand, py, r.x_min, px, G_SAFE)
                        .unwrap_or(px);
                    consider(&mut best, pose_idx, ox, py, tpl.aabb_w);
                }
            }
        }

        // 2. Frontier-prioritized Y-level contact-bracket left slide
        let levels = index.candidate_y_levels(tpl.aabb_h, r.y_min, y_hi, G_SAFE);
        for (k, &y) in levels.iter().enumerate() {
            if k % 4 == 3 && should_stop(deadline, cancel) {
                break 'poses;
            }
            let mut local_x_max = x_hi;
            if let Some((bs, _)) = best {
                let lim = score_x_limit(bs, cur_strip, tpl.aabb_w, y);
                if lim < r.x_min {
                    continue;
                }
                local_x_max = local_x_max.min(lim);
            }
            if let Some(ox) = index.slide_left_coarse(&cand, y, r.x_min, local_x_max, G_SAFE) {
                consider(&mut best, pose_idx, ox, y, tpl.aabb_w);
            }
        }
    }

    // Settle the winner: exact left polish, drop it as low as possible at fixed X, then re-slide left.
    best.map(|(_, c)| {
        let tpl = &pre_piece.poses[c.pose_idx];
        let cand = tpl.as_cand_template();
        let ox0 = index
            .slide_left_exact(&cand, c.oy, r.x_min, c.ox, G_SAFE)
            .unwrap_or(c.ox);
        let c = PlacementCand {
            ox: ox0,
            rx: ox0 + tpl.aabb_w,
            ..c
        };
        let oy = index
            .slide_down_exact(&cand, c.ox, r.y_min, c.oy, G_SAFE)
            .unwrap_or(c.oy);
        if oy < c.oy - 1e-9 {
            let ox = index
                .slide_left_exact(&cand, oy, r.x_min, c.ox, G_SAFE)
                .unwrap_or(c.ox);
            PlacementCand {
                pose_idx: c.pose_idx,
                ox,
                oy,
                rx: ox + tpl.aabb_w,
            }
        } else {
            c
        }
    })
}

fn make_instance(pre_piece: &PiecePreprocess, set_id: u32, c: PlacementCand) -> PlacedInstance {
    let tpl = &pre_piece.poses[c.pose_idx];
    PlacedInstance {
        set_id,
        piece_idx: pre_piece.piece_idx,
        pose_idx: c.pose_idx,
        ox: c.ox,
        oy: c.oy,
        theta: tpl.theta,
        cx: c.ox + tpl.centroid_offset[0],
        cy: c.oy + tpl.centroid_offset[1],
        spatial_id: 0,
        right_x: c.rx,
        top_y: c.oy + tpl.aabb_h,
    }
}

fn place_into(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    index: &mut SpatialIndex,
    set_id: u32,
    piece_idx: usize,
    c: PlacementCand,
) -> PlacedInstance {
    let mut inst = make_instance(&pre[piece_idx], set_id, c);
    inst.spatial_id = index.insert_piece(instance_to_spatial_shape(input, pre, &inst));
    inst
}

// ---------------------------------------------------------------------------------------------
// Set orderings and greedy set packing
// ---------------------------------------------------------------------------------------------

/// Role of a copy inside a complementary `(theta, theta + PI)` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PairRole {
    Solo,
    Lead,
    Follow,
}

#[derive(Debug, Clone, Copy)]
struct SetItem {
    piece_idx: usize,
    role: PairRole,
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

fn build_set_order(input: &InputSpec, pre: &[PiecePreprocess], strategy: OrderingStrategy) -> Vec<SetItem> {
    let mut items: Vec<(usize, usize)> = Vec::new();
    for (idx, piece) in input.pieces.iter().enumerate() {
        for copy in 0..piece.quantity as usize {
            items.push((idx, copy));
        }
    }
    let solo = |items: Vec<(usize, usize)>| -> Vec<SetItem> {
        items
            .into_iter()
            .map(|(piece_idx, _)| SetItem {
                piece_idx,
                role: PairRole::Solo,
            })
            .collect()
    };

    match strategy {
        OrderingStrategy::AreaDesc => {
            items.sort_by(|&(a, _), &(b, _)| pre[b].area.total_cmp(&pre[a].area));
            solo(items)
        }
        OrderingStrategy::LengthDesc => {
            items.sort_by(|&(a, _), &(b, _)| {
                let wa = pre[a].ref_w.max(pre[a].ref_h);
                let wb = pre[b].ref_w.max(pre[b].ref_h);
                wb.total_cmp(&wa)
            });
            solo(items)
        }
        OrderingStrategy::HeightDesc => {
            items.sort_by(|&(a, _), &(b, _)| pre[b].ref_h.total_cmp(&pre[a].ref_h));
            solo(items)
        }
        OrderingStrategy::PerimeterDesc => {
            items.sort_by(|&(a, _), &(b, _)| pre[b].perimeter.total_cmp(&pre[a].perimeter));
            solo(items)
        }
        OrderingStrategy::ComplementaryPairs => {
            items.sort_by(|&(a, ca), &(b, cb)| {
                pre[b].area.total_cmp(&pre[a].area).then(a.cmp(&b)).then(ca.cmp(&cb))
            });
            // Copies 2k / 2k+1 of a polygon interlock as a (theta, theta + PI) pair.
            items
                .into_iter()
                .map(|(piece_idx, copy)| {
                    let quantity = input.pieces[piece_idx].quantity as usize;
                    let pairable = pre[piece_idx].poses.len() >= 2;
                    let role = if !pairable {
                        PairRole::Solo
                    } else if copy % 2 == 1 {
                        PairRole::Follow
                    } else if copy + 1 < quantity {
                        PairRole::Lead
                    } else {
                        PairRole::Solo
                    };
                    SetItem { piece_idx, role }
                })
                .collect()
        }
        OrderingStrategy::CompactWidthFirst => {
            items.sort_by(|&(a, _), &(b, _)| pre[b].ref_w.total_cmp(&pre[a].ref_w));
            solo(items)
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
            solo(items)
        }
        OrderingStrategy::SeededPerturbed(seed) => {
            let mut rng = fastrand::Rng::with_seed(seed);
            let mut scored: Vec<(usize, f64)> = items
                .into_iter()
                .map(|(i, _)| (i, pre[i].area * (0.75 + 0.5 * rng.f64())))
                .collect();
            scored.sort_by(|a, b| b.1.total_cmp(&a.1));
            scored
                .into_iter()
                .map(|(piece_idx, _)| SetItem {
                    piece_idx,
                    role: PairRole::Solo,
                })
                .collect()
        }
    }
}

/// Packs one complete set into `index`. On failure every insertion is rolled back.
/// Returns the placed instances and the updated strip envelope.
#[allow(clippy::too_many_arguments)]
fn pack_one_set(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    index: &mut SpatialIndex,
    order: &[SetItem],
    set_id: u32,
    params: &PlaceParams,
    cur_strip: f64,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<(Vec<PlacedInstance>, f64)> {
    let saved = index.len();
    let mut items = Vec::with_capacity(order.len());
    let mut strip = cur_strip;
    let mut lead_pose: Vec<Option<usize>> = vec![None; pre.len()];
    for item in order {
        if should_stop(deadline, cancel) {
            index.rollback_to(saved);
            return None;
        }
        let pre_piece = &pre[item.piece_idx];
        let pref = match item.role {
            PairRole::Follow => lead_pose[item.piece_idx]
                .and_then(|p| pre_piece.poses[p].opposite_pose_idx)
                .map_or(PosePref::Any, PosePref::Commit),
            _ => PosePref::Any,
        };
        let Some(c) =
            find_best_placement_for_piece(pre_piece, pref, params, strip, index, deadline, cancel)
        else {
            index.rollback_to(saved);
            return None;
        };
        if item.role == PairRole::Lead {
            lead_pose[item.piece_idx] = Some(c.pose_idx);
        }
        strip = strip.max(c.rx);
        items.push(place_into(input, pre, index, set_id, item.piece_idx, c));
    }
    Some((items, strip))
}

#[allow(clippy::too_many_arguments)]
fn pack_greedy_sets(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    locked: &LockedContext,
    strategy: OrderingStrategy,
    delta_sheet: f64,
    n_max: u32,
    budget: PoseBudget,
    probe_pockets: bool,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<PackingState> {
    let max_piece_area = pre.iter().map(|p| p.area).fold(0.0_f64, f64::max);
    let mut index = create_spatial_index(input, pre, locked, input.l);
    let mut committed: Vec<PlacedInstance> = Vec::new();
    let mut l_used_unlocked = 0.0_f64;
    let sheet = Region {
        x_min: delta_sheet,
        x_max: input.l - delta_sheet,
        y_min: delta_sheet,
        y_max: input.w - delta_sheet,
    };

    // 1. Complete any partially locked sets FIRST inside [delta_sheet, L - delta_sheet]
    if !locked.missing_items.is_empty() {
        let mut missing = locked.missing_items.clone();
        missing.sort_by(|a, b| pre[b.1].area.total_cmp(&pre[a.1].area));
        let params = PlaceParams {
            region: sheet,
            budget: PoseBudget::All,
            probe_pockets: true,
            max_piece_area,
        };
        for (set_id, piece_idx) in missing {
            if should_stop(deadline, cancel) {
                return None;
            }
            let c = find_best_placement_for_piece(
                &pre[piece_idx],
                PosePref::Any,
                &params,
                l_used_unlocked,
                &index,
                deadline,
                cancel,
            )?;
            l_used_unlocked = l_used_unlocked.max(c.rx);
            committed.push(place_into(input, pre, &mut index, set_id, piece_idx, c));
        }
    }

    let mut complete_sets = locked.locked_set_count;
    let mut next_set_id = locked.next_set_id;
    let set_order = build_set_order(input, pre, strategy);
    let params = PlaceParams {
        region: sheet,
        budget,
        probe_pockets,
        max_piece_area,
    };

    // 2. Greedily pack complete sets until the sheet overflows or n_max is reached
    while complete_sets < n_max && !should_stop(deadline, cancel) {
        let Some((items, strip)) = pack_one_set(
            input,
            pre,
            &mut index,
            &set_order,
            next_set_id,
            &params,
            l_used_unlocked,
            deadline,
            cancel,
        ) else {
            break;
        };
        committed.extend(items);
        l_used_unlocked = strip;
        complete_sets += 1;
        next_set_id += 1;
    }

    Some(PackingState {
        placed: committed,
        complete_sets,
        l_used_unlocked,
    })
}

// ---------------------------------------------------------------------------------------------
// Block compaction and periodic replication
// ---------------------------------------------------------------------------------------------

fn move_instance(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    index: &mut SpatialIndex,
    inst: &mut PlacedInstance,
    ox: f64,
    oy: f64,
    centroid_offset: [f64; 2],
    w: f64,
    h: f64,
) {
    inst.ox = ox;
    inst.oy = oy;
    inst.cx = ox + centroid_offset[0];
    inst.cy = oy + centroid_offset[1];
    inst.right_x = ox + w;
    inst.top_y = oy + h;
    index.update_piece(inst.spatial_id, instance_to_spatial_shape(input, pre, inst));
}

/// Exact-contact compaction of pose-aligned instances inside `region`: left slide in X order,
/// downward slide in Y order, then a second left slide. Every move lands on a verified free spot.
fn compact_block(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    index: &mut SpatialIndex,
    items: &mut [PlacedInstance],
    region: Region,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) {
    for pass in 0..3 {
        let mut order: Vec<usize> = (0..items.len()).collect();
        if pass == 1 {
            order.sort_by(|&a, &b| items[a].oy.total_cmp(&items[b].oy));
        } else {
            order.sort_by(|&a, &b| items[a].ox.total_cmp(&items[b].ox));
        }
        for i in order {
            if should_stop(deadline, cancel) {
                return;
            }
            let tpl = &pre[items[i].piece_idx].poses[items[i].pose_idx];
            let cand = tpl.as_cand_template();
            let (ox, oy, id) = (items[i].ox, items[i].oy, items[i].spatial_id);
            let (nx, ny) = if pass == 1 {
                let ny = index
                    .slide_down_exact_excluding(&cand, ox, region.y_min, oy, G_SAFE, id)
                    .unwrap_or(oy);
                (ox, ny)
            } else {
                let nx = index
                    .slide_left_exact_excluding(&cand, oy, region.x_min, ox, G_SAFE, id)
                    .unwrap_or(ox);
                (nx, oy)
            };
            if nx < ox - 1e-6 || ny < oy - 1e-6 {
                let (c_off, w, h) = (tpl.centroid_offset, tpl.aabb_w, tpl.aabb_h);
                move_instance(input, pre, index, &mut items[i], nx, ny, c_off, w, h);
            }
        }
    }
}

/// Result of replicating a block of `k_sets` local sets on a column-major grid.
struct Replication {
    placed: Vec<PlacedInstance>,
    complete_sets: u32,
    l_used: f64,
    y_used: f64,
    /// Columns whose `m_y` rows are all filled.
    full_cols: u32,
    /// Rows filled in the trailing partial column (0 when every used column is full).
    partial_rows: u32,
}

/// Replicates block `items` (local coordinates, local set ids `0..k_sets`) with `G_SAFE` pitch
/// from origin `(delta, delta)`, column-major, never exceeding `n_cap` complete sets.
#[allow(clippy::too_many_arguments)]
fn replicate_block(
    items: &[PlacedInstance],
    k_sets: u32,
    bx: f64,
    by: f64,
    m_x: u32,
    m_y: u32,
    delta: f64,
    n_cap: u32,
    first_set_id: u32,
) -> Replication {
    let pitch_x = bx + G_SAFE;
    let pitch_y = by + G_SAFE;
    let total_cap = (n_cap.min(k_sets.saturating_mul(m_x).saturating_mul(m_y)) as usize)
        .saturating_mul(items.len().max(1) / k_sets.max(1) as usize)
        .min(MAX_PLACEMENTS);
    let mut out = Replication {
        placed: Vec::with_capacity(total_cap),
        complete_sets: 0,
        l_used: 0.0,
        y_used: 0.0,
        full_cols: 0,
        partial_rows: 0,
    };
    let mut next_set_id = first_set_id;
    'cols: for col in 0..m_x {
        let tx = delta + (col as f64) * pitch_x;
        for row in 0..m_y {
            if out.complete_sets + k_sets > n_cap {
                out.partial_rows = row;
                break 'cols;
            }
            let ty = delta + (row as f64) * pitch_y;
            for item in items {
                let mut inst = item.clone();
                inst.set_id = next_set_id + item.set_id;
                inst.ox += tx;
                inst.oy += ty;
                inst.cx += tx;
                inst.cy += ty;
                inst.right_x += tx;
                inst.top_y += ty;
                inst.spatial_id = 0;
                out.l_used = out.l_used.max(inst.right_x);
                out.y_used = out.y_used.max(inst.top_y);
                out.placed.push(inst);
            }
            next_set_id += k_sets;
            out.complete_sets += k_sets;
        }
        out.full_cols += 1;
    }
    out
}

/// Packs extra complete sets into the L-shaped tail (top band above the tiled rows, right strip
/// after the tiled columns, and the void above a partial last column).
///
/// Only the strictly filled interior sub-grid is sealed as one rectangular obstacle; the top row,
/// the last full column and any partial-column instances are inserted individually, so every
/// tiled instance is either covered by the seal or present as an explicit obstacle.
#[allow(clippy::too_many_arguments)]
fn fill_tail_sets(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    order: &[SetItem],
    rep: &mut Replication,
    bx: f64,
    by: f64,
    m_y: u32,
    delta: f64,
    n_cap: u32,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) {
    if rep.complete_sets >= n_cap || should_stop(deadline, cancel) {
        return;
    }
    let pitch_x = bx + G_SAFE;
    let pitch_y = by + G_SAFE;
    let top_h = (input.w - delta) - (rep.y_used + G_SAFE);
    let right_w = (input.l - delta) - (rep.l_used + G_SAFE);
    let void_h = if rep.partial_rows > 0 {
        (input.w - delta) - (delta + (rep.partial_rows as f64) * pitch_y)
    } else {
        0.0
    };
    let band_h = top_h.max(void_h);
    // Every piece of a set must fit somewhere in the L-shaped tail.
    if !pre.iter().all(|p| p.min_h <= band_h || p.min_w <= right_w) {
        return;
    }

    let mut index = SpatialIndex::new(input.l, input.w, mean_piece_dim(pre));
    // Seal the strictly interior sub-grid. When the top band (or the right strip) cannot host any
    // piece, the top row (or last full column) is sealed too, since nothing can nest against it.
    let min_piece_h = pre.iter().map(|p| p.min_h).fold(f64::INFINITY, f64::min);
    let min_piece_w = pre.iter().map(|p| p.min_w).fold(f64::INFINITY, f64::min);
    let seal_cols = if right_w < min_piece_w { rep.full_cols } else { rep.full_cols.saturating_sub(1) };
    let seal_rows = if band_h < min_piece_h { m_y } else { m_y.saturating_sub(1) };
    let seal = if seal_cols >= 1 && seal_rows >= 1 {
        let x1 = delta + (seal_cols as f64) * pitch_x - G_SAFE;
        let y1 = delta + (seal_rows as f64) * pitch_y - G_SAFE;
        index.insert_static_obstacle(SpatialShape::polygon(vec![
            [delta, delta],
            [x1, delta],
            [x1, y1],
            [delta, y1],
        ]));
        Some((x1, y1))
    } else {
        None
    };
    for inst in &rep.placed {
        let sealed = seal.map_or(false, |(x1, y1)| inst.right_x <= x1 && inst.top_y <= y1);
        if !sealed {
            index.insert_static_obstacle(instance_to_spatial_shape(input, pre, inst));
        }
    }

    let params = PlaceParams {
        region: Region {
            x_min: delta,
            x_max: input.l - delta,
            y_min: delta,
            y_max: input.w - delta,
        },
        budget: PoseBudget::Fast,
        probe_pockets: false,
        max_piece_area: pre.iter().map(|p| p.area).fold(0.0_f64, f64::max),
    };
    let mut next_set_id = rep.placed.iter().map(|p| p.set_id).max().unwrap_or(0) + 1;
    while rep.complete_sets < n_cap && !should_stop(deadline, cancel) {
        let Some((items, strip)) = pack_one_set(
            input, pre, &mut index, order, next_set_id, &params, rep.l_used, deadline, cancel,
        ) else {
            break;
        };
        rep.y_used = items.iter().fold(rep.y_used, |m, i| m.max(i.top_y));
        rep.placed.extend(items);
        rep.l_used = strip;
        rep.complete_sets += 1;
        next_set_id += 1;
    }
}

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
    strategy_idx: usize,
}

/// Packs successive complete sets into a `l_eff x h_sub` row strip and keeps the set count `k`
/// whose periodic replication yields the most sets; the kept block is then compacted inside the
/// strip before its replication counts are recomputed.
#[allow(clippy::too_many_arguments)]
fn eval_superblock_task(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    order: &[SetItem],
    rows: usize,
    w_eff: f64,
    l_eff: f64,
    required_min_h: f64,
    n_max: u32,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<(Vec<PlacedInstance>, u32, f64, f64)> {
    if should_stop(deadline, cancel) {
        return None;
    }
    let h_sub = (w_eff - ((rows - 1) as f64) * G_SAFE) / (rows as f64);
    if h_sub < required_min_h - 1e-6 {
        return None;
    }
    let region = Region {
        x_min: 0.0,
        x_max: l_eff,
        y_min: 0.0,
        y_max: h_sub,
    };
    let params = PlaceParams {
        region,
        budget: PoseBudget::Fast,
        probe_pockets: true,
        max_piece_area: pre.iter().map(|p| p.area).fold(0.0_f64, f64::max),
    };
    let mut idx = SpatialIndex::new(l_eff, h_sub.max(1.0), mean_piece_dim(pre));
    let mut items: Vec<PlacedInstance> = Vec::new();
    let mut strip = 0.0_f64;
    // (k, items_len, index_len, total)
    let mut snapshot: Option<(u32, usize, usize, u32)> = None;
    let mut k = 0u32;
    while k < n_max {
        let Some((set_items, new_strip)) =
            pack_one_set(input, pre, &mut idx, order, k, &params, strip, deadline, cancel)
        else {
            break;
        };
        items.extend(set_items);
        strip = new_strip;
        k += 1;
        let bx = strip;
        let by = items.iter().fold(0.0_f64, |m, i| m.max(i.top_y));
        let (m_x, m_y) = grid_counts(l_eff, w_eff, bx, by);
        let total = k.saturating_mul(m_x).saturating_mul(m_y).min(n_max);
        if snapshot.map_or(true, |(_, _, _, t)| total > t) {
            snapshot = Some((k, items.len(), idx.len(), total));
        }
        if total >= n_max {
            break;
        }
    }
    let (k_sets, n_items, n_idx, _) = snapshot?;
    items.truncate(n_items);
    idx.rollback_to(n_idx);
    compact_block(input, pre, &mut idx, &mut items, region, deadline, cancel);
    let bx = items.iter().fold(0.0_f64, |m, i| m.max(i.right_x));
    let by = items.iter().fold(0.0_f64, |m, i| m.max(i.top_y));
    Some((items, k_sets, bx, by))
}

#[inline]
fn grid_counts(l_eff: f64, w_eff: f64, bx: f64, by: f64) -> (u32, u32) {
    if !(bx > 0.0 && by > 0.0) || bx > l_eff || by > w_eff {
        return (0, 0);
    }
    let m_x = ((l_eff + G_SAFE) / (bx + G_SAFE)).floor().max(0.0) as u32;
    let m_y = ((w_eff + G_SAFE) / (by + G_SAFE)).floor().max(0.0) as u32;
    (m_x, m_y)
}

/// Periodic super-block tiling fast path for unlocked, obstacle-free sheets.
///
/// Evaluates `strategy x row-subdivision` tasks (in parallel when time allows), each packing
/// successive sets into one row strip and compacting the best block, replicates the winning block
/// across the sheet with `G_SAFE` pitch, then fills the L-shaped tail with extra complete sets.
fn try_periodic_superblock_tiling(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    delta_sheet: f64,
    n_max: u32,
    sb_ms: u64,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<PackingState> {
    let w_eff = input.w - 2.0 * delta_sheet;
    let l_eff = input.l - 2.0 * delta_sheet;
    if w_eff <= 0.0 || l_eff <= 0.0 || n_max == 0 {
        return None;
    }

    // Every piece must fit a row strip: the tallest of the per-piece minimum heights.
    let required_min_h = pre.iter().map(|p| p.min_h).fold(0.0_f64, f64::max).max(1.0);
    let max_rows = (((w_eff + G_SAFE) / (required_min_h + G_SAFE)).floor() as usize).clamp(1, 24);
    let mut row_cands: Vec<usize> = (1..=max_rows.min(6)).collect();
    if max_rows > 6 {
        row_cands.push(max_rows);
        row_cands.push((max_rows + 6) / 2);
    }
    row_cands.sort_unstable();
    row_cands.dedup();
    let mut rows_used: Vec<usize> = row_cands.iter().copied().take(4).collect();
    if let Some(&last) = row_cands.last() {
        if !rows_used.contains(&last) {
            rows_used.push(last);
        }
    }

    let mut strategies = vec![OrderingStrategy::ComplementaryPairs, OrderingStrategy::AreaDesc];
    if sb_ms >= 120 {
        strategies.push(OrderingStrategy::HeightDesc);
    }
    let orders: Vec<Vec<SetItem>> = strategies
        .iter()
        .map(|&s| build_set_order(input, pre, s))
        .collect();
    let mut tasks: Vec<(usize, usize)> = Vec::new();
    for &rows in &rows_used {
        for si in 0..orders.len() {
            tasks.push((si, rows));
        }
    }

    // Block search gets half of the window; the rest is reserved for L-shaped tail completion.
    let task_deadline = deadline.min(Instant::now() + Duration::from_millis(sb_ms / 2));
    let eval = |(task_idx, (si, rows)): (usize, (usize, usize))| -> Option<BlockCandidate> {
        let (items, k_sets, bx, by) = eval_superblock_task(
            input,
            pre,
            &orders[si],
            rows,
            w_eff,
            l_eff,
            required_min_h,
            n_max,
            task_deadline,
            cancel,
        )?;
        let (m_x, m_y) = grid_counts(l_eff, w_eff, bx, by);
        let total_sets = k_sets.saturating_mul(m_x).saturating_mul(m_y).min(n_max);
        if total_sets == 0 {
            return None;
        }
        let x_end = delta_sheet + (m_x as f64) * bx + (m_x.saturating_sub(1) as f64) * G_SAFE;
        Some(BlockCandidate {
            k_sets,
            items,
            bx,
            by,
            m_x,
            m_y,
            total_sets,
            x_end,
            task_idx,
            strategy_idx: si,
        })
    };

    let candidates: Vec<BlockCandidate> = if remaining_ms(task_deadline) <= SUPERBLOCK_SEQUENTIAL_MS {
        tasks.into_iter().take(2).enumerate().filter_map(eval).collect()
    } else {
        tasks.into_par_iter().enumerate().filter_map(eval).collect()
    };

    let mut candidates = candidates;
    candidates.sort_by(|a, b| {
        b.total_sets
            .cmp(&a.total_sets)
            .then_with(|| a.x_end.total_cmp(&b.x_end))
            .then_with(|| a.task_idx.cmp(&b.task_idx))
    });
    // Complete the L-shaped tail for the leading blocks in parallel: a block with a slightly
    // wider leftover strip often recovers more tail sets than the tightest tiling.
    let top_total = candidates.first()?.total_sets;
    candidates.truncate(SUPERBLOCK_TAIL_CANDIDATES);
    candidates.retain(|c| c.total_sets + 1 >= top_total);
    let finish = |block: &BlockCandidate| -> Replication {
        let mut rep = replicate_block(
            &block.items,
            block.k_sets,
            block.bx,
            block.by,
            block.m_x,
            block.m_y,
            delta_sheet,
            n_max,
            1,
        );
        fill_tail_sets(
            input,
            pre,
            &orders[block.strategy_idx],
            &mut rep,
            block.bx,
            block.by,
            block.m_y,
            delta_sheet,
            n_max,
            deadline,
            cancel,
        );
        rep
    };
    let finished: Vec<Replication> = if candidates.len() > 1 {
        candidates.par_iter().map(finish).collect()
    } else {
        candidates.iter().map(finish).collect()
    };
    let rep = finished.into_iter().min_by(|a, b| {
        b.complete_sets
            .cmp(&a.complete_sets)
            .then_with(|| a.l_used.total_cmp(&b.l_used))
    })?;

    Some(PackingState {
        placed: rep.placed,
        complete_sets: rep.complete_sets,
        l_used_unlocked: rep.l_used,
    })
}

/// Guaranteed seed: one complete set (plus any locked-set completions) packed sequentially with
/// a tiny pose budget and no pocket probing, retried with a wider pose budget and zero inset for
/// narrow or exact-fit sheets. On an unlocked, obstacle-free sheet the single set is replicated
/// as a periodic block, capped at `n_cap`.
fn phase_zero_seed(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    locked: &LockedContext,
    n_cap: u32,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<(PackingState, f64)> {
    let target = locked.locked_set_count + 1;
    let attempts = [
        (PoseBudget::Limit(2), DEFAULT_DELTA_SHEET),
        (PoseBudget::Limit(4), 0.0),
        (PoseBudget::All, 0.0),
    ];
    for (budget, delta) in attempts {
        if should_stop(deadline, cancel) {
            return None;
        }
        let Some(state) = pack_greedy_sets(
            input,
            pre,
            locked,
            OrderingStrategy::AreaDesc,
            delta,
            target,
            budget,
            false,
            deadline,
            cancel,
        ) else {
            continue;
        };
        // With incomplete locked sets, completing them alone is already a valid seed.
        let needed = if locked.missing_items.is_empty() {
            target
        } else {
            locked.locked_set_count
        };
        if state.complete_sets < needed {
            continue;
        }
        if !(locked.placements.is_empty() && locked.obstacles.is_empty() && n_cap > 1) {
            return Some((state, delta));
        }
        // Replicate the single set as a periodic block in local coordinates.
        let local: Vec<PlacedInstance> = state
            .placed
            .iter()
            .map(|p| {
                let mut q = p.clone();
                q.set_id = 0;
                q.ox -= delta;
                q.oy -= delta;
                q.cx -= delta;
                q.cy -= delta;
                q.right_x -= delta;
                q.top_y -= delta;
                q
            })
            .collect();
        let bx = local.iter().fold(0.0_f64, |m, i| m.max(i.right_x));
        let by = local.iter().fold(0.0_f64, |m, i| m.max(i.top_y));
        let (m_x, m_y) = grid_counts(input.l - 2.0 * delta, input.w - 2.0 * delta, bx, by);
        if m_x == 0 || m_y == 0 {
            return Some((state, delta));
        }
        let rep = replicate_block(&local, 1, bx, by, m_x, m_y, delta, n_cap, 1);
        return Some((
            PackingState {
                placed: rep.placed,
                complete_sets: rep.complete_sets,
                l_used_unlocked: rep.l_used,
            },
            delta,
        ));
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Open-strip sequence packing and continuous compaction
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct SeqItem {
    set_id: u32,
    piece_idx: usize,
    pref: PosePref,
}

/// Result of packing a sequence on the open strip.
struct StripPack {
    /// Placed instances, a prefix of the sequence (all of it unless `complete` is false).
    placed: Vec<PlacedInstance>,
    /// Right envelope when complete; otherwise the envelope at the abort plus the remaining
    /// pieces' area spread over the strip height, an estimate that keeps annealing costs ordered.
    l_used: f64,
    complete: bool,
}

/// Places `seq` in order on the open strip `[max(delta, x_floor), strip_cap - delta] x [delta, W - delta]`
/// inside `index` (which may already hold locked and frozen static obstacles). Stops early once
/// the envelope exceeds `abort_above`. The caller rolls `index` back.
#[allow(clippy::too_many_arguments)]
fn pack_open_strip_sequence(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    index: &mut SpatialIndex,
    seq: &[SeqItem],
    delta_sheet: f64,
    strip_cap: f64,
    envelope_floor: f64,
    x_floor: f64,
    abort_above: f64,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> Option<StripPack> {
    let params = PlaceParams {
        region: Region {
            x_min: x_floor.max(delta_sheet),
            x_max: strip_cap - delta_sheet,
            y_min: delta_sheet,
            y_max: input.w - delta_sheet,
        },
        budget: PoseBudget::Fast,
        // Pocket probing scans every indexed entry; around a large frozen prefix it dominates
        // the cost of re-packing the suffix, so contact slides alone are used here.
        probe_pockets: false,
        max_piece_area: pre.iter().map(|p| p.area).fold(0.0_f64, f64::max),
    };
    let mut placed = Vec::with_capacity(seq.len());
    let mut l_used = 0.0_f64;
    for item in seq {
        if should_stop(deadline, cancel) {
            return None;
        }
        let c = find_best_placement_for_piece(
            &pre[item.piece_idx],
            item.pref,
            &params,
            l_used.max(envelope_floor),
            index,
            deadline,
            cancel,
        )?;
        l_used = l_used.max(c.rx);
        placed.push(place_into(input, pre, index, item.set_id, item.piece_idx, c));
        if l_used > abort_above && placed.len() < seq.len() {
            let rest_area: f64 = seq[placed.len()..].iter().map(|s| pre[s.piece_idx].area).sum();
            let height = (input.w - 2.0 * delta_sheet).max(1.0);
            return Some(StripPack {
                placed,
                l_used: l_used + rest_area / height,
                complete: false,
            });
        }
    }
    Some(StripPack {
        placed,
        l_used,
        complete: true,
    })
}

/// Continuous compaction of the mutable instances `placed` (frozen and locked obstacles are never
/// moved): a left-to-right domino sweep of exact left/down slides, then a `(dx, dy, dtheta)`
/// polish of the rightmost pieces with `dtheta` projected onto each pose's grainline window along
/// the shortest modular arc, and a final `G_SAFE_TIGHT` squeeze when the strip nearly fits.
/// Rotated geometry is cached per instance and rebuilt only when its angle changes.
fn local_compact_suffix(
    input: &InputSpec,
    pre: &[PiecePreprocess],
    placed: &mut [PlacedInstance],
    index: &mut SpatialIndex,
    delta_sheet: f64,
    x_floor: f64,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> f64 {
    let slide_x_min = x_floor.max(delta_sheet);
    let envelope = |placed: &[PlacedInstance]| placed.iter().fold(0.0_f64, |m, p| m.max(p.right_x));
    if placed.is_empty() {
        return 0.0;
    }
    let y_cap = input.w - delta_sheet;
    let mut cache: Vec<Option<LocalGeom>> = vec![None; placed.len()];

    // Pass 1: left-to-right domino sweep.
    let mut order: Vec<usize> = (0..placed.len()).collect();
    order.sort_by(|&a, &b| placed[a].ox.total_cmp(&placed[b].ox));
    for &i in &order {
        if should_stop(deadline, cancel) {
            return envelope(placed);
        }
        let tpl = &pre[placed[i].piece_idx].poses[placed[i].pose_idx];
        let cand = tpl.as_cand_template();
        let (ox, oy, id) = (placed[i].ox, placed[i].oy, placed[i].spatial_id);
        let nx = index
            .slide_left_exact_excluding(&cand, oy, slide_x_min, ox, G_SAFE, id)
            .unwrap_or(ox);
        let ny = index
            .slide_down_exact_excluding(&cand, nx, delta_sheet, oy, G_SAFE, id)
            .unwrap_or(oy);
        if nx < ox - 1e-6 || ny < oy - 1e-6 {
            let (c_off, w, h) = (tpl.centroid_offset, tpl.aabb_w, tpl.aabb_h);
            move_instance(input, pre, index, &mut placed[i], nx, ny, c_off, w, h);
        }
    }

    // Pass 2: rightmost (dx, dy, dtheta) polish, then a tight squeeze when nearly fitting.
    let polish = |g: f64,
                  placed: &mut [PlacedInstance],
                  index: &mut SpatialIndex,
                  cache: &mut Vec<Option<LocalGeom>>| {
        let mut order: Vec<usize> = (0..placed.len()).collect();
        order.sort_by(|&a, &b| placed[b].right_x.total_cmp(&placed[a].right_x));
        for &i in order.iter().take(20) {
            if should_stop(deadline, cancel) {
                return;
            }
            let piece_idx = placed[i].piece_idx;
            let pre_piece = &pre[piece_idx];
            let tpl = &pre_piece.poses[placed[i].pose_idx];
            let id = placed[i].spatial_id;

            for &step in &[2.0, 0.75, 0.25] {
                if should_stop(deadline, cancel) {
                    return;
                }
                let (c_off, w, h) = match &cache[i] {
                    Some(gm) => (gm.centroid_offset, gm.w, gm.h),
                    None => (tpl.centroid_offset, tpl.aabb_w, tpl.aabb_h),
                };
                for (dx, dy) in [
                    (-step, 0.0),
                    (-step, step * 0.5),
                    (-step, -step * 0.5),
                    (0.0, -step),
                    (0.0, step),
                ] {
                    let nx = placed[i].ox + dx;
                    let ny = placed[i].oy + dy;
                    if nx < delta_sheet || ny < delta_sheet || ny + h > y_cap {
                        continue;
                    }
                    if nx + w >= placed[i].right_x - 1e-4 && dx >= 0.0 && dy >= 0.0 {
                        continue;
                    }
                    let free = {
                        let cand = match &cache[i] {
                            Some(gm) => gm.as_cand_template(),
                            None => tpl.as_cand_template(),
                        };
                        !index.collides_at_excluding(&cand.at(nx, ny), id, g)
                    };
                    // Accept strict right-edge gains, and pure downward settles that free space.
                    let gain = nx + w < placed[i].right_x - 1e-4 || (dx == 0.0 && dy < 0.0);
                    if free && gain {
                        move_instance(input, pre, index, &mut placed[i], nx, ny, c_off, w, h);
                    }
                }
            }

            // Centroid-pivoted micro-rotation inside the pose's grainline window.
            let PieceShape::Polygon { vertices } = &input.pieces[piece_idx].shape else {
                continue;
            };
            let window = pre_piece.candidate_angles[tpl.interval_idx];
            if window.1 <= 1e-9 {
                continue;
            }
            for dth in [0.0523599_f64, -0.0523599, 0.0174533, -0.0174533] {
                if should_stop(deadline, cancel) {
                    return;
                }
                let theta = placed[i].theta;
                let cand_theta = clamp_to_window(theta + dth, window);
                if angle_diff(cand_theta, theta) <= 1e-9 {
                    continue;
                }
                let gm = LocalGeom::new(vertices, pre_piece.p_bar, cand_theta);
                let nx = placed[i].cx - gm.centroid_offset[0];
                let ny = placed[i].cy - gm.centroid_offset[1];
                if nx < delta_sheet || ny < delta_sheet || ny + gm.h > y_cap {
                    continue;
                }
                if nx + gm.w >= placed[i].right_x - 1e-4 {
                    continue;
                }
                if index.collides_at_excluding(&gm.as_cand_template().at(nx, ny), id, g) {
                    continue;
                }
                placed[i].theta = cand_theta;
                let (c_off, w, h) = (gm.centroid_offset, gm.w, gm.h);
                cache[i] = Some(gm);
                move_instance(input, pre, index, &mut placed[i], nx, ny, c_off, w, h);
            }
        }
    };

    polish(G_SAFE, placed, index, &mut cache);
    let l_used = envelope(placed);
    if l_used > input.l - delta_sheet && l_used <= input.l * 1.02 && !should_stop(deadline, cancel) {
        polish(G_SAFE_TIGHT, placed, index, &mut cache);
    }
    envelope(placed)
}

/// Round-trips `candidate` through 12-decimal JSON and validates it exactly. A validation that is
/// cancelled midway reports `truncated` and is treated as a rejection, so it never promotes.
fn verify_candidate_roundtrip(
    input: &InputSpec,
    candidate: OutputSpec,
    cancel: Option<&AtomicBool>,
) -> Option<(OutputSpec, ValidationReport)> {
    let rt = candidate.roundtrip_12().ok()?;
    let report = validate_exact_cancellable(input, &rt, cancel);
    if report.valid && !report.truncated {
        Some((rt, report))
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------
// Incumbent tracking
// ---------------------------------------------------------------------------------------------

struct Incumbent<'a> {
    input: &'a InputSpec,
    pre: &'a [PiecePreprocess],
    locked: &'a LockedContext,
    start: Instant,
    n_max: u32,
    output: Option<OutputSpec>,
    report: Option<ValidationReport>,
    state: Option<PackingState>,
    delta: f64,
    cancel: Option<&'a AtomicBool>,
    /// Slowest observed round-trip + validation cost per polygon vertex (microseconds).
    verify_us_per_vertex: f64,
}

impl<'a> Incumbent<'a> {
    #[inline]
    fn sets(&self) -> u32 {
        self.report.as_ref().map_or(0, |r| r.complete_sets)
    }

    /// Verifies `state` through the 12-decimal round-trip and exact checker and keeps it when it
    /// beats the incumbent (more sets, or the same sets on a shorter strip). Returns the
    /// incumbent's set count afterwards.
    fn promote<F: FnMut(SolveProgress)>(
        &mut self,
        state: PackingState,
        delta_used: f64,
        on_progress: &mut F,
    ) -> u32 {
        let cur_n = self.sets();
        let cur_l = self
            .state
            .as_ref()
            .map_or(f64::INFINITY, |s| s.l_used_unlocked);
        let potentially_better = self.report.is_none()
            || state.complete_sets > cur_n
            || (state.complete_sets == cur_n && state.l_used_unlocked < cur_l - 0.5);
        if !potentially_better {
            return cur_n;
        }
        let cand_output = build_output_from_state(self.input, self.pre, self.locked, &state.placed);
        let weight = layout_vertex_weight(self.input, &cand_output);
        let t_verify = Instant::now();
        let verified = verify_candidate_roundtrip(self.input, cand_output, self.cancel);
        let us = t_verify.elapsed().as_secs_f64() * 1e6;
        self.verify_us_per_vertex = self.verify_us_per_vertex.max(us / weight.max(1.0));
        if let Some((verified_out, verified_rep)) = verified {
            let better = self.report.is_none()
                || verified_rep.complete_sets > cur_n
                || (verified_rep.complete_sets == cur_n && state.l_used_unlocked < cur_l - 0.5);
            if better {
                let progress = SolveProgress {
                    complete_sets: verified_rep.complete_sets,
                    n_max: self.n_max,
                    wasted_area_mm2: verified_rep.wasted_area_mm2,
                    utilization_pct: verified_rep.utilization_pct,
                    elapsed_ms: self.start.elapsed().as_millis() as u64,
                    strip_length_mm: state.l_used_unlocked,
                    best_output: verified_out.clone(),
                    validation_report: verified_rep.clone(),
                };
                self.output = Some(verified_out);
                self.report = Some(verified_rep);
                self.state = Some(state);
                self.delta = delta_used;
                on_progress(progress);
            }
        }
        self.sets()
    }

    /// Expected verification time for a layout of `n_sets` sets of `pieces_per_set` pieces.
    fn verify_estimate_ms(&self, set_weight: f64, n_sets: u32) -> u64 {
        let rate = self.verify_us_per_vertex.max(VERIFY_US_PER_VERTEX_PRIOR);
        (rate * set_weight * f64::from(n_sets.max(1)) * 1.25 / 1e3).ceil() as u64 + 2
    }
}

/// Prior verification cost per vertex (microseconds) before any layout has been timed; measured
/// round-trip + exact validation of dense garment layouts runs at roughly 0.5–0.9 us per vertex.
const VERIFY_US_PER_VERTEX_PRIOR: f64 = 1.0;

/// Verification weight of one placement: its vertex count (circles count as a few vertices).
fn piece_vertex_weight(piece: &PieceDef) -> f64 {
    match &piece.shape {
        PieceShape::Polygon { vertices } => vertices.len() as f64 + 2.0,
        PieceShape::Circle { .. } => 4.0,
    }
}

fn layout_vertex_weight(input: &InputSpec, output: &OutputSpec) -> f64 {
    let by_id: HashMap<&str, f64> = input
        .pieces
        .iter()
        .map(|p| (p.id.as_str(), piece_vertex_weight(p)))
        .collect();
    output
        .placements
        .iter()
        .map(|pl| by_id.get(pl.piece_id.as_str()).copied().unwrap_or(4.0))
        .sum()
}

// ---------------------------------------------------------------------------------------------
// Stage 2: anytime target-(n_best + 1) strip minimization
// ---------------------------------------------------------------------------------------------

/// Frozen prefix and mutable suffix sequence for one Stage 2 target.
struct Stage2Plan {
    frozen: Vec<PlacedInstance>,
    frozen_rx: f64,
    /// Left search bound for the suffix: the leftmost mutable instance origin minus one piece
    /// width (the sheet inset when nothing is frozen). Keeps placements out of the dense prefix.
    x_floor: f64,
    seq: Vec<SeqItem>,
}

/// Freezes all but the `n_mut` rightmost intact sets of the incumbent (when `n_mut < n_best` and
/// no locked set is incomplete) and builds the mutable suffix: the remaining incumbent instances in X order with
/// their poses as hints, plus one new target set. Suffix set ids are allocated from
/// `max(max_frozen_set_id, max_locked_set_id) + 1`; ids of incomplete locked sets are kept.
fn build_stage2_plan(
    pre: &[PiecePreprocess],
    locked: &LockedContext,
    state: Option<&PackingState>,
    n_best: u32,
    n_mut: usize,
    pieces_per_set: usize,
    target_order: &[SetItem],
) -> Stage2Plan {
    let locked_ids: HashSet<u32> = locked.missing_items.iter().map(|m| m.0).collect();
    let placed: &[PlacedInstance] = state.map_or(&[], |s| s.placed.as_slice());

    let mut frozen_ids: HashSet<u32> = HashSet::new();
    if n_mut < n_best as usize && locked.missing_items.is_empty() {
        let mut sets: BTreeMap<u32, (usize, f64)> = BTreeMap::new();
        for inst in placed {
            let e = sets.entry(inst.set_id).or_insert((0, 0.0));
            e.0 += 1;
            e.1 = e.1.max(inst.right_x);
        }
        let mut intact: Vec<(f64, u32)> = sets
            .into_iter()
            .filter(|&(_, (count, _))| count == pieces_per_set)
            .map(|(id, (_, rx))| (rx, id))
            .collect();
        intact.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let n_freeze = intact.len().saturating_sub(n_mut.max(1));
        frozen_ids.extend(intact[..n_freeze].iter().map(|&(_, id)| id));
    }

    let frozen: Vec<PlacedInstance> = placed
        .iter()
        .filter(|p| frozen_ids.contains(&p.set_id))
        .cloned()
        .collect();
    let frozen_rx = frozen.iter().fold(0.0_f64, |m, p| m.max(p.right_x));
    let max_frozen_id = frozen_ids.iter().copied().max().unwrap_or(0);
    let mut next_id = (max_frozen_id + 1).max(locked.next_set_id);

    let mut suffix: Vec<&PlacedInstance> = placed
        .iter()
        .filter(|p| !frozen_ids.contains(&p.set_id))
        .collect();
    suffix.sort_by(|a, b| a.ox.total_cmp(&b.ox).then(a.oy.total_cmp(&b.oy)));
    let max_piece_w = pre.iter().map(|p| p.max_w).fold(0.0_f64, f64::max);
    let x_floor = if frozen.is_empty() {
        f64::NEG_INFINITY
    } else {
        suffix.first().map_or(frozen_rx, |p| p.ox) - max_piece_w
    };
    let mut remap: HashMap<u32, u32> = HashMap::new();
    let mut seq: Vec<SeqItem> = Vec::with_capacity(suffix.len() + target_order.len());
    for inst in suffix {
        let set_id = if locked_ids.contains(&inst.set_id) {
            inst.set_id
        } else {
            *remap.entry(inst.set_id).or_insert_with(|| {
                let v = next_id;
                next_id += 1;
                v
            })
        };
        seq.push(SeqItem {
            set_id,
            piece_idx: inst.piece_idx,
            pref: PosePref::Hint(inst.pose_idx),
        });
    }
    if state.is_none() {
        for &(set_id, piece_idx) in &locked.missing_items {
            seq.push(SeqItem {
                set_id,
                piece_idx,
                pref: PosePref::Any,
            });
        }
    }
    for item in target_order {
        seq.push(SeqItem {
            set_id: next_id,
            piece_idx: item.piece_idx,
            pref: PosePref::Any,
        });
    }
    debug_assert!(pre.len() >= seq.iter().map(|s| s.piece_idx + 1).max().unwrap_or(0));
    Stage2Plan {
        frozen,
        frozen_rx,
        x_floor,
        seq,
    }
}

/// Ruin-and-recreate neighbourhood of the incumbent sequence: local and global swaps plus pose
/// mutations, 60% of which commit to the drawn pose.
fn mutate_sequence(
    incumbent: &[SeqItem],
    pre: &[PiecePreprocess],
    rng: &mut fastrand::Rng,
    interleave: bool,
) -> Vec<SeqItem> {
    let mut seq = incumbent.to_vec();
    if interleave {
        seq.sort_by(|a, b| {
            pre[b.piece_idx]
                .area
                .total_cmp(&pre[a.piece_idx].area)
                .then_with(|| a.set_id.cmp(&b.set_id))
        });
    }
    let n = seq.len();
    if n >= 2 {
        let swaps = (n / 8).clamp(1, 8);
        for _ in 0..swaps {
            let i = rng.usize(0..n);
            let j = if rng.bool() {
                (i + rng.usize(1..=6)).min(n - 1)
            } else {
                rng.usize(0..n)
            };
            seq.swap(i, j);
        }
    }
    for item in &mut seq {
        if rng.u8(0..100) < 20 {
            let pose_cnt = pre[item.piece_idx].poses.len();
            if pose_cnt > 1 {
                let p = rng.usize(0..pose_cnt);
                item.pref = if rng.u8(0..100) < 60 {
                    PosePref::Commit(p)
                } else {
                    PosePref::Hint(p)
                };
            }
        }
    }
    seq
}

struct Stage2Ctx<'a> {
    input: &'a InputSpec,
    pre: &'a [PiecePreprocess],
    locked: &'a LockedContext,
    n_cap: u32,
    pieces_per_set: usize,
    seed: u64,
    early_stop: bool,
    deadline: Instant,
    cancel: Option<&'a AtomicBool>,
    /// Verification weight (vertices) of one complete set.
    set_weight: f64,
}

/// Mutable suffix sizes (in sets) of the parallel Stage 2 chains. Chains with small suffixes
/// re-pack only the last tiled columns (cheap, frequent), larger ones restructure more.
const STAGE2_SUFFIX_SETS: [usize; 8] = [1, 2, 3, 4, 5, 6, 8, 10];

/// A Stage 2 re-pack stops once its strip passes `L * (1 + STAGE2_ABORT_SLACK)`: the envelope
/// never shrinks during packing, and suffix compaction recovers far less than this, so such a
/// sequence can no longer reach the target and the rest of its pieces would be wasted work.
const STAGE2_ABORT_SLACK: f64 = 0.01;

/// One independent simulated-annealing chain: its own frozen prefix, thread-owned spatial index
/// (frozen sets inserted as static obstacles, rolled back after every epoch), incumbent sequence
/// and RNG.
struct Stage2Chain {
    plan: Stage2Plan,
    index: SpatialIndex,
    base_len: usize,
    incumbent: Vec<SeqItem>,
    incumbent_cost: f64,
    rng: fastrand::Rng,
}

/// Runs Stage 2 and returns the number of completed epochs.
///
/// Every epoch, each chain mutates its incumbent sequence (the first epoch replays it), re-packs
/// its mutable suffix around its frozen prefix, compacts it, and accepts the result under
/// Metropolis acceptance with `T = T0 * 0.90^epoch`. The best fitting chain result is verified
/// and promoted; on a new set count all chains are rebuilt for the next target.
///
/// Convergence exit (with `early_stop`): a target is abandoned once no chain improved the best
/// strip for a gap-dependent number of epochs, or after a time window scaled by the gap, so
/// converged runs return well before the budget.
fn run_stage2<F: FnMut(SolveProgress)>(
    ctx: &Stage2Ctx<'_>,
    best: &mut Incumbent<'_>,
    on_progress: &mut F,
) -> u64 {
    let input = ctx.input;
    let pre = ctx.pre;
    let max_piece_w = pre.iter().map(|p| p.max_w).fold(0.0_f64, f64::max);
    let target_order = build_set_order(input, pre, OrderingStrategy::AreaDesc);
    let num_workers = rayon::current_num_threads().clamp(2, STAGE2_SUFFIX_SETS.len());
    let mut epochs: u64 = 0;

    'targets: loop {
        let n_best = best.sets();
        if n_best >= ctx.n_cap || should_stop(ctx.deadline, ctx.cancel) {
            break;
        }
        let n_target = n_best + 1;
        let delta = best.delta;
        // Leave room to verify an (n_target)-set layout before the solver deadline.
        let verify_ms = best.verify_estimate_ms(ctx.set_weight, n_target);
        let deadline = ctx
            .deadline
            .checked_sub(Duration::from_millis(verify_ms))
            .unwrap_or(ctx.deadline);
        let stop = || should_stop(deadline, ctx.cancel);
        let init_cap = (1.0 + 1.5 / (n_best.max(1) as f64)).clamp(1.25, 2.25) * input.l + max_piece_w;
        let can_freeze = n_best >= 6 && ctx.locked.missing_items.is_empty();

        let mut chains: Vec<Stage2Chain> = (0..num_workers)
            .map(|wid| {
                let n_mut = if can_freeze {
                    STAGE2_SUFFIX_SETS[wid % STAGE2_SUFFIX_SETS.len()].min(n_best as usize)
                } else {
                    usize::MAX
                };
                let plan = build_stage2_plan(
                    pre,
                    ctx.locked,
                    best.state.as_ref(),
                    n_best,
                    n_mut,
                    ctx.pieces_per_set,
                    &target_order,
                );
                let mut index = create_spatial_index(input, pre, ctx.locked, init_cap + max_piece_w);
                for inst in &plan.frozen {
                    index.insert_static_obstacle(instance_to_spatial_shape(input, pre, inst));
                }
                let base_len = index.len();
                let incumbent = plan.seq.clone();
                let seed = ctx
                    .seed
                    .wrapping_add(epochs.wrapping_mul(0x517C_C1B7_2722_0A95))
                    .wrapping_add((wid as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                Stage2Chain {
                    plan,
                    index,
                    base_len,
                    incumbent,
                    incumbent_cost: f64::INFINITY,
                    rng: fastrand::Rng::with_seed(seed),
                }
            })
            .collect();

        let mut best_strip_for_target = f64::INFINITY;
        let mut plateau_epochs = 0u32;
        let mut target_epoch: u32 = 0;
        let target_start = Instant::now();
        let t0 = 0.01 * input.l;

        loop {
            if stop() {
                break 'targets;
            }
            let strip_cap = if best_strip_for_target.is_finite() {
                best_strip_for_target.min(init_cap) + max_piece_w
            } else {
                init_cap
            };
            let temperature = t0 * 0.90_f64.powi(target_epoch as i32);
            let first_epoch = target_epoch == 0;

            let results: Vec<(usize, Option<(Vec<PlacedInstance>, f64, bool)>)> = chains
                .par_iter_mut()
                .enumerate()
                .map(|(wid, chain)| {
                    let seq = if first_epoch && (can_freeze || wid == 0) {
                        chain.incumbent.clone()
                    } else {
                        mutate_sequence(&chain.incumbent, pre, &mut chain.rng, !can_freeze && wid % 3 == 0 && first_epoch)
                    };
                    let floor = chain.plan.x_floor;
                    let frozen_rx = chain.plan.frozen_rx;
                    let out = pack_open_strip_sequence(
                        input,
                        pre,
                        &mut chain.index,
                        &seq,
                        delta,
                        strip_cap,
                        frozen_rx,
                        floor,
                        input.l * (1.0 + STAGE2_ABORT_SLACK),
                        deadline,
                        ctx.cancel,
                    )
                    .map(|StripPack { mut placed, mut l_used, complete }| {
                        if complete
                            && l_used > input.l - delta
                            && l_used <= input.l * 1.08
                            && !should_stop(deadline, ctx.cancel)
                        {
                            l_used = local_compact_suffix(
                                input,
                                pre,
                                &mut placed,
                                &mut chain.index,
                                delta,
                                floor,
                                deadline,
                                ctx.cancel,
                            );
                        }
                        (placed, l_used.max(frozen_rx), complete)
                    });
                    chain.index.rollback_to(chain.base_len);
                    if let Some((placed, l_used, _)) = &out {
                        let accept = *l_used < chain.incumbent_cost
                            || (chain.incumbent_cost.is_finite()
                                && chain.rng.f64()
                                    < (-(*l_used - chain.incumbent_cost) / temperature.max(1e-9)).exp());
                        if accept {
                            // Record the realized poses so accepted sequences replay them; items an
                            // aborted pack never reached keep their previous preference.
                            chain.incumbent = seq
                                .iter()
                                .enumerate()
                                .map(|(i, s)| SeqItem {
                                    pref: placed.get(i).map_or(s.pref, |p| PosePref::Hint(p.pose_idx)),
                                    ..*s
                                })
                                .collect();
                            chain.incumbent_cost = *l_used;
                        }
                    }
                    (wid, out)
                })
                .collect();
            epochs += 1;
            target_epoch += 1;

            let mut ranked: Vec<(usize, Vec<PlacedInstance>, f64, bool)> = results
                .into_iter()
                .filter_map(|(wid, r)| r.map(|(p, l, complete)| (wid, p, l, complete)))
                .collect();
            ranked.sort_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
            let epoch_best = ranked.first().map(|r| r.2);

            // Promote the shortest fitting result; if verification rejects it, try the next one.
            for (wid, placed, l_used, complete) in ranked {
                if !complete || l_used > input.l - delta + 1e-9 || should_stop(ctx.deadline, ctx.cancel) {
                    break;
                }
                let mut all = chains[wid].plan.frozen.clone();
                all.extend(placed);
                let st = PackingState {
                    placed: all,
                    complete_sets: n_target,
                    l_used_unlocked: l_used,
                };
                if best.promote(st, delta, on_progress) > n_best {
                    continue 'targets;
                }
            }

            match epoch_best {
                Some(l_used) => {
                    if l_used < best_strip_for_target - 0.5 {
                        best_strip_for_target = l_used;
                        plateau_epochs = 0;
                    } else {
                        plateau_epochs += 1;
                    }
                }
                None => plateau_epochs += 1,
            }

            // Gap-adaptive convergence exit, only once a finite strip for this target is known.
            if ctx.early_stop && best_strip_for_target.is_finite() && n_best >= 1 {
                let overflow = (best_strip_for_target - (input.l - delta)) / input.l;
                let (patience, window_ms) = if overflow > 0.10 {
                    (2, 120)
                } else if overflow > 0.03 {
                    (4, 280)
                } else {
                    (8, 600)
                };
                // The window restarts with every new target, so a promotion earns a fresh window.
                let elapsed = target_start.elapsed().as_millis();
                if plateau_epochs >= patience || elapsed > window_ms {
                    break 'targets;
                }
            }
        }
    }
    epochs
}

// ---------------------------------------------------------------------------------------------
// Public entry points
// ---------------------------------------------------------------------------------------------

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

/// Solver entry with optional extra static obstacles and per-piece closed rotation intervals
/// `(lo_rad, hi_rad)` (`hi < lo` wraps through `0 / 2PI`). `InputSpec::forbidden_zones` are always added as static obstacles,
/// and pieces without an explicit override use their `allowed_angles_deg` windows.
pub(crate) fn solve_with_seam<F>(
    input: &InputSpec,
    config: &SolverConfig,
    cancel: Option<&AtomicBool>,
    extra_static_obstacles: &[SpatialShape],
    angle_overrides: Option<&[Vec<(f64, f64)>]>,
    on_progress: F,
) -> Result<SolveOutcome, SolveError>
where
    F: FnMut(SolveProgress),
{
    solve_core(input, config, cancel, extra_static_obstacles, angle_overrides, on_progress)
        .map(|(outcome, _)| outcome)
}

/// Internal search statistics (exposed to unit tests).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SolveStats {
    pub seed_sets: u32,
    pub stage2_epochs: u64,
}

fn solve_core<F>(
    input: &InputSpec,
    config: &SolverConfig,
    cancel: Option<&AtomicBool>,
    extra_static_obstacles: &[SpatialShape],
    angle_overrides: Option<&[Vec<(f64, f64)>]>,
    mut on_progress: F,
) -> Result<(SolveOutcome, SolveStats), SolveError>
where
    F: FnMut(SolveProgress),
{
    let start = Instant::now();
    let mut stats = SolveStats::default();
    let set_area = validate_input_spec(input).map_err(SolveError::InvalidInput)?;
    let sheet_area = input.l * input.w;
    let n_max = (sheet_area / set_area).floor().max(0.0) as u32;

    // Fabric defect zones become static obstacles; grainline windows restrict the pose bank.
    let mut statics: Vec<SpatialShape> = extra_static_obstacles.to_vec();
    statics.extend(input.forbidden_zones.iter().map(zone_to_shape));
    let windows: Vec<Vec<(f64, f64)>> = input
        .pieces
        .iter()
        .enumerate()
        .map(|(i, piece)| {
            if let Some(custom) = angle_overrides.and_then(|o| o.get(i)).filter(|w| !w.is_empty()) {
                return Ok(custom.iter().map(|&(lo, hi)| interval_to_window(lo, hi)).collect());
            }
            match &piece.allowed_angles_deg {
                Some(w) => normalize_angle_windows(w)
                    .map_err(|e| SolveError::InvalidInput(format!("piece '{}': {e}", piece.id))),
                None => Ok(vec![(0.0, TAU)]),
            }
        })
        .collect::<Result<_, _>>()?;

    let locked = build_locked_context(input, &config.locked_placements, &statics)?;
    let pieces_per_set: usize = input
        .pieces
        .iter()
        .map(|p| p.quantity as usize)
        .sum::<usize>()
        .max(1);
    let n_cap = n_max.min((MAX_PLACEMENTS / pieces_per_set) as u32);

    // Smooth deadline headroom for the final verification and serialization.
    let budget_ms = config.effective_timeout_ms();
    // Hold back time for the final round-trip + exact validation, scaled with the largest layout
    // the sheet can hold so dense sheets still finish inside the budget.
    let set_weight: f64 = input
        .pieces
        .iter()
        .map(|p| piece_vertex_weight(p) * f64::from(p.quantity))
        .sum();
    let max_layout_sets = n_cap.saturating_add(locked.locked_set_count);
    let size_reserve_ms = (VERIFY_US_PER_VERTEX_PRIOR * set_weight * f64::from(max_layout_sets) * 1.25
        / 1e3)
        .ceil() as u64
        + 2;
    let reserve_ms = (budget_ms / 12)
        .clamp(15, 1_500)
        .max(size_reserve_ms.min(budget_ms / 2));
    let search_ms = budget_ms
        .saturating_sub(reserve_ms)
        .clamp(5, HARD_SEARCH_CAP_MS);
    let deadline = start + Duration::from_millis(search_ms);
    let stop = || should_stop(deadline, cancel);

    let pre = preprocess_pieces(input, &windows);
    let mut best = Incumbent {
        input,
        pre: &pre,
        locked: &locked,
        start,
        n_max,
        output: None,
        report: None,
        state: None,
        delta: DEFAULT_DELTA_SHEET,
        cancel,
        verify_us_per_vertex: 0.0,
    };

    // Check immediate cancellation before starting search
    if cancel.map_or(false, |c| c.load(Ordering::Relaxed)) {
        if !locked.missing_items.is_empty() {
            return Err(SolveError::UncompletableLockedSets(
                "cancelled before completing locked sets".to_string(),
            ));
        }
        let fallback = build_output_from_state(input, &pre, &locked, &[]);
        let (out, rep) = verify_candidate_roundtrip(input, fallback, None).unwrap_or_else(|| {
            let empty = OutputSpec::default();
            let rep = validate_exact(input, &empty);
            (empty, rep)
        });
        let outcome = SolveOutcome {
            output: out,
            report: rep,
            elapsed_ms: start.elapsed().as_millis() as u64,
        };
        return Ok((outcome, stats));
    }

    // Guaranteed seed: kept in memory and promoted lazily (or immediately on tiny budgets).
    let mut seed = if n_cap >= 1 {
        phase_zero_seed(input, &pre, &locked, n_cap, deadline, cancel)
    } else {
        None
    };
    stats.seed_sets = seed.as_ref().map_or(0, |(s, _)| s.complete_sets);
    if remaining_ms(deadline) <= SEED_EAGER_PROMOTE_MS {
        if let Some((st, d)) = seed.take() {
            best.promote(st, d, &mut on_progress);
        }
    }

    // Periodic super-block tiling fast path on unlocked, obstacle-free sheets.
    let mut tiled_layout = false;
    if n_cap >= 3 && locked.placements.is_empty() && locked.obstacles.is_empty() && !stop() {
        let rem = remaining_ms(deadline);
        let sb_ms = if search_ms <= 600 {
            (rem * 4 / 5).min(rem)
        } else {
            (rem * 2 / 5).clamp(250, 1_500).min(rem)
        };
        let sb_deadline = deadline.min(Instant::now() + Duration::from_millis(sb_ms));
        for &delta in &[DEFAULT_DELTA_SHEET, 0.0] {
            if let Some(tiled) =
                try_periodic_superblock_tiling(input, &pre, delta, n_cap, sb_ms, sb_deadline, cancel)
            {
                if best.promote(tiled, delta, &mut on_progress) > 0 {
                    tiled_layout = true;
                    break;
                }
            }
        }
    }

    // Fast sequential early check when n_cap == 1 (avoids rayon thread-pool contention overhead)
    if n_cap == 1 && best.sets() < 1 && !stop() {
        for &delta in &[DEFAULT_DELTA_SHEET, 1e-5, 0.0] {
            if let Some(st) = pack_greedy_sets(
                input,
                &pre,
                &locked,
                OrderingStrategy::AreaDesc,
                delta,
                1,
                PoseBudget::All,
                true,
                deadline,
                cancel,
            ) {
                if best.promote(st, delta, &mut on_progress) == 1 {
                    break;
                }
            }
        }
    }

    // Stage 1: greedy portfolio over heuristic orderings (deterministic barrier reduction)
    // Stage 1 is skipped once the super-block produced a layout: it almost never beats the tiling,
    // and its time is better spent on Stage 2.
    if best.sets() < n_cap && !stop() && !tiled_layout {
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

        let mut try_insets = vec![DEFAULT_DELTA_SHEET];
        let near_exact_fit = pre.iter().any(|p| {
            p.poses
                .iter()
                .any(|t| t.aabb_h >= input.w - 0.02 || t.aabb_w >= input.l - 0.02)
        });
        if near_exact_fit {
            try_insets.push(1e-5);
            try_insets.push(0.0);
        }

        for delta in try_insets {
            if should_stop(deadline, cancel) {
                break;
            }
            let run = |(worker_id, strat): (usize, OrderingStrategy)| {
                let st = pack_greedy_sets(
                    input,
                    &pre,
                    &locked,
                    strat,
                    delta,
                    n_cap,
                    PoseBudget::Fast,
                    true,
                    deadline,
                    cancel,
                );
                (worker_id, st)
            };
            let results: Vec<(usize, Option<PackingState>)> =
                if remaining_ms(deadline) <= STAGE1_SEQUENTIAL_MS {
                    let mut out = vec![run((0, OrderingStrategy::AreaDesc))];
                    if !should_stop(deadline, cancel) {
                        out.push(run((1, OrderingStrategy::ComplementaryPairs)));
                    }
                    out
                } else {
                    strategies.par_iter().copied().enumerate().map(run).collect()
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
                best.promote(st, delta, &mut on_progress);
            }
            if best.sets() >= n_cap {
                break;
            }
        }
    }

    // Lazy guaranteed-seed fallback when the faster paths produced fewer complete sets.
    if seed.as_ref().map_or(false, |(s, _)| s.complete_sets > best.sets()) {
        if let Some((st, d)) = seed.take() {
            best.promote(st, d, &mut on_progress);
        }
    }

    // If locked sets had missing pieces and we still failed to produce a valid completion, return explicit error
    if !locked.missing_items.is_empty() && best.report.is_none() {
        return Err(SolveError::UncompletableLockedSets(
            "could not place remaining pieces of partially locked sets within sheet bounds"
                .to_string(),
        ));
    }

    // Stage 2: Anytime target-(n_best + 1) strip minimization (prefix-frozen LNS + SA + compaction)
    if best.sets() < n_cap && best.sets() < 200 && !stop() {
        let ctx = Stage2Ctx {
            input,
            pre: &pre,
            locked: &locked,
            n_cap,
            pieces_per_set,
            seed: config.seed,
            early_stop: config.early_stop,
            deadline,
            cancel,
            set_weight,
        };
        stats.stage2_epochs = run_stage2(&ctx, &mut best, &mut on_progress);
    }

    if seed.as_ref().map_or(false, |(s, _)| s.complete_sets > best.sets()) {
        if let Some((st, d)) = seed.take() {
            best.promote(st, d, &mut on_progress);
        }
    }

    let (final_output, final_report) = match (best.output, best.report) {
        (Some(out), Some(rep)) if rep.valid => (out, rep),
        _ => {
            if !locked.missing_items.is_empty() {
                return Err(SolveError::UncompletableLockedSets(
                    "unable to validate completion for locked sets".to_string(),
                ));
            }
            // Preserve valid user-locked complete sets if deadline/cancel hit before any promotion
            let locked_only = build_output_from_state(input, &pre, &locked, &[]);
            match verify_candidate_roundtrip(input, locked_only, None) {
                Some((out, rep)) if !locked.placements.is_empty() => (out, rep),
                _ => {
                    let empty = OutputSpec::default();
                    let rep = validate_exact(input, &empty);
                    (empty, rep)
                }
            }
        }
    };

    let outcome = SolveOutcome {
        output: final_output,
        report: final_report,
        elapsed_ms: start.elapsed().as_millis() as u64,
    };
    Ok((outcome, stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BudgetPreset, ObstacleZone};

    /// Runs a timed solve in its own thread pool. Other tests' parallel work would otherwise queue
    /// ahead of the solver's tasks in the shared global pool, and wall-clock assertions would
    /// measure the test harness instead of the solver.
    fn solve_in_dedicated_pool(
        input: &InputSpec,
        cfg: &SolverConfig,
    ) -> Result<SolveOutcome, SolveError> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(rayon::current_num_threads().clamp(2, 8))
            .build()
            .expect("thread pool");
        pool.install(|| solve_with_callback(input, cfg, None, |_| {}))
    }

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
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "EXACT".into(),
                quantity: 1,
                allowed_angles_deg: None,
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
            forbidden_zones: Vec::new(),
            pieces: vec![
                PieceDef {
                    id: "A".into(),
                    quantity: 2,
                    allowed_angles_deg: None,
                    shape: PieceShape::Polygon {
                        vertices: rect_ccw(50.0, 40.0),
                    },
                },
                PieceDef {
                    id: "B".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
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
    fn test_seed_accepts_locked_only_completion_when_no_extra_set_fits() {
        // Room for exactly one set: the locked half plus its missing partner. No new set fits.
        let input = InputSpec {
            l: 120.0,
            w: 60.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "A".into(),
                quantity: 2,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: rect_ccw(50.0, 40.0),
                },
            }],
        };
        let locked_a = Placement {
            set_id: 1,
            piece_id: "A".into(),
            shape: PlacementShape::Polygon {
                vertices: vec![[5.0, 5.0], [55.0, 5.0], [55.0, 45.0], [5.0, 45.0]],
            },
        };

        let windows = vec![vec![(0.0, TAU)]];
        let pre = preprocess_pieces(&input, &windows);
        let locked = build_locked_context(&input, std::slice::from_ref(&locked_a), &[])
            .expect("locked context");
        assert_eq!(locked.locked_set_count, 1);
        assert!(!locked.missing_items.is_empty());
        let deadline = Instant::now() + Duration::from_millis(2_000);
        let (seed, _) = phase_zero_seed(&input, &pre, &locked, 1, deadline, None)
            .expect("seed must return the locked-set completion");
        assert_eq!(seed.complete_sets, 1);

        let cfg = SolverConfig {
            preset: BudgetPreset::Fast5s,
            timeout_ms: Some(60),
            seed: 7,
            early_stop: true,
            locked_placements: vec![locked_a],
        };
        let outcome = solve_with_callback(&input, &cfg, None, |_| {}).expect("completion solve");
        assert!(outcome.report.valid, "{:?}", outcome.report.violations);
        assert_eq!(outcome.report.complete_sets, 1);
    }

    #[test]
    fn test_locked_obstacle_and_restricted_angle_seam() {
        let poly = vec![[0.0, 0.0], [80.0, 0.0], [80.0, 20.0], [20.0, 20.0], [20.0, 40.0], [0.0, 40.0]];
        let input = InputSpec {
            l: 300.0,
            w: 150.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "GRAIN".into(),
                quantity: 1,
                allowed_angles_deg: None,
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
            forbidden_zones: Vec::new(),
            pieces: vec![
                PieceDef {
                    id: "SMALL_RECT".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
                    shape: PieceShape::Polygon {
                        vertices: rect_ccw(40.0, 20.0),
                    },
                },
                PieceDef {
                    id: "SMALL_CIRCLE".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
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
        let outcome = solve_in_dedicated_pool(&input, &cfg).expect("high-n tiling");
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
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "TINY".into(),
                quantity: 1,
                allowed_angles_deg: None,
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
        assert!(
            outcome.report.complete_sets >= 1_000,
            "got {} sets in {} ms",
            outcome.report.complete_sets,
            outcome.elapsed_ms
        );
    }

    fn deg(d: f64) -> f64 {
        d.to_radians()
    }

    #[test]
    fn test_wrapped_grainline_windows_clamp_along_shortest_arc() {
        let wrapped = normalize_angle_windows(&[[357.0, 3.0]]).expect("wrapped window")[0];
        let signed = normalize_angle_windows(&[[-3.0, 3.0]]).expect("signed window")[0];
        assert!(angle_diff(wrapped.0, signed.0) < 1e-12 && (wrapped.1 - signed.1).abs() < 1e-12);
        assert!((wrapped.1 - deg(6.0)).abs() < 1e-12);
        assert_eq!(interval_to_window(deg(-3.0), deg(3.0)).1, wrapped.1);

        // Inside the window: unchanged, including across 0 / 2PI.
        assert!(angle_diff(clamp_to_window(deg(2.0), wrapped), deg(2.0)) < 1e-12);
        assert!(angle_diff(clamp_to_window(deg(-2.0), wrapped), deg(358.0)) < 1e-12);
        // Outside: projected onto the nearer end along the modular arc.
        assert!(angle_diff(clamp_to_window(deg(5.0), wrapped), deg(3.0)) < 1e-12);
        assert!(angle_diff(clamp_to_window(deg(-5.0), wrapped), deg(357.0)) < 1e-12);
        assert!(angle_diff(clamp_to_window(deg(170.0), wrapped), deg(3.0)) < 1e-12);
        assert!(angle_diff(clamp_to_window(deg(190.0), wrapped), deg(357.0)) < 1e-12);

        // Every pose of a wrapped-window piece lies inside the window and `dtheta` is enabled.
        let input = InputSpec {
            l: 400.0,
            w: 200.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "WARP".into(),
                quantity: 1,
                allowed_angles_deg: Some(vec![[357.0, 3.0]]),
                shape: PieceShape::Polygon {
                    vertices: rect_ccw(120.0, 40.0),
                },
            }],
        };
        let pre = preprocess_pieces(&input, &[vec![wrapped]]);
        assert!(pre[0].poses.len() >= 2);
        for pose in &pre[0].poses {
            assert!(crate::checker::angle_in_windows(pose.theta, &[wrapped]));
            assert!(pre[0].candidate_angles[pose.interval_idx].1 > 1e-9);
        }
    }

    #[test]
    fn test_wrapped_grainline_solve_and_compaction_stay_in_window() {
        for window in [[357.0, 3.0], [-3.0, 3.0]] {
            let input = InputSpec {
                l: 700.0,
                w: 260.0,
                forbidden_zones: Vec::new(),
                pieces: vec![
                    PieceDef {
                        id: "PANEL".into(),
                        quantity: 2,
                        allowed_angles_deg: Some(vec![window]),
                        shape: PieceShape::Polygon {
                            vertices: vec![[0.0, 0.0], [180.0, 10.0], [170.0, 90.0], [10.0, 80.0]],
                        },
                    },
                    PieceDef {
                        id: "BUTTON".into(),
                        quantity: 1,
                        allowed_angles_deg: None,
                        shape: PieceShape::Circle { radius: 15.0 },
                    },
                ],
            };
            let windows = vec![normalize_angle_windows(&[window]).unwrap(), vec![(0.0, TAU)]];
            let pre = preprocess_pieces(&input, &windows);
            let locked = build_locked_context(&input, &[], &[]).unwrap();
            let deadline = Instant::now() + Duration::from_millis(2_000);
            let mut state = pack_greedy_sets(
                &input,
                &pre,
                &locked,
                OrderingStrategy::AreaDesc,
                DEFAULT_DELTA_SHEET,
                3,
                PoseBudget::Fast,
                true,
                deadline,
                None,
            )
            .expect("greedy pack");
            assert!(state.complete_sets >= 1);

            // Rebuild the index and compact with continuous rotation inside the window.
            let mut index = create_spatial_index(&input, &pre, &locked, input.l);
            for inst in &mut state.placed {
                inst.spatial_id = index.insert_piece(instance_to_spatial_shape(&input, &pre, inst));
            }
            local_compact_suffix(
                &input,
                &pre,
                &mut state.placed,
                &mut index,
                DEFAULT_DELTA_SHEET,
                f64::NEG_INFINITY,
                deadline,
                None,
            );
            for inst in &state.placed {
                if inst.piece_idx == 0 {
                    assert!(
                        crate::checker::angle_in_windows(inst.theta, &windows[0]),
                        "theta {} left window {window:?}",
                        inst.theta
                    );
                }
            }
            let out = build_output_from_state(&input, &pre, &locked, &state.placed);
            let (_, rep) = verify_candidate_roundtrip(&input, out, None).expect("compacted layout valid");
            assert_eq!(rep.complete_sets, state.complete_sets);

            let cfg = SolverConfig {
                preset: BudgetPreset::Custom,
                timeout_ms: Some(400),
                seed: 42,
                early_stop: true,
                locked_placements: Vec::new(),
            };
            let outcome = solve_with_callback(&input, &cfg, None, |_| {}).expect("solve");
            assert!(outcome.report.valid, "{:?}", outcome.report.violations);
            assert!(outcome.report.complete_sets >= 1);
        }
    }

    #[test]
    fn test_narrow_sheet_guaranteed_seed() {
        // L < W: the long panel only fits rotated by 90 degrees.
        let input = InputSpec {
            l: 120.0,
            w: 420.0,
            forbidden_zones: Vec::new(),
            pieces: vec![
                PieceDef {
                    id: "LONG".into(),
                    quantity: 2,
                    allowed_angles_deg: None,
                    shape: PieceShape::Polygon {
                        vertices: rect_ccw(300.0, 50.0),
                    },
                },
                PieceDef {
                    id: "DOT".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
                    shape: PieceShape::Circle { radius: 8.0 },
                },
            ],
        };
        let pre = preprocess_pieces(&input, &[vec![(0.0, TAU)], vec![(0.0, TAU)]]);
        let locked = build_locked_context(&input, &[], &[]).unwrap();
        let deadline = Instant::now() + Duration::from_millis(1_000);
        let (seed, _) =
            phase_zero_seed(&input, &pre, &locked, 10, deadline, None).expect("seed on narrow sheet");
        assert!(seed.complete_sets >= 1);
        let out = build_output_from_state(&input, &pre, &locked, &seed.placed);
        assert!(verify_candidate_roundtrip(&input, out, None).is_some());

        let cfg = SolverConfig {
            preset: BudgetPreset::Custom,
            timeout_ms: Some(20),
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        };
        let (outcome, stats) = solve_core(&input, &cfg, None, &[], None, |_| {}).expect("solve");
        assert!(stats.seed_sets >= 1);
        assert!(outcome.report.valid, "{:?}", outcome.report.violations);
        assert!(outcome.report.complete_sets >= 1);
    }

    #[test]
    fn test_superblock_l_shaped_tail_recovers_sets_above_tiled_rows() {
        let input = InputSpec {
            l: 1000.0,
            w: 330.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "BLOCK".into(),
                quantity: 1,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: rect_ccw(200.0, 100.0),
                },
            }],
        };
        let pre = preprocess_pieces(&input, &[vec![(0.0, TAU)]]);
        let pose_idx = pre[0]
            .poses
            .iter()
            .position(|p| (p.aabb_w - 200.0).abs() < 1e-6 && (p.aabb_h - 100.0).abs() < 1e-6)
            .expect("landscape pose");
        let tpl = &pre[0].poses[pose_idx];
        let block = vec![PlacedInstance {
            set_id: 0,
            piece_idx: 0,
            pose_idx,
            ox: 0.0,
            oy: 0.0,
            theta: tpl.theta,
            cx: tpl.centroid_offset[0],
            cy: tpl.centroid_offset[1],
            spatial_id: 0,
            right_x: tpl.aabb_w,
            top_y: tpl.aabb_h,
        }];
        let delta = DEFAULT_DELTA_SHEET;
        let (m_x, m_y) = grid_counts(input.l - 2.0 * delta, input.w - 2.0 * delta, 200.0, 100.0);
        assert_eq!((m_x, m_y), (4, 3));
        // Tile only two rows so a full-height top band remains above them.
        let mut rep = replicate_block(&block, 1, 200.0, 100.0, m_x, 2, delta, 100, 1);
        assert_eq!(rep.complete_sets, 8);
        let y_tiled = rep.y_used;
        let order = build_set_order(&input, &pre, OrderingStrategy::AreaDesc);
        let deadline = Instant::now() + Duration::from_millis(2_000);
        fill_tail_sets(&input, &pre, &order, &mut rep, 200.0, 100.0, 2, delta, 100, deadline, None);
        assert!(rep.complete_sets > 8, "tail added no sets");
        assert!(
            rep.placed.iter().any(|p| p.oy > y_tiled),
            "expected extra sets in the top band above y = {y_tiled}"
        );
        let locked = build_locked_context(&input, &[], &[]).unwrap();
        let out = build_output_from_state(&input, &pre, &locked, &rep.placed);
        let (_, report) = verify_candidate_roundtrip(&input, out, None).expect("tiled layout valid");
        assert_eq!(report.complete_sets, rep.complete_sets);
    }

    #[test]
    fn test_public_forbidden_zones_and_angle_windows_are_honored() {
        let input = InputSpec {
            l: 900.0,
            w: 300.0,
            forbidden_zones: vec![
                ObstacleZone::Polygon {
                    vertices: vec![[300.0, 0.0], [380.0, 0.0], [380.0, 220.0], [300.0, 220.0]],
                },
                ObstacleZone::Circle {
                    center: [650.0, 150.0],
                    radius: 60.0,
                },
            ],
            pieces: vec![
                PieceDef {
                    id: "WARP_A".into(),
                    quantity: 2,
                    allowed_angles_deg: Some(vec![[357.0, 3.0]]),
                    shape: PieceShape::Polygon {
                        vertices: vec![[0.0, 0.0], [140.0, 0.0], [140.0, 30.0], [40.0, 30.0], [40.0, 70.0], [0.0, 70.0]],
                    },
                },
                PieceDef {
                    id: "WARP_B".into(),
                    quantity: 1,
                    allowed_angles_deg: Some(vec![[85.0, 95.0], [265.0, 275.0]]),
                    shape: PieceShape::Polygon {
                        vertices: rect_ccw(110.0, 35.0),
                    },
                },
            ],
        };
        let cfg = SolverConfig {
            preset: BudgetPreset::Custom,
            timeout_ms: Some(500),
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        };
        let outcome = solve_with_callback(&input, &cfg, None, |p| {
            assert!(p.validation_report.valid);
        })
        .expect("constrained solve");
        assert!(outcome.report.valid, "{:?}", outcome.report.violations);
        assert!(outcome.report.complete_sets >= 2);
        // Independent re-check through the exact checker (zones clearance + angle windows).
        assert!(validate_exact(&input, &outcome.output).valid);
    }

    #[test]
    fn test_low_n_stage2_runs_multiple_epochs() {
        // Thin L pieces: small area (high n_max) but a large footprint, so only a few sets fit.
        let input = InputSpec {
            l: 600.0,
            w: 200.0,
            forbidden_zones: Vec::new(),
            pieces: vec![PieceDef {
                id: "ELL".into(),
                quantity: 1,
                allowed_angles_deg: None,
                shape: PieceShape::Polygon {
                    vertices: vec![[0.0, 0.0], [250.0, 0.0], [250.0, 20.0], [20.0, 20.0], [20.0, 180.0], [0.0, 180.0]],
                },
            }],
        };
        let cfg = SolverConfig {
            preset: BudgetPreset::Custom,
            timeout_ms: Some(700),
            seed: 7,
            early_stop: false,
            locked_placements: Vec::new(),
        };
        let (outcome, stats) = solve_core(&input, &cfg, None, &[], None, |_| {}).expect("solve");
        assert!(outcome.report.valid, "{:?}", outcome.report.violations);
        assert!(outcome.report.complete_sets >= 2);
        if outcome.report.complete_sets < outcome.report.n_max {
            assert!(
                stats.stage2_epochs >= 2,
                "Stage 2 aborted after {} epochs",
                stats.stage2_epochs
            );
        }
    }

    #[test]
    fn test_tight_250ms_deadline_compliance() {
        let raw = include_str!("../tests/fixtures/sample_trouser_and_circle.json");
        let input: InputSpec = serde_json::from_str(raw).expect("parse");
        let cfg = SolverConfig {
            preset: BudgetPreset::Custom,
            timeout_ms: Some(250),
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        };
        let t0 = Instant::now();
        let outcome = solve_in_dedicated_pool(&input, &cfg).expect("solve");
        let elapsed = t0.elapsed().as_millis();
        assert!(outcome.report.valid);
        assert!(outcome.report.complete_sets >= 1);
        assert!(elapsed <= 350, "250 ms budget took {elapsed} ms");
    }
}
