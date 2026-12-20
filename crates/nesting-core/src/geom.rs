use std::f64::consts::PI;

use smallvec::SmallVec;

use crate::model::{MAX_COORD_ABS, MAX_POLY_VERTICES, MIN_POLY_VERTICES};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Aabb {
    pub fn from_polygon(vertices: &[[f64; 2]]) -> Self {
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &[x, y] in vertices {
            if x < min_x {
                min_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
        }
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn from_circle(center: [f64; 2], radius: f64) -> Self {
        Self {
            min_x: center[0] - radius,
            min_y: center[1] - radius,
            max_x: center[0] + radius,
            max_y: center[1] + radius,
        }
    }

    #[inline]
    pub fn from_segment(a: [f64; 2], b: [f64; 2]) -> Self {
        Self {
            min_x: a[0].min(b[0]),
            min_y: a[1].min(b[1]),
            max_x: a[0].max(b[0]),
            max_y: a[1].max(b[1]),
        }
    }

    #[inline]
    pub fn translated(&self, dx: f64, dy: f64) -> Self {
        Self {
            min_x: self.min_x + dx,
            min_y: self.min_y + dy,
            max_x: self.max_x + dx,
            max_y: self.max_y + dy,
        }
    }

    #[inline]
    pub fn union(&self, other: &Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    #[inline]
    pub fn contains_point(&self, p: [f64; 2]) -> bool {
        p[0] >= self.min_x && p[0] <= self.max_x && p[1] >= self.min_y && p[1] <= self.max_y
    }

    #[inline]
    pub fn point_distance(&self, p: [f64; 2]) -> f64 {
        let dx = if p[0] < self.min_x {
            self.min_x - p[0]
        } else if p[0] > self.max_x {
            p[0] - self.max_x
        } else {
            0.0
        };
        let dy = if p[1] < self.min_y {
            self.min_y - p[1]
        } else if p[1] > self.max_y {
            p[1] - self.max_y
        } else {
            0.0
        };
        dx.hypot(dy)
    }

    #[inline]
    pub fn aabb_distance(&self, other: &Self) -> f64 {
        let dx = if self.max_x < other.min_x {
            other.min_x - self.max_x
        } else if other.max_x < self.min_x {
            self.min_x - other.max_x
        } else {
            0.0
        };
        let dy = if self.max_y < other.min_y {
            other.min_y - self.max_y
        } else if other.max_y < self.min_y {
            self.min_y - other.max_y
        } else {
            0.0
        };
        dx.hypot(dy)
    }

    #[inline]
    pub fn width(&self) -> f64 {
        self.max_x - self.min_x
    }

    #[inline]
    pub fn height(&self) -> f64 {
        self.max_y - self.min_y
    }
}

#[derive(Debug, Clone)]
pub enum GeomShape<'a> {
    Polygon(&'a [[f64; 2]]),
    Circle { center: [f64; 2], radius: f64 },
}

pub fn signed_area(vertices: &[[f64; 2]]) -> f64 {
    let n = vertices.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..n {
        let a = vertices[i];
        let b = vertices[(i + 1) % n];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * sum
}

pub fn polygon_perimeter(vertices: &[[f64; 2]]) -> f64 {
    let n = vertices.len();
    let mut perim = 0.0;
    for i in 0..n {
        let a = vertices[i];
        let b = vertices[(i + 1) % n];
        perim += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    perim
}

pub fn polygon_centroid_vertices(vertices: &[[f64; 2]]) -> [f64; 2] {
    if vertices.is_empty() {
        return [0.0, 0.0];
    }
    let mut sx = 0.0;
    let mut sy = 0.0;
    for &[x, y] in vertices {
        sx += x;
        sy += y;
    }
    let inv = 1.0 / (vertices.len() as f64);
    [sx * inv, sy * inv]
}

#[inline]
pub fn point_to_segment_witness(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> (f64, [f64; 2]) {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len_sq = abx * abx + aby * aby;
    if len_sq <= 1e-30 {
        return ((p[0] - a[0]).hypot(p[1] - a[1]), a);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len_sq).clamp(0.0, 1.0);
    let q = [a[0] + t * abx, a[1] + t * aby];
    ((p[0] - q[0]).hypot(p[1] - q[1]), q)
}

#[inline]
fn cross2(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    ax * by - ay * bx
}

#[inline]
fn point_on_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2], tol: f64) -> bool {
    let (d, _) = point_to_segment_witness(p, a, b);
    d <= tol
}

pub fn segments_intersect_witness(
    a0: [f64; 2],
    a1: [f64; 2],
    b0: [f64; 2],
    b1: [f64; 2],
) -> Option<[f64; 2]> {
    let rx = a1[0] - a0[0];
    let ry = a1[1] - a0[1];
    let sx = b1[0] - b0[0];
    let sy = b1[1] - b0[1];

    let rxs = cross2(rx, ry, sx, sy);
    let qpx = b0[0] - a0[0];
    let qpy = b0[1] - a0[1];

    // Dimensionless parallelism test: |r x s| / (|r| |s|) is the sine of the angle between
    // the segments, so micro-segments are judged by angle rather than absolute length.
    let scale = rx.hypot(ry) * sx.hypot(sy);
    if scale > 1e-30 && rxs.abs() > 1e-12 * scale {
        let t = cross2(qpx, qpy, sx, sy) / rxs;
        let u = cross2(qpx, qpy, rx, ry) / rxs;
        // Endpoint touches are covered by the Euclidean checks below.
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            let tc = t.clamp(0.0, 1.0);
            return Some([a0[0] + tc * rx, a0[1] + tc * ry]);
        }
    }

    if point_on_segment(a0, b0, b1, 1e-12) {
        return Some(a0);
    }
    if point_on_segment(a1, b0, b1, 1e-12) {
        return Some(a1);
    }
    if point_on_segment(b0, a0, a1, 1e-12) {
        return Some(b0);
    }
    if point_on_segment(b1, a0, a1, 1e-12) {
        return Some(b1);
    }

    None
}

#[inline]
pub fn segment_to_segment_witness(
    a0: [f64; 2],
    a1: [f64; 2],
    b0: [f64; 2],
    b1: [f64; 2],
) -> (f64, [f64; 2], [f64; 2]) {
    if let Some(hit) = segments_intersect_witness(a0, a1, b0, b1) {
        return (0.0, hit, hit);
    }

    let (d0, q0) = point_to_segment_witness(a0, b0, b1);
    let mut best_d = d0;
    let mut best_a = a0;
    let mut best_b = q0;

    let (d1, q1) = point_to_segment_witness(a1, b0, b1);
    if d1 < best_d {
        best_d = d1;
        best_a = a1;
        best_b = q1;
    }

    let (d2, q2) = point_to_segment_witness(b0, a0, a1);
    if d2 < best_d {
        best_d = d2;
        best_a = q2;
        best_b = b0;
    }

    let (d3, q3) = point_to_segment_witness(b1, a0, a1);
    if d3 < best_d {
        best_d = d3;
        best_a = q3;
        best_b = b1;
    }

    (best_d, best_a, best_b)
}

pub fn is_simple_polygon(vertices: &[[f64; 2]]) -> Result<(), String> {
    let n = vertices.len();
    if n < MIN_POLY_VERTICES || n > MAX_POLY_VERTICES {
        return Err(format!(
            "polygon vertex count {n} out of allowed range [{MIN_POLY_VERTICES}, {MAX_POLY_VERTICES}]"
        ));
    }
    for (idx, &[x, y]) in vertices.iter().enumerate() {
        if !x.is_finite() || !y.is_finite() {
            return Err(format!("non-finite coordinate at vertex {idx}"));
        }
        if x.abs() > MAX_COORD_ABS || y.abs() > MAX_COORD_ABS {
            return Err(format!("coordinate out of bounds at vertex {idx}"));
        }
    }
    for i in 0..n {
        let a = vertices[i];
        let b = vertices[(i + 1) % n];
        if (b[0] - a[0]).hypot(b[1] - a[1]) <= 1e-9 {
            return Err(format!(
                "duplicate/degenerate consecutive vertices at index {i}"
            ));
        }
    }
    for i in 0..n {
        let prev = vertices[(i + n - 1) % n];
        let curr = vertices[i];
        let next = vertices[(i + 1) % n];
        let e1x = curr[0] - prev[0];
        let e1y = curr[1] - prev[1];
        let e2x = next[0] - curr[0];
        let e2y = next[1] - curr[1];
        let len1 = e1x.hypot(e1y);
        let len2 = e2x.hypot(e2y);
        let cross = cross2(e1x, e1y, e2x, e2y);
        let dot = e1x * e2x + e1y * e2y;
        if cross.abs() <= 1e-12 * len1 * len2 && dot <= 0.0 {
            return Err(format!("degenerate 0-degree fold-back at vertex {i}"));
        }
    }
    for i in 0..n {
        let a0 = vertices[i];
        let a1 = vertices[(i + 1) % n];
        let aabb_a = Aabb::from_segment(a0, a1);
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let b0 = vertices[j];
            let b1 = vertices[(j + 1) % n];
            let aabb_b = Aabb::from_segment(b0, b1);
            if aabb_a.aabb_distance(&aabb_b) > 1e-10 {
                continue;
            }
            let (d, _, _) = segment_to_segment_witness(a0, a1, b0, b1);
            if d <= 1e-12 {
                return Err(format!("self-intersecting polygon edges ({i}, {j})"));
            }
        }
    }

    let area = signed_area(vertices);
    if !(area > 1e-6) {
        return Err(format!(
            "polygon must have strictly positive CCW area (got {area:.9})"
        ));
    }
    Ok(())
}

pub fn point_in_or_on_polygon(p: [f64; 2], poly: &[[f64; 2]]) -> bool {
    point_in_or_on_polygon_offset(p, poly, [0.0, 0.0])
}

#[inline]
pub fn point_in_or_on_polygon_offset(p: [f64; 2], poly: &[[f64; 2]], offset: [f64; 2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let q = [p[0] - offset[0], p[1] - offset[1]];
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let (d, _) = point_to_segment_witness(q, a, b);
        if d <= 1e-12 {
            return true;
        }
    }
    let mut inside = false;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x_int = a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if q[0] < x_int {
                inside = !inside;
            }
        }
    }
    inside
}

pub fn circle_circle_distance_witness(
    ca: [f64; 2],
    ra: f64,
    cb: [f64; 2],
    rb: f64,
) -> (f64, [f64; 2], [f64; 2]) {
    let dx = cb[0] - ca[0];
    let dy = cb[1] - ca[1];
    let d_center = dx.hypot(dy);
    let (ux, uy) = if d_center > 1e-15 {
        (dx / d_center, dy / d_center)
    } else {
        (1.0, 0.0)
    };
    let r_sum = ra + rb;
    if d_center <= r_sum {
        let p = if d_center + rb <= ra {
            cb
        } else if d_center + ra <= rb {
            ca
        } else if d_center > 1e-15 {
            let t = (((ra * ra - rb * rb) / d_center) + d_center) * 0.5;
            let tc = t.clamp(0.0, d_center);
            [ca[0] + ux * tc, ca[1] + uy * tc]
        } else {
            ca
        };
        (0.0, p, p)
    } else {
        let dist = d_center - r_sum;
        let wa = [ca[0] + ux * ra, ca[1] + uy * ra];
        let wb = [cb[0] - ux * rb, cb[1] - uy * rb];
        (dist, wa, wb)
    }
}

pub fn polygon_circle_distance_witness(
    poly: &[[f64; 2]],
    center: [f64; 2],
    radius: f64,
) -> (f64, [f64; 2], [f64; 2]) {
    let n = poly.len();
    let mut best_d = f64::INFINITY;
    let mut best_q = poly[0];
    for i in 0..n {
        let (d, q) = point_to_segment_witness(center, poly[i], poly[(i + 1) % n]);
        if d < best_d {
            best_d = d;
            best_q = q;
        }
    }
    if point_in_or_on_polygon(center, poly) {
        return (0.0, center, center);
    }
    if best_d <= radius {
        return (0.0, best_q, best_q);
    }
    let ux = (best_q[0] - center[0]) / best_d;
    let uy = (best_q[1] - center[1]) / best_d;
    let wb = [center[0] + ux * radius, center[1] + uy * radius];
    (best_d - radius, best_q, wb)
}

pub fn polygon_polygon_distance_witness(
    poly_a: &[[f64; 2]],
    poly_b: &[[f64; 2]],
) -> (f64, [f64; 2], [f64; 2]) {
    let na = poly_a.len();
    let nb = poly_b.len();
    let mut best_d = f64::INFINITY;
    let mut best_a = poly_a[0];
    let mut best_b = poly_b[0];

    for i in 0..na {
        let a0 = poly_a[i];
        let a1 = poly_a[(i + 1) % na];
        for j in 0..nb {
            let b0 = poly_b[j];
            let b1 = poly_b[(j + 1) % nb];
            let (d, pa, pb) = segment_to_segment_witness(a0, a1, b0, b1);
            if d == 0.0 {
                return (0.0, pa, pb);
            }
            if d < best_d {
                best_d = d;
                best_a = pa;
                best_b = pb;
            }
        }
    }

    if point_in_or_on_polygon(poly_a[0], poly_b) {
        return (0.0, poly_a[0], poly_a[0]);
    }
    if point_in_or_on_polygon(poly_b[0], poly_a) {
        return (0.0, poly_b[0], poly_b[0]);
    }

    (best_d, best_a, best_b)
}

pub fn exact_shape_distance_witness(
    a: GeomShape<'_>,
    b: GeomShape<'_>,
) -> (f64, [f64; 2], [f64; 2]) {
    match (a, b) {
        (
            GeomShape::Circle {
                center: ca,
                radius: ra,
            },
            GeomShape::Circle {
                center: cb,
                radius: rb,
            },
        ) => circle_circle_distance_witness(ca, ra, cb, rb),
        (GeomShape::Polygon(poly), GeomShape::Circle { center, radius }) => {
            polygon_circle_distance_witness(poly, center, radius)
        }
        (GeomShape::Circle { center, radius }, GeomShape::Polygon(poly)) => {
            let (d, w_poly, w_circ) = polygon_circle_distance_witness(poly, center, radius);
            (d, w_circ, w_poly)
        }
        (GeomShape::Polygon(pa), GeomShape::Polygon(pb)) => {
            polygon_polygon_distance_witness(pa, pb)
        }
    }
}

/// Andrew's monotone chain convex hull in CCW order.
pub fn convex_hull(vertices: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if vertices.len() <= 3 {
        return vertices.to_vec();
    }
    let mut pts: Vec<[f64; 2]> = vertices.to_vec();
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() <= 1e-12 && (a[1] - b[1]).abs() <= 1e-12);
    if pts.len() <= 2 {
        return pts;
    }

    let mut lower: Vec<[f64; 2]> = Vec::with_capacity(pts.len());
    for &p in &pts {
        while lower.len() >= 2 {
            let o = lower[lower.len() - 2];
            let a = lower[lower.len() - 1];
            if cross2(a[0] - o[0], a[1] - o[1], p[0] - o[0], p[1] - o[1]) <= 1e-12 {
                lower.pop();
            } else {
                break;
            }
        }
        lower.push(p);
    }

    let mut upper: Vec<[f64; 2]> = Vec::with_capacity(pts.len());
    for &p in pts.iter().rev() {
        while upper.len() >= 2 {
            let o = upper[upper.len() - 2];
            let a = upper[upper.len() - 1];
            if cross2(a[0] - o[0], a[1] - o[1], p[0] - o[0], p[1] - o[1]) <= 1e-12 {
                upper.pop();
            } else {
                break;
            }
        }
        upper.push(p);
    }

    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Minimum-height Oriented Bounding Box principal alignment angle (radians).
/// Rotating `vertices` by the returned angle aligns the longest/minimum-height edge horizontally.
pub fn min_height_obb_angle(vertices: &[[f64; 2]]) -> f64 {
    let hull = convex_hull(vertices);
    let n = hull.len();
    if n < 2 {
        return 0.0;
    }
    let mut best_angle = 0.0;
    let mut best_height = f64::INFINITY;
    let mut best_area = f64::INFINITY;

    for i in 0..n {
        let a = hull[i];
        let b = hull[(i + 1) % n];
        let ex = b[0] - a[0];
        let ey = b[1] - a[1];
        if ex.hypot(ey) <= 1e-12 {
            continue;
        }
        let edge_angle = ey.atan2(ex);
        let rot = -edge_angle;
        let (s, c) = rot.sin_cos();
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &[px, py] in &hull {
            let rx = c * px - s * py;
            let ry = s * px + c * py;
            min_x = min_x.min(rx);
            max_x = max_x.max(rx);
            min_y = min_y.min(ry);
            max_y = max_y.max(ry);
        }
        let w = max_x - min_x;
        let h = max_y - min_y;
        let area = w * h;
        // Prefer orientation where horizontal extent >= vertical extent (minimum strip height)
        let (cand_rot, cand_h) = if h > w {
            (rot + PI * 0.5, w)
        } else {
            (rot, h)
        };
        if cand_h < best_height - 1e-6 || ((cand_h - best_height).abs() <= 1e-6 && area < best_area)
        {
            best_height = cand_h;
            best_area = area;
            best_angle = cand_rot.rem_euclid(2.0 * PI);
        }
    }
    best_angle
}

/// Minimum-area Oriented Bounding Box alignment angle (radians), oriented so the rotated
/// box is at least as wide as it is tall. Ties prefer the lower height.
pub fn min_area_obb_angle(vertices: &[[f64; 2]]) -> f64 {
    let hull = convex_hull(vertices);
    let n = hull.len();
    if n < 2 {
        return 0.0;
    }
    let mut best_angle = 0.0;
    let mut best_area = f64::INFINITY;
    let mut best_height = f64::INFINITY;
    for i in 0..n {
        let a = hull[i];
        let b = hull[(i + 1) % n];
        let ex = b[0] - a[0];
        let ey = b[1] - a[1];
        if ex.hypot(ey) <= 1e-12 {
            continue;
        }
        let rot = -ey.atan2(ex);
        let (s, c) = rot.sin_cos();
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &[px, py] in &hull {
            let rx = c * px - s * py;
            let ry = s * px + c * py;
            min_x = min_x.min(rx);
            max_x = max_x.max(rx);
            min_y = min_y.min(ry);
            max_y = max_y.max(ry);
        }
        let w = max_x - min_x;
        let h = max_y - min_y;
        let area = w * h;
        let (cand_rot, cand_h) = if h > w { (rot + PI * 0.5, w) } else { (rot, h) };
        let rel = 1e-9 * best_area.max(1.0);
        if area < best_area - rel || ((area - best_area).abs() <= rel && cand_h < best_height) {
            best_area = area;
            best_height = cand_h;
            best_angle = cand_rot.rem_euclid(2.0 * PI);
        }
    }
    best_angle
}

/// Rotation (radians, in `[0, 2PI)`) that aligns the longest polygon edge with the +X axis.
pub fn longest_edge_angle(vertices: &[[f64; 2]]) -> f64 {
    let n = vertices.len();
    let mut best_len = 0.0;
    let mut best_angle = 0.0;
    for i in 0..n {
        let a = vertices[i];
        let b = vertices[(i + 1) % n];
        let ex = b[0] - a[0];
        let ey = b[1] - a[1];
        let len = ex.hypot(ey);
        if len > best_len {
            best_len = len;
            best_angle = (-ey.atan2(ex)).rem_euclid(2.0 * PI);
        }
    }
    best_angle
}

#[derive(Debug, Clone)]
struct BvhNode {
    aabb: Aabb,
    left_or_start: u32,
    right_or_count: u32,
    is_leaf: bool,
}

#[derive(Debug, Clone)]
pub struct EdgeBvh {
    nodes: Vec<BvhNode>,
    edge_indices: Vec<u32>,
}

impl EdgeBvh {
    const LEAF_MAX: usize = 4;

    pub fn build(vertices: &[[f64; 2]]) -> Self {
        let n = vertices.len();
        if n == 0 {
            return Self {
                nodes: Vec::new(),
                edge_indices: Vec::new(),
            };
        }
        let mut edge_indices: Vec<u32> = (0..n as u32).collect();
        let mut edge_aabbs: Vec<Aabb> = Vec::with_capacity(n);
        let mut edge_mids: Vec<[f64; 2]> = Vec::with_capacity(n);
        for i in 0..n {
            let a = vertices[i];
            let b = vertices[(i + 1) % n];
            edge_aabbs.push(Aabb::from_segment(a, b));
            edge_mids.push([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]);
        }

        let mut nodes = Vec::with_capacity(2 * n);
        Self::build_rec(
            0,
            n,
            &mut edge_indices,
            &edge_aabbs,
            &edge_mids,
            &mut nodes,
        );
        Self {
            nodes,
            edge_indices,
        }
    }

    fn build_rec(
        start: usize,
        end: usize,
        edge_indices: &mut [u32],
        edge_aabbs: &[Aabb],
        edge_mids: &[[f64; 2]],
        nodes: &mut Vec<BvhNode>,
    ) -> u32 {
        let mut aabb = edge_aabbs[edge_indices[start] as usize];
        for &ei in &edge_indices[(start + 1)..end] {
            aabb = aabb.union(&edge_aabbs[ei as usize]);
        }
        let count = end - start;
        let node_idx = nodes.len() as u32;
        if count <= Self::LEAF_MAX {
            nodes.push(BvhNode {
                aabb,
                left_or_start: start as u32,
                right_or_count: count as u32,
                is_leaf: true,
            });
            return node_idx;
        }

        let mut mid_aabb = Aabb {
            min_x: f64::INFINITY,
            min_y: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            max_y: f64::NEG_INFINITY,
        };
        for &ei in &edge_indices[start..end] {
            let m = edge_mids[ei as usize];
            mid_aabb.min_x = mid_aabb.min_x.min(m[0]);
            mid_aabb.max_x = mid_aabb.max_x.max(m[0]);
            mid_aabb.min_y = mid_aabb.min_y.min(m[1]);
            mid_aabb.max_y = mid_aabb.max_y.max(m[1]);
        }
        let split_x = mid_aabb.width() >= mid_aabb.height();
        let mid = start + count / 2;
        edge_indices[start..end].select_nth_unstable_by(mid - start, |&i, &j| {
            let ma = edge_mids[i as usize];
            let mb = edge_mids[j as usize];
            if split_x {
                ma[0].total_cmp(&mb[0])
            } else {
                ma[1].total_cmp(&mb[1])
            }
        });

        nodes.push(BvhNode {
            aabb,
            left_or_start: 0,
            right_or_count: 0,
            is_leaf: false,
        });
        let left = Self::build_rec(start, mid, edge_indices, edge_aabbs, edge_mids, nodes);
        let right = Self::build_rec(mid, end, edge_indices, edge_aabbs, edge_mids, nodes);
        nodes[node_idx as usize].left_or_start = left;
        nodes[node_idx as usize].right_or_count = right;
        node_idx
    }

    pub fn root_aabb(&self) -> Option<Aabb> {
        self.nodes.first().map(|n| n.aabb)
    }

    /// Exact minimum solid distance between two offset polygons if strictly `< cutoff`.
    /// Returns `None` iff exact solid distance is `>= cutoff`.
    pub fn polygon_polygon_distance_below(
        bvh_a: &EdgeBvh,
        poly_a: &[[f64; 2]],
        off_a: [f64; 2],
        bvh_b: &EdgeBvh,
        poly_b: &[[f64; 2]],
        off_b: [f64; 2],
        cutoff: f64,
    ) -> Option<(f64, [f64; 2], [f64; 2])> {
        if bvh_a.nodes.is_empty() || bvh_b.nodes.is_empty() {
            return None;
        }
        let root_a = bvh_a.nodes[0].aabb.translated(off_a[0], off_a[1]);
        let root_b = bvh_b.nodes[0].aabb.translated(off_b[0], off_b[1]);
        let root_lb = root_a.aabb_distance(&root_b);
        if root_lb >= cutoff {
            return None;
        }

        // Containment check whenever AABBs overlap so deep solid nesting is never missed
        if root_lb == 0.0 {
            let pa0 = [poly_a[0][0] + off_a[0], poly_a[0][1] + off_a[1]];
            if root_b.contains_point(pa0) && point_in_or_on_polygon_offset(pa0, poly_b, off_b) {
                return Some((0.0, pa0, pa0));
            }
            let pb0 = [poly_b[0][0] + off_b[0], poly_b[0][1] + off_b[1]];
            if root_a.contains_point(pb0) && point_in_or_on_polygon_offset(pb0, poly_a, off_a) {
                return Some((0.0, pb0, pb0));
            }
        }

        let na = poly_a.len();
        let nb = poly_b.len();
        let mut best_d = cutoff;
        let mut found: Option<([f64; 2], [f64; 2])> = None;

        let mut stack: SmallVec<[(u32, u32, f64); 64]> = SmallVec::new();
        stack.push((0, 0, root_lb));

        while let Some((ia, ib, lb)) = stack.pop() {
            if lb >= best_d {
                continue;
            }
            let node_a = &bvh_a.nodes[ia as usize];
            let node_b = &bvh_b.nodes[ib as usize];
            if node_a.is_leaf && node_b.is_leaf {
                let sa = node_a.left_or_start as usize;
                let ea = sa + node_a.right_or_count as usize;
                let sb = node_b.left_or_start as usize;
                let eb = sb + node_b.right_or_count as usize;
                for &idx_a in &bvh_a.edge_indices[sa..ea] {
                    let i = idx_a as usize;
                    let a0 = [poly_a[i][0] + off_a[0], poly_a[i][1] + off_a[1]];
                    let i1 = (i + 1) % na;
                    let a1 = [poly_a[i1][0] + off_a[0], poly_a[i1][1] + off_a[1]];
                    for &idx_b in &bvh_b.edge_indices[sb..eb] {
                        let j = idx_b as usize;
                        let b0 = [poly_b[j][0] + off_b[0], poly_b[j][1] + off_b[1]];
                        let j1 = (j + 1) % nb;
                        let b1 = [poly_b[j1][0] + off_b[0], poly_b[j1][1] + off_b[1]];
                        let (d, wa, wb) = segment_to_segment_witness(a0, a1, b0, b1);
                        if d == 0.0 {
                            return Some((0.0, wa, wb));
                        }
                        if d < best_d {
                            best_d = d;
                            found = Some((wa, wb));
                        }
                    }
                }
            } else if node_a.is_leaf
                || (!node_b.is_leaf
                    && node_b.aabb.width() + node_b.aabb.height()
                        > node_a.aabb.width() + node_a.aabb.height())
            {
                let aa = node_a.aabb.translated(off_a[0], off_a[1]);
                let bl = node_b.left_or_start;
                let br = node_b.right_or_count;
                let dl = aa.aabb_distance(&bvh_b.nodes[bl as usize].aabb.translated(off_b[0], off_b[1]));
                let dr = aa.aabb_distance(&bvh_b.nodes[br as usize].aabb.translated(off_b[0], off_b[1]));
                if dl <= dr {
                    if dr < best_d {
                        stack.push((ia, br, dr));
                    }
                    if dl < best_d {
                        stack.push((ia, bl, dl));
                    }
                } else {
                    if dl < best_d {
                        stack.push((ia, bl, dl));
                    }
                    if dr < best_d {
                        stack.push((ia, br, dr));
                    }
                }
            } else {
                let ab = node_b.aabb.translated(off_b[0], off_b[1]);
                let al = node_a.left_or_start;
                let ar = node_a.right_or_count;
                let dl = bvh_a.nodes[al as usize].aabb.translated(off_a[0], off_a[1]).aabb_distance(&ab);
                let dr = bvh_a.nodes[ar as usize].aabb.translated(off_a[0], off_a[1]).aabb_distance(&ab);
                if dl <= dr {
                    if dr < best_d {
                        stack.push((ar, ib, dr));
                    }
                    if dl < best_d {
                        stack.push((al, ib, dl));
                    }
                } else {
                    if dl < best_d {
                        stack.push((al, ib, dl));
                    }
                    if dr < best_d {
                        stack.push((ar, ib, dr));
                    }
                }
            }
        }

        found.map(|(wa, wb)| (best_d, wa, wb))
    }

    /// Exact minimum solid distance between an offset polygon and a circle if strictly `< cutoff`.
    pub fn polygon_circle_distance_below(
        &self,
        poly: &[[f64; 2]],
        off: [f64; 2],
        center: [f64; 2],
        radius: f64,
        cutoff: f64,
    ) -> Option<(f64, [f64; 2], [f64; 2])> {
        if self.nodes.is_empty() {
            return None;
        }
        let root_aabb = self.nodes[0].aabb.translated(off[0], off[1]);
        let max_edge_dist = radius + cutoff;
        let root_lb = root_aabb.point_distance(center);
        if root_lb >= max_edge_dist {
            return None;
        }

        if root_aabb.contains_point(center) && point_in_or_on_polygon_offset(center, poly, off) {
            return Some((0.0, center, center));
        }

        let n = poly.len();
        let mut best_edge_d = max_edge_dist;
        let mut best_q: Option<[f64; 2]> = None;

        let mut stack: SmallVec<[(u32, f64); 32]> = SmallVec::new();
        stack.push((0, root_lb));

        while let Some((idx, lb)) = stack.pop() {
            if lb >= best_edge_d {
                continue;
            }
            let node = &self.nodes[idx as usize];
            if node.is_leaf {
                let s = node.left_or_start as usize;
                let e = s + node.right_or_count as usize;
                for &ei in &self.edge_indices[s..e] {
                    let i = ei as usize;
                    let a = [poly[i][0] + off[0], poly[i][1] + off[1]];
                    let i1 = (i + 1) % n;
                    let b = [poly[i1][0] + off[0], poly[i1][1] + off[1]];
                    let (d, q) = point_to_segment_witness(center, a, b);
                    if d <= radius {
                        return Some((0.0, q, q));
                    }
                    if d < best_edge_d {
                        best_edge_d = d;
                        best_q = Some(q);
                    }
                }
            } else {
                let l = node.left_or_start;
                let r = node.right_or_count;
                let dl = self.nodes[l as usize]
                    .aabb
                    .translated(off[0], off[1])
                    .point_distance(center);
                let dr = self.nodes[r as usize]
                    .aabb
                    .translated(off[0], off[1])
                    .point_distance(center);
                if dl <= dr {
                    if dr < best_edge_d {
                        stack.push((r, dr));
                    }
                    if dl < best_edge_d {
                        stack.push((l, dl));
                    }
                } else {
                    if dl < best_edge_d {
                        stack.push((l, dl));
                    }
                    if dr < best_edge_d {
                        stack.push((r, dr));
                    }
                }
            }
        }

        let q = best_q?;
        let solid_d = best_edge_d - radius;
        if solid_d < cutoff {
            let ux = (q[0] - center[0]) / best_edge_d;
            let uy = (q[1] - center[1]) / best_edge_d;
            let wb = [center[0] + ux * radius, center[1] + uy * radius];
            Some((solid_d, q, wb))
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub enum SpatialShape {
    Polygon {
        vertices: Vec<[f64; 2]>,
        aabb: Aabb,
        bvh: EdgeBvh,
        area: f64,
    },
    Circle {
        center: [f64; 2],
        radius: f64,
        aabb: Aabb,
    },
}

impl SpatialShape {
    pub fn polygon(vertices: Vec<[f64; 2]>) -> Self {
        let aabb = Aabb::from_polygon(&vertices);
        let bvh = EdgeBvh::build(&vertices);
        let area = signed_area(&vertices).abs();
        Self::Polygon {
            vertices,
            aabb,
            bvh,
            area,
        }
    }

    pub fn circle(center: [f64; 2], radius: f64) -> Self {
        let aabb = Aabb::from_circle(center, radius);
        Self::Circle {
            center,
            radius,
            aabb,
        }
    }

    #[inline]
    pub fn aabb(&self) -> &Aabb {
        match self {
            SpatialShape::Polygon { aabb, .. } => aabb,
            SpatialShape::Circle { aabb, .. } => aabb,
        }
    }

    /// Exact X extent `(min_x, max_x)` of the shape clipped to the horizontal band
    /// `y_lo <= y <= y_hi`, or `None` when the shape does not reach into the band.
    ///
    /// For polygons the extremes of the clipped region lie either on a vertex inside the band
    /// or where an edge crosses a band boundary; for circles it is the widest chord in the band.
    pub fn x_span_in_y_band(&self, y_lo: f64, y_hi: f64) -> Option<(f64, f64)> {
        if !(y_lo <= y_hi) {
            return None;
        }
        let aabb = self.aabb();
        if aabb.max_y < y_lo || aabb.min_y > y_hi {
            return None;
        }
        match self {
            SpatialShape::Circle { center, radius, .. } => {
                let dy = if center[1] < y_lo {
                    y_lo - center[1]
                } else if center[1] > y_hi {
                    center[1] - y_hi
                } else {
                    0.0
                };
                if dy > *radius {
                    return None;
                }
                let half = (radius * radius - dy * dy).max(0.0).sqrt();
                Some((center[0] - half, center[0] + half))
            }
            SpatialShape::Polygon { vertices, .. } => {
                if aabb.min_y >= y_lo && aabb.max_y <= y_hi {
                    return Some((aabb.min_x, aabb.max_x));
                }
                let mut lo = f64::INFINITY;
                let mut hi = f64::NEG_INFINITY;
                let n = vertices.len();
                for i in 0..n {
                    let a = vertices[i];
                    let b = vertices[(i + 1) % n];
                    if a[1] >= y_lo && a[1] <= y_hi {
                        lo = lo.min(a[0]);
                        hi = hi.max(a[0]);
                    }
                    let (ey_min, ey_max) = if a[1] <= b[1] { (a[1], b[1]) } else { (b[1], a[1]) };
                    if ey_max - ey_min <= 0.0 {
                        continue;
                    }
                    for yb in [y_lo, y_hi] {
                        if yb > ey_min && yb < ey_max {
                            let t = (yb - a[1]) / (b[1] - a[1]);
                            let x = a[0] + t * (b[0] - a[0]);
                            lo = lo.min(x);
                            hi = hi.max(x);
                        }
                    }
                }
                if lo <= hi {
                    Some((lo, hi))
                } else {
                    None
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum CandRef<'a> {
    Polygon {
        local_vertices: &'a [[f64; 2]],
        bvh: &'a EdgeBvh,
        local_w: f64,
        local_h: f64,
        offset: [f64; 2],
    },
    Circle {
        center: [f64; 2],
        radius: f64,
    },
}

impl<'a> CandRef<'a> {
    #[inline]
    pub fn aabb(&self) -> Aabb {
        match *self {
            CandRef::Polygon {
                local_w,
                local_h,
                offset,
                ..
            } => Aabb {
                min_x: offset[0],
                min_y: offset[1],
                max_x: offset[0] + local_w,
                max_y: offset[1] + local_h,
            },
            CandRef::Circle { center, radius } => Aabb::from_circle(center, radius),
        }
    }

    #[inline]
    fn collides_with(&self, obs: &SpatialShape, g_safe: f64) -> bool {
        let cand_aabb = self.aabb();
        if cand_aabb.aabb_distance(obs.aabb()) >= g_safe {
            return false;
        }
        match (*self, obs) {
            (
                CandRef::Circle {
                    center: ca,
                    radius: ra,
                },
                SpatialShape::Circle {
                    center: cb,
                    radius: rb,
                    ..
                },
            ) => {
                let d_center = (ca[0] - cb[0]).hypot(ca[1] - cb[1]);
                !(d_center - (ra + rb) >= g_safe)
            }
            (
                CandRef::Circle { center, radius },
                SpatialShape::Polygon { vertices, bvh, .. },
            ) => bvh
                .polygon_circle_distance_below(vertices, [0.0, 0.0], center, radius, g_safe)
                .is_some(),
            (
                CandRef::Polygon {
                    local_vertices,
                    bvh,
                    offset,
                    ..
                },
                SpatialShape::Circle { center, radius, .. },
            ) => bvh
                .polygon_circle_distance_below(local_vertices, offset, *center, *radius, g_safe)
                .is_some(),
            (
                CandRef::Polygon {
                    local_vertices,
                    bvh,
                    offset,
                    ..
                },
                SpatialShape::Polygon {
                    vertices: ov,
                    bvh: obvh,
                    ..
                },
            ) => EdgeBvh::polygon_polygon_distance_below(
                bvh,
                local_vertices,
                offset,
                obvh,
                ov,
                [0.0, 0.0],
                g_safe,
            )
            .is_some(),
        }
    }
}

#[derive(Clone, Copy)]
pub enum CandTemplate<'a> {
    Polygon {
        local_vertices: &'a [[f64; 2]],
        bvh: &'a EdgeBvh,
        aabb_w: f64,
        aabb_h: f64,
    },
    Circle {
        radius: f64,
    },
}

impl<'a> CandTemplate<'a> {
    #[inline]
    pub fn aabb_w(&self) -> f64 {
        match *self {
            CandTemplate::Polygon { aabb_w, .. } => aabb_w,
            CandTemplate::Circle { radius } => 2.0 * radius,
        }
    }

    #[inline]
    pub fn aabb_h(&self) -> f64 {
        match *self {
            CandTemplate::Polygon { aabb_h, .. } => aabb_h,
            CandTemplate::Circle { radius } => 2.0 * radius,
        }
    }

    #[inline]
    pub fn at(&self, ox: f64, oy: f64) -> CandRef<'a> {
        match *self {
            CandTemplate::Polygon {
                local_vertices,
                bvh,
                aabb_w,
                aabb_h,
            } => CandRef::Polygon {
                local_vertices,
                bvh,
                local_w: aabb_w,
                local_h: aabb_h,
                offset: [ox, oy],
            },
            CandTemplate::Circle { radius } => CandRef::Circle {
                center: [ox + radius, oy + radius],
                radius,
            },
        }
    }
}

#[derive(Debug, Clone)]
struct SpatialEntry {
    shape: SpatialShape,
    is_static: bool,
    cell_bounds: (usize, usize, usize, usize),
}

/// Bounded uniform spatial grid (`cols * rows <= 65_536`) paired with flat `EdgeBvh` narrow-phase.
#[derive(Debug, Clone)]
pub struct SpatialIndex {
    cell_size: f64,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<usize>>,
    entries: Vec<SpatialEntry>,
}

const MAX_GRID_CELLS: usize = 65_536;

impl SpatialIndex {
    pub fn new(sheet_l: f64, sheet_w: f64, approx_piece_size: f64) -> Self {
        let mut cell_size = approx_piece_size.clamp(32.0, 2048.0);
        let l = sheet_l.max(1.0);
        let w = sheet_w.max(1.0);
        let min_cell_for_cap = ((l * w) / (MAX_GRID_CELLS as f64)).sqrt();
        if cell_size < min_cell_for_cap {
            cell_size = min_cell_for_cap;
        }
        let mut cols = ((l / cell_size).ceil() as usize).max(1);
        let mut rows = ((w / cell_size).ceil() as usize).max(1);
        while cols.saturating_mul(rows) > MAX_GRID_CELLS {
            cell_size *= 1.25;
            cols = ((l / cell_size).ceil() as usize).max(1);
            rows = ((w / cell_size).ceil() as usize).max(1);
        }
        Self {
            cell_size,
            cols,
            rows,
            cells: vec![Vec::new(); cols * rows],
            entries: Vec::new(),
        }
    }

    pub fn grid_cell_count(&self) -> usize {
        self.cells.len()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn shape(&self, id: usize) -> &SpatialShape {
        &self.entries[id].shape
    }

    pub fn is_static(&self, id: usize) -> bool {
        self.entries[id].is_static
    }

    #[inline]
    fn cell_range(&self, aabb: &Aabb, pad: f64) -> (usize, usize, usize, usize) {
        let inv = 1.0 / self.cell_size;
        let x0 = (((aabb.min_x - pad) * inv).floor() as isize).clamp(0, (self.cols - 1) as isize)
            as usize;
        let x1 = (((aabb.max_x + pad) * inv).floor() as isize).clamp(0, (self.cols - 1) as isize)
            as usize;
        let y0 = (((aabb.min_y - pad) * inv).floor() as isize).clamp(0, (self.rows - 1) as isize)
            as usize;
        let y1 = (((aabb.max_y + pad) * inv).floor() as isize).clamp(0, (self.rows - 1) as isize)
            as usize;
        (x0, x1, y0, y1)
    }

    fn insert_internal(&mut self, shape: SpatialShape, is_static: bool) -> usize {
        let id = self.entries.len();
        let bounds = self.cell_range(shape.aabb(), 0.0);
        for ry in bounds.2..=bounds.3 {
            let row_off = ry * self.cols;
            for cx in bounds.0..=bounds.1 {
                self.cells[row_off + cx].push(id);
            }
        }
        self.entries.push(SpatialEntry {
            shape,
            is_static,
            cell_bounds: bounds,
        });
        id
    }

    pub fn insert_static_obstacle(&mut self, shape: SpatialShape) -> usize {
        self.insert_internal(shape, true)
    }

    pub fn insert_piece(&mut self, shape: SpatialShape) -> usize {
        self.insert_internal(shape, false)
    }

    /// Removes all entries inserted after `saved_len` in O(removed_entries) with zero grid cloning.
    pub fn rollback_to(&mut self, saved_len: usize) {
        while self.entries.len() > saved_len {
            let id = self.entries.len() - 1;
            let entry = self.entries.pop().unwrap();
            let (x0, x1, y0, y1) = entry.cell_bounds;
            for ry in y0..=y1 {
                let row_off = ry * self.cols;
                for cx in x0..=x1 {
                    let bucket = &mut self.cells[row_off + cx];
                    if let Some(pos) = bucket.iter().rposition(|&v| v == id) {
                        bucket.swap_remove(pos);
                    }
                }
            }
        }
    }

    pub fn update_piece(&mut self, id: usize, shape: SpatialShape) {
        let old = self.entries[id].cell_bounds;
        let new_bounds = self.cell_range(shape.aabb(), 0.0);
        if old != new_bounds {
            for ry in old.2..=old.3 {
                let row_off = ry * self.cols;
                for cx in old.0..=old.1 {
                    let bucket = &mut self.cells[row_off + cx];
                    if let Some(pos) = bucket.iter().position(|&v| v == id) {
                        bucket.swap_remove(pos);
                    }
                }
            }
            for ry in new_bounds.2..=new_bounds.3 {
                let row_off = ry * self.cols;
                for cx in new_bounds.0..=new_bounds.1 {
                    self.cells[row_off + cx].push(id);
                }
            }
            self.entries[id].cell_bounds = new_bounds;
        }
        self.entries[id].shape = shape;
    }

    pub fn collides_at(&self, cand: &CandRef<'_>, g_safe: f64) -> bool {
        self.collides_at_inner(cand, None, g_safe)
    }

    pub fn collides_at_excluding(&self, cand: &CandRef<'_>, exclude_id: usize, g_safe: f64) -> bool {
        self.collides_at_inner(cand, Some(exclude_id), g_safe)
    }

    fn collides_at_inner(&self, cand: &CandRef<'_>, exclude_id: Option<usize>, g_safe: f64) -> bool {
        self.first_blocker(cand, exclude_id, g_safe).is_some()
    }

    /// Id of the first indexed entry closer than `g_safe` to `cand`, if any.
    fn first_blocker(&self, cand: &CandRef<'_>, exclude_id: Option<usize>, g_safe: f64) -> Option<usize> {
        let aabb = cand.aabb();
        let (x0, x1, y0, y1) = self.cell_range(&aabb, g_safe);
        let mut checked: SmallVec<[usize; 32]> = SmallVec::new();
        for ry in y0..=y1 {
            let row_off = ry * self.cols;
            for cx in x0..=x1 {
                for &id in &self.cells[row_off + cx] {
                    if exclude_id == Some(id) {
                        continue;
                    }
                    if checked.contains(&id) {
                        continue;
                    }
                    checked.push(id);
                    if cand.collides_with(&self.entries[id].shape, g_safe) {
                        return Some(id);
                    }
                }
            }
        }
        None
    }

    /// Unique ids of entries registered in grid cells overlapping `[x0, x1] x [y0, y1]`.
    fn ids_in_region(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> SmallVec<[usize; 64]> {
        let region = Aabb {
            min_x: x0,
            min_y: y0,
            max_x: x1,
            max_y: y1,
        };
        let (cx0, cx1, ry0, ry1) = self.cell_range(&region, 0.0);
        let mut ids: SmallVec<[usize; 64]> = SmallVec::new();
        for ry in ry0..=ry1 {
            let row_off = ry * self.cols;
            for cx in cx0..=cx1 {
                ids.extend_from_slice(&self.cells[row_off + cx]);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Leftmost collision-free X for `tpl` at height `y` inside `[x_min, x_max]`.
    ///
    /// Only grid rows overlapping the candidate's clearance band `[y - g, y + h + g]` are
    /// queried. Each obstacle contributes exact band-clipped contact anchors on both sides
    /// (`band_max_x + g` to its right, `band_min_x - w - g` to its left); anchors are probed in
    /// ascending order and the first free one is polished leftward by exponential backoff and
    /// binary search inside a verified `[blocked, free]` bracket. The returned X is always a
    /// verified collision-free position.
    pub fn slide_left_exact(
        &self,
        tpl: &CandTemplate<'_>,
        y: f64,
        x_min: f64,
        x_max: f64,
        g_safe: f64,
    ) -> Option<f64> {
        self.slide_left_inner(tpl, y, x_min, x_max, g_safe, None, 12)
    }

    /// [`Self::slide_left_exact`] with a coarse 5-step binary polish (sub-millimetre for brackets
    /// up to 32 mm). Intended for ranking many candidate positions; the returned X is still a
    /// verified collision-free position and can be refined with an exact slide afterwards.
    pub fn slide_left_coarse(
        &self,
        tpl: &CandTemplate<'_>,
        y: f64,
        x_min: f64,
        x_max: f64,
        g_safe: f64,
    ) -> Option<f64> {
        self.slide_left_inner(tpl, y, x_min, x_max, g_safe, None, 5)
    }

    /// [`Self::slide_left_exact`] ignoring entry `exclude_id` (used to re-slide a placed piece).
    pub fn slide_left_exact_excluding(
        &self,
        tpl: &CandTemplate<'_>,
        y: f64,
        x_min: f64,
        x_max: f64,
        g_safe: f64,
        exclude_id: usize,
    ) -> Option<f64> {
        self.slide_left_inner(tpl, y, x_min, x_max, g_safe, Some(exclude_id), 12)
    }

    fn slide_left_inner(
        &self,
        tpl: &CandTemplate<'_>,
        y: f64,
        x_min: f64,
        x_max: f64,
        g_safe: f64,
        exclude: Option<usize>,
        polish_iters: usize,
    ) -> Option<f64> {
        if !(x_max >= x_min - 1e-12) {
            return None;
        }
        let x_max = x_max.max(x_min);
        let blocked =
            |x: f64| -> bool { self.collides_at_inner(&tpl.at(x, y), exclude, g_safe) };
        if !blocked(x_min) {
            return Some(x_min);
        }

        let cand_w = tpl.aabb_w();
        let cand_h = tpl.aabb_h();
        let y_lo = y - g_safe;
        let y_hi = y + cand_h + g_safe;

        let mut anchors: SmallVec<[f64; 64]> = SmallVec::new();
        // Right contact anchor of each obstacle in the band, used to jump past a known blocker.
        let mut band_after: SmallVec<[(usize, f64); 64]> = SmallVec::new();
        for id in self.ids_in_region(x_min - g_safe, x_max + cand_w + g_safe, y_lo, y_hi) {
            if exclude == Some(id) {
                continue;
            }
            let shape = &self.entries[id].shape;
            let Some((band_min_x, band_max_x)) = shape.x_span_in_y_band(y_lo, y_hi) else {
                continue;
            };
            let x_after = band_max_x + g_safe;
            band_after.push((id, x_after));
            if x_after >= x_min && x_after <= x_max {
                anchors.push(x_after);
            }
            let x_before = band_min_x - cand_w - g_safe;
            if x_before >= x_min && x_before <= x_max {
                anchors.push(x_before);
            }
            // Concave obstacles wider than the candidate may hide an interior pocket.
            let oa = shape.aabb();
            if matches!(shape, SpatialShape::Polygon { .. }) && oa.width() > cand_w + 2.0 * g_safe {
                let mid_x = oa.min_x + 0.35 * oa.width();
                if mid_x >= x_min && mid_x <= x_max {
                    anchors.push(mid_x);
                }
            }
        }
        anchors.push(x_max);
        anchors.sort_by(|a, b| a.total_cmp(b));
        anchors.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

        // Anchors are probed left to right. After a probe is blocked by obstacle B, anchors left of
        // B's right contact anchor are skipped: positions nesting into B from the right are still
        // reached by the leftward backoff/polish from the next free anchor.
        let mut last_blocked = x_min;
        let mut skip_below = f64::NEG_INFINITY;
        for &x_cand in &anchors {
            if x_cand < skip_below && x_cand < x_max {
                continue;
            }
            if let Some(blocker) = self.first_blocker(&tpl.at(x_cand, y), exclude, g_safe) {
                last_blocked = x_cand;
                if let Some(&(_, after)) = band_after.iter().find(|&&(id, _)| id == blocker) {
                    skip_below = skip_below.max(after - 1e-9);
                }
                continue;
            }
            let mut hi = x_cand;
            let mut lo = last_blocked;
            if hi - lo > 1e-4 {
                // Exponential-backoff contact bracket moving leftward from the free anchor.
                let mut step = ((hi - lo) * 0.25).clamp(0.5, 32.0);
                while hi - step > lo {
                    let probe = hi - step;
                    if !blocked(probe) {
                        hi = probe;
                        step = (step * 1.5).min(hi - lo);
                    } else {
                        lo = probe;
                        break;
                    }
                }
                // Binary polish strictly inside verified [lo (blocked), hi (free)].
                if blocked(lo) {
                    for _ in 0..polish_iters {
                        let mid = 0.5 * (lo + hi);
                        if blocked(mid) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                } else {
                    hi = lo;
                }
            }
            return Some(hi);
        }
        None
    }

    /// Lowest reachable collision-free Y for `tpl` at fixed `ox`, searching downward from a
    /// start height `y_start` toward `y_min` (8-step binary polish). Returns `None` when the
    /// start position itself collides; otherwise the result is a verified free position.
    pub fn slide_down_exact(
        &self,
        tpl: &CandTemplate<'_>,
        ox: f64,
        y_min: f64,
        y_start: f64,
        g_safe: f64,
    ) -> Option<f64> {
        self.slide_down_inner(tpl, ox, y_min, y_start, g_safe, None)
    }

    /// [`Self::slide_down_exact`] ignoring entry `exclude_id`.
    pub fn slide_down_exact_excluding(
        &self,
        tpl: &CandTemplate<'_>,
        ox: f64,
        y_min: f64,
        y_start: f64,
        g_safe: f64,
        exclude_id: usize,
    ) -> Option<f64> {
        self.slide_down_inner(tpl, ox, y_min, y_start, g_safe, Some(exclude_id))
    }

    fn slide_down_inner(
        &self,
        tpl: &CandTemplate<'_>,
        ox: f64,
        y_min: f64,
        y_start: f64,
        g_safe: f64,
        exclude: Option<usize>,
    ) -> Option<f64> {
        let blocked =
            |y: f64| -> bool { self.collides_at_inner(&tpl.at(ox, y), exclude, g_safe) };
        if blocked(y_start) {
            return None;
        }
        if y_start <= y_min + 1e-9 {
            return Some(y_start);
        }
        if !blocked(y_min) {
            return Some(y_min);
        }
        let mut lo = y_min;
        let mut hi = y_start;
        // Exponential-backoff bracket from the free start, then binary polish.
        let mut step = ((hi - lo) * 0.125).clamp(0.25, 16.0);
        while hi - step > lo {
            let probe = hi - step;
            if !blocked(probe) {
                hi = probe;
                step *= 2.0;
            } else {
                lo = probe;
                break;
            }
        }
        for _ in 0..8 {
            let mid = 0.5 * (lo + hi);
            if blocked(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(hi)
    }

    /// Samples interior void anchor candidates inside bounding boxes of placed non-convex polygons
    /// so small pieces and circles can nest inside C/U pockets.
    pub fn sample_concave_pocket_anchors(
        &self,
        cand_w: f64,
        cand_h: f64,
        x_min: f64,
        x_max: f64,
        y_min: f64,
        y_max: f64,
        g_safe: f64,
    ) -> SmallVec<[[f64; 2]; 16]> {
        let mut out: SmallVec<[[f64; 2]; 16]> = SmallVec::new();
        for entry in &self.entries {
            let SpatialShape::Polygon {
                vertices,
                aabb,
                area,
                ..
            } = &entry.shape
            else {
                continue;
            };
            let box_area = aabb.width() * aabb.height();
            if box_area <= 1e-6 || *area > 0.88 * box_area {
                continue;
            }
            if aabb.width() < cand_w + 2.0 * g_safe || aabb.height() < cand_h + 2.0 * g_safe {
                continue;
            }
            let inner_x0 = (aabb.min_x + g_safe).max(x_min);
            let inner_x1 = (aabb.max_x - cand_w - g_safe).min(x_max);
            let inner_y0 = (aabb.min_y + g_safe).max(y_min);
            let inner_y1 = (aabb.max_y - cand_h - g_safe).min(y_max);
            if inner_x1 < inner_x0 || inner_y1 < inner_y0 {
                continue;
            }
            for ix in 0..3 {
                let fx = (ix as f64 + 0.5) / 3.0;
                let ox = inner_x0 + fx * (inner_x1 - inner_x0);
                for iy in 0..3 {
                    let fy = (iy as f64 + 0.5) / 3.0;
                    let oy = inner_y0 + fy * (inner_y1 - inner_y0);
                    let probe_center = [ox + 0.5 * cand_w, oy + 0.5 * cand_h];
                    if !point_in_or_on_polygon(probe_center, vertices) {
                        out.push([ox, oy]);
                        if out.len() >= 16 {
                            return out;
                        }
                    }
                }
            }
        }
        out
    }

    /// Candidate bottom-edge Y levels for a piece of height `cand_h` inside `[y_min, y_max]`.
    ///
    /// Priority levels come first: the band limits plus the contact levels (resting on top of,
    /// or tucked under) of the 24 rightmost obstacles on the active frontier, and mid-pocket
    /// levels of their concave members. Buried interior contact levels are appended afterwards
    /// as an evenly sampled tail, so callers that stop early still probe the frontier.
    pub fn candidate_y_levels(
        &self,
        cand_h: f64,
        y_min: f64,
        y_max: f64,
        g_safe: f64,
    ) -> SmallVec<[f64; 64]> {
        const FRONTIER: usize = 24;
        const MAX_PRIORITY: usize = 12;
        const MAX_INTERIOR: usize = 4;

        let mut out: SmallVec<[f64; 64]> = SmallVec::new();
        if !(y_max >= y_min - 1e-9) {
            return out;
        }
        let y_max = y_max.max(y_min);

        let push_levels = |shape: &SpatialShape, ys: &mut Vec<f64>| {
            let oa = shape.aabb();
            let y_top = oa.max_y + g_safe;
            if y_top >= y_min && y_top <= y_max {
                ys.push(y_top);
            }
            let y_below = oa.min_y - g_safe - cand_h;
            if y_below >= y_min && y_below <= y_max {
                ys.push(y_below);
            }
            if let SpatialShape::Polygon { area, .. } = shape {
                let box_area = oa.width() * oa.height();
                if box_area > 1e-6 && *area < 0.85 * box_area && oa.height() > cand_h + 2.0 * g_safe
                {
                    ys.push((0.5 * (oa.min_y + oa.max_y) - 0.5 * cand_h).clamp(y_min, y_max));
                }
            }
        };

        // Split entries into the rightmost frontier and the buried interior.
        let mut order: Vec<(f64, usize)> = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.shape.aabb().max_x, i))
            .collect();
        let split = order.len().saturating_sub(FRONTIER);
        if split > 0 {
            order.select_nth_unstable_by(split, |a, b| a.0.total_cmp(&b.0));
        }

        let mut pri: Vec<f64> = vec![y_min, y_max];
        for &(_, id) in &order[split..] {
            push_levels(&self.entries[id].shape, &mut pri);
        }
        pri.sort_by(|a, b| a.total_cmp(b));
        pri.dedup_by(|a, b| (*a - *b).abs() < 0.25);
        let pri = subsample_keep_ends(&pri, MAX_PRIORITY);

        let mut interior: Vec<f64> = Vec::new();
        for &(_, id) in &order[..split] {
            push_levels(&self.entries[id].shape, &mut interior);
        }
        interior.sort_by(|a, b| a.total_cmp(b));
        interior.dedup_by(|a, b| (*a - *b).abs() < 0.25);
        interior.retain(|y| pri.iter().all(|p| (p - *y).abs() >= 0.25));
        let interior = subsample_keep_ends(&interior, MAX_INTERIOR);

        out.extend_from_slice(&pri);
        out.extend_from_slice(&interior);
        out
    }
}

/// Evenly subsamples a sorted slice down to at most `cap` values, always keeping both ends.
fn subsample_keep_ends(values: &[f64], cap: usize) -> Vec<f64> {
    if values.len() <= cap || cap < 2 {
        return values.iter().copied().take(cap).collect();
    }
    let step = (values.len() - 1) as f64 / (cap - 1) as f64;
    let mut out: Vec<f64> = (0..cap)
        .map(|k| values[(((k as f64) * step).round() as usize).min(values.len() - 1)])
        .collect();
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rotate_poly(verts: &[[f64; 2]], theta: f64, tx: f64, ty: f64) -> Vec<[f64; 2]> {
        let (s, c) = theta.sin_cos();
        verts
            .iter()
            .map(|&[x, y]| [c * x - s * y + tx, s * x + c * y + ty])
            .collect()
    }

    #[test]
    fn test_crossing_micro_segments_fail_simplicity() {
        // Two non-adjacent 8e-7 mm edges on the top boundary cross at (5 + d/2, 10 + d/2).
        let d = 8e-7 / std::f64::consts::SQRT_2;
        let twisted = vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [5.0 + d, 10.0],
            [5.0, 10.0 + d],
            [5.0 + d, 10.0 + d],
            [5.0, 10.0],
            [0.0, 10.0],
        ];
        assert!(signed_area(&twisted) > 1e-6);
        let err = is_simple_polygon(&twisted).expect_err("micro bow-tie must be rejected");
        assert!(err.contains("self-intersecting"), "unexpected error: {err}");

        let hit = segments_intersect_witness(twisted[3], twisted[4], twisted[5], twisted[6])
            .expect("micro segments cross");
        assert!((hit[0] - (5.0 + 0.5 * d)).abs() < 1e-12);
        assert!((hit[1] - (10.0 + 0.5 * d)).abs() < 1e-12);

        // Same micro-scale detour without the crossing stays simple.
        let notch = vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [5.0 + d, 10.0],
            [5.0 + d, 10.0 + d],
            [5.0, 10.0 + d],
            [5.0, 10.0],
            [0.0, 10.0],
        ];
        assert!(is_simple_polygon(&notch).is_ok());
    }

    #[test]
    fn test_segment_intersection_endpoint_touch_and_parallel_separation() {
        // T-junction touch at an endpoint is still reported.
        let hit = segments_intersect_witness([0.0, 0.0], [10.0, 0.0], [5.0, 0.0], [5.0, 5.0]);
        assert_eq!(hit, Some([5.0, 0.0]));
        // Parallel segments 2e-5 apart never intersect.
        assert!(segments_intersect_witness([0.0, 0.0], [1e4, 0.0], [0.0, 2e-5], [1e4, 2e-5])
            .is_none());
        // Zero-length segment does not divide by zero.
        assert!(segments_intersect_witness([0.0, 0.0], [0.0, 0.0], [1.0, 1.0], [2.0, 2.0])
            .is_none());
    }

    #[test]
    fn test_edge_bvh_matches_bruteforce() {
        let poly_a = vec![
            [0.0, 0.0],
            [80.0, 0.0],
            [80.0, 18.0],
            [22.0, 18.0],
            [22.0, 62.0],
            [80.0, 62.0],
            [80.0, 80.0],
            [40.0, 80.0],
            [0.0, 80.0],
            [0.0, 40.0],
        ];
        let poly_b = vec![
            [0.0, 0.0],
            [35.0, 0.0],
            [35.0, 10.0],
            [12.0, 10.0],
            [12.0, 28.0],
            [0.0, 28.0],
        ];
        let cutoff = 1.005;
        let mut rng = fastrand::Rng::with_seed(1337);

        for _ in 0..250 {
            let ta = rng.f64() * 2.0 * PI;
            let tb = rng.f64() * 2.0 * PI;
            let ax = rng.f64() * 140.0 - 20.0;
            let ay = rng.f64() * 140.0 - 20.0;
            let bx = rng.f64() * 140.0 - 20.0;
            let by = rng.f64() * 140.0 - 20.0;

            let va_local = rotate_poly(&poly_a, ta, 0.0, 0.0);
            let vb_local = rotate_poly(&poly_b, tb, 0.0, 0.0);
            let bvh_a = EdgeBvh::build(&va_local);
            let bvh_b = EdgeBvh::build(&vb_local);

            let va_world: Vec<[f64; 2]> = va_local.iter().map(|&[x, y]| [x + ax, y + ay]).collect();
            let vb_world: Vec<[f64; 2]> = vb_local.iter().map(|&[x, y]| [x + bx, y + by]).collect();

            let (brute_d, _, _) = polygon_polygon_distance_witness(&va_world, &vb_world);
            let bvh_res = EdgeBvh::polygon_polygon_distance_below(
                &bvh_a,
                &va_local,
                [ax, ay],
                &bvh_b,
                &vb_local,
                [bx, by],
                cutoff,
            );

            assert_eq!(
                brute_d < cutoff,
                bvh_res.is_some(),
                "mismatch at brute_d={brute_d}, bvh={bvh_res:?}"
            );
            if let Some((bvh_d, _, _)) = bvh_res {
                assert!(
                    (brute_d - bvh_d).abs() < 1e-11,
                    "distance mismatch: brute={brute_d}, bvh={bvh_d}"
                );
            }
        }
    }

    #[test]
    fn test_spatial_index_cell_cap_and_concave_pocket() {
        let huge = SpatialIndex::new(1_000_000.0, 1_000_000.0, 50.0);
        assert!(huge.grid_cell_count() <= MAX_GRID_CELLS);

        // C-shape with open pocket [20..100] x [20..80]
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
        let mut idx = SpatialIndex::new(300.0, 200.0, 60.0);
        idx.insert_piece(SpatialShape::polygon(c_poly));
        let anchors = idx.sample_concave_pocket_anchors(20.0, 20.0, 0.0, 280.0, 0.0, 180.0, 1.005);
        assert!(!anchors.is_empty(), "must find interior void anchors inside C-pocket");

        let circle = CandTemplate::Circle { radius: 10.0 };
        let valid_pocket = anchors
            .iter()
            .any(|&[ox, oy]| !idx.collides_at(&circle.at(ox, oy), 1.005));
        assert!(valid_pocket, "circle should fit cleanly inside concave C-pocket");
    }
}
