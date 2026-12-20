use serde::de::{self, Deserializer};
use serde::ser::{self, SerializeMap, SerializeSeq, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use thiserror::Error;

pub const MAX_SHEET_DIM: f64 = 1_000_000.0;
pub const MAX_PIECE_TYPES: usize = 30;
pub const MAX_TOTAL_QTY: u32 = 40;
pub const MIN_POLY_VERTICES: usize = 3;
pub const MAX_POLY_VERTICES: usize = 256;
pub const MAX_COORD_ABS: f64 = 1e7;
pub const MAX_RADIUS: f64 = 500_000.0;

pub const MAX_FORBIDDEN_ZONES: usize = 64;
pub const MAX_ANGLE_WINDOWS: usize = 16;

/// Sheet area `l * w`, or `0.0` when either dimension is non-finite, non-positive,
/// or the product overflows.
pub fn safe_sheet_area(l: f64, w: f64) -> f64 {
    if l.is_finite() && w.is_finite() && l > 0.0 && w > 0.0 {
        let area = l * w;
        if area.is_finite() {
            return area;
        }
    }
    0.0
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InputSpec {
    #[serde(rename = "L")]
    pub l: f64,
    #[serde(rename = "W")]
    pub w: f64,
    pub pieces: Vec<PieceDef>,
    /// Fabric defect / forbidden regions every placed piece must keep `>= 1 mm` away from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden_zones: Vec<ObstacleZone>,
}

/// A forbidden region on the sheet: either a simple CCW polygon or a solid disc.
#[derive(Debug, Clone, PartialEq)]
pub enum ObstacleZone {
    Polygon { vertices: Vec<[f64; 2]> },
    Circle { center: [f64; 2], radius: f64 },
}

#[derive(Deserialize)]
struct RawObstacleZone {
    vertices: Option<Vec<[f64; 2]>>,
    center: Option<[f64; 2]>,
    radius: Option<f64>,
}

impl<'de> Deserialize<'de> for ObstacleZone {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = RawObstacleZone::deserialize(deserializer)?;
        match (raw.vertices, raw.center, raw.radius) {
            (Some(vertices), None, None) => Ok(ObstacleZone::Polygon { vertices }),
            (None, Some(center), Some(radius)) => Ok(ObstacleZone::Circle { center, radius }),
            _ => Err(de::Error::custom(
                "forbidden zone must specify either 'vertices' or both 'center' and 'radius'",
            )),
        }
    }
}

impl Serialize for ObstacleZone {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            ObstacleZone::Polygon { vertices } => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("vertices", vertices)?;
                map.end()
            }
            ObstacleZone::Circle { center, radius } => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("center", center)?;
                map.serialize_entry("radius", radius)?;
                map.end()
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum PieceShape {
    Polygon { vertices: Vec<[f64; 2]> },
    Circle { radius: f64 },
}

#[derive(Debug, Clone)]
pub struct PieceDef {
    pub id: String,
    pub quantity: u32,
    pub shape: PieceShape,
    /// Optional grainline windows `[lo_deg, hi_deg]` (CCW rotation relative to the
    /// input definition); `hi < lo` wraps through 0°. Ignored for circles.
    pub allowed_angles_deg: Option<Vec<[f64; 2]>>,
}

#[derive(Deserialize)]
struct RawPieceDef {
    id: String,
    quantity: u32,
    vertices: Option<Vec<[f64; 2]>>,
    radius: Option<f64>,
    #[serde(default)]
    allowed_angles_deg: Option<Vec<[f64; 2]>>,
}

impl<'de> Deserialize<'de> for PieceDef {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = RawPieceDef::deserialize(deserializer)?;
        match (raw.vertices, raw.radius) {
            (Some(vertices), None) => Ok(PieceDef {
                id: raw.id,
                quantity: raw.quantity,
                shape: PieceShape::Polygon { vertices },
                allowed_angles_deg: raw.allowed_angles_deg,
            }),
            (None, Some(radius)) => Ok(PieceDef {
                id: raw.id,
                quantity: raw.quantity,
                shape: PieceShape::Circle { radius },
                allowed_angles_deg: raw.allowed_angles_deg,
            }),
            (Some(_), Some(_)) => Err(de::Error::custom(format!(
                "piece '{}' cannot specify both 'vertices' and 'radius'",
                raw.id
            ))),
            (None, None) => Err(de::Error::custom(format!(
                "piece '{}' must specify either 'vertices' or 'radius'",
                raw.id
            ))),
        }
    }
}

impl Serialize for PieceDef {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let len = 3 + usize::from(self.allowed_angles_deg.is_some());
        let mut map = serializer.serialize_map(Some(len))?;
        map.serialize_entry("id", &self.id)?;
        map.serialize_entry("quantity", &self.quantity)?;
        match &self.shape {
            PieceShape::Polygon { vertices } => map.serialize_entry("vertices", vertices)?,
            PieceShape::Circle { radius } => map.serialize_entry("radius", radius)?,
        }
        if let Some(windows) = &self.allowed_angles_deg {
            map.serialize_entry("allowed_angles_deg", windows)?;
        }
        map.end()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OutputSpec {
    pub placements: Vec<Placement>,
}

impl OutputSpec {
    pub fn roundtrip_12(&self) -> Result<OutputSpec, String> {
        let json = serde_json::to_string(self).map_err(|e| format!("serialize error: {e}"))?;
        serde_json::from_str(&json).map_err(|e| format!("deserialize roundtrip error: {e}"))
    }
}

#[derive(Debug, Clone)]
pub enum PlacementShape {
    Polygon { vertices: Vec<[f64; 2]> },
    Circle { center: [f64; 2] },
}

#[derive(Debug, Clone)]
pub struct Placement {
    pub set_id: u32,
    pub piece_id: String,
    pub shape: PlacementShape,
}

#[derive(Deserialize)]
struct RawPlacement {
    set_id: u32,
    piece_id: String,
    vertices: Option<Vec<[f64; 2]>>,
    center: Option<[f64; 2]>,
}

impl<'de> Deserialize<'de> for Placement {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = RawPlacement::deserialize(deserializer)?;
        match (raw.vertices, raw.center) {
            (Some(vertices), None) => Ok(Placement {
                set_id: raw.set_id,
                piece_id: raw.piece_id,
                shape: PlacementShape::Polygon { vertices },
            }),
            (None, Some(center)) => Ok(Placement {
                set_id: raw.set_id,
                piece_id: raw.piece_id,
                shape: PlacementShape::Circle { center },
            }),
            (Some(_), Some(_)) => Err(de::Error::custom(format!(
                "placement for '{}' cannot specify both 'vertices' and 'center'",
                raw.piece_id
            ))),
            (None, None) => Err(de::Error::custom(format!(
                "placement for '{}' must specify either 'vertices' or 'center'",
                raw.piece_id
            ))),
        }
    }
}

pub fn format_coord_12_string(v: f64) -> Result<String, String> {
    if !v.is_finite() {
        return Err(format!("non-finite coordinate: {v}"));
    }
    let clean = if v.abs() < 0.5e-12 { 0.0 } else { v };
    let formatted = format!("{clean:.12}");
    if formatted == "-0.000000000000" {
        Ok("0.000000000000".to_string())
    } else {
        Ok(formatted)
    }
}

struct Fixed12Coord(f64);

impl Serialize for Fixed12Coord {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let text = format_coord_12_string(self.0).map_err(ser::Error::custom)?;
        let raw = RawValue::from_string(text).map_err(ser::Error::custom)?;
        raw.serialize(serializer)
    }
}

struct Fixed12Point([f64; 2]);

impl Serialize for Fixed12Point {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(2))?;
        seq.serialize_element(&Fixed12Coord(self.0[0]))?;
        seq.serialize_element(&Fixed12Coord(self.0[1]))?;
        seq.end()
    }
}

struct Fixed12Vertices<'a>(&'a [[f64; 2]]);

impl<'a> Serialize for Fixed12Vertices<'a> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for pt in self.0 {
            seq.serialize_element(&Fixed12Point(*pt))?;
        }
        seq.end()
    }
}

impl Serialize for Placement {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("set_id", &self.set_id)?;
        map.serialize_entry("piece_id", &self.piece_id)?;
        match &self.shape {
            PlacementShape::Polygon { vertices } => {
                map.serialize_entry("vertices", &Fixed12Vertices(vertices))?;
            }
            PlacementShape::Circle { center } => {
                map.serialize_entry("center", &Fixed12Point(*center))?;
            }
        }
        map.end()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViolationKind {
    SchemaError,
    IncompleteSet,
    RigidFitError,
    OutOfBounds,
    ClearanceViolation,
    ForbiddenZoneViolation,
    AngleConstraintViolation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Violation {
    pub kind: ViolationKind,
    pub message: String,
    pub placement_index_a: Option<usize>,
    pub placement_index_b: Option<usize>,
    pub set_id_a: Option<u32>,
    pub piece_id_a: Option<String>,
    pub set_id_b: Option<u32>,
    pub piece_id_b: Option<String>,
    pub witness_a: Option<[f64; 2]>,
    pub witness_b: Option<[f64; 2]>,
    pub distance_mm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub complete_sets: u32,
    pub n_max: u32,
    pub sheet_area_mm2: f64,
    pub set_area_mm2: f64,
    pub wasted_area_mm2: f64,
    pub utilization_pct: f64,
    pub min_clearance_mm: Option<f64>,
    pub truncated: bool,
    pub violations: Vec<Violation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BudgetPreset {
    Fast5s,
    Balanced30s,
    Max115s,
    Custom,
}

impl Default for BudgetPreset {
    fn default() -> Self {
        BudgetPreset::Fast5s
    }
}

impl BudgetPreset {
    pub fn default_timeout_ms(self) -> u64 {
        match self {
            BudgetPreset::Fast5s => 5_000,
            BudgetPreset::Balanced30s => 30_000,
            BudgetPreset::Max115s => 115_000,
            BudgetPreset::Custom => 30_000,
        }
    }
}

pub type LockedPlacement = Placement;

fn default_seed() -> u64 {
    42
}

fn default_early_stop() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolverConfig {
    #[serde(default)]
    pub preset: BudgetPreset,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_early_stop")]
    pub early_stop: bool,
    #[serde(default)]
    pub locked_placements: Vec<LockedPlacement>,
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            preset: BudgetPreset::Fast5s,
            timeout_ms: None,
            seed: 42,
            early_stop: true,
            locked_placements: Vec::new(),
        }
    }
}

impl SolverConfig {
    pub fn effective_timeout_ms(&self) -> u64 {
        self.timeout_ms
            .unwrap_or_else(|| self.preset.default_timeout_ms())
            .clamp(10, 115_000)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolveProgress {
    pub complete_sets: u32,
    pub n_max: u32,
    pub wasted_area_mm2: f64,
    pub utilization_pct: f64,
    pub elapsed_ms: u64,
    pub strip_length_mm: f64,
    pub best_output: OutputSpec,
    pub validation_report: ValidationReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolveOutcome {
    pub output: OutputSpec,
    pub report: ValidationReport,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchFileRecord {
    pub file_name: String,
    pub piece_types: usize,
    pub pieces_per_set: u32,
    pub max_vertices: usize,
    pub set_area_mm2: f64,
    pub n_max: u32,
    pub complete_sets: u32,
    pub wasted_area_mm2: f64,
    pub utilization_pct: f64,
    pub elapsed_ms: u64,
    pub valid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchSummary {
    pub files_evaluated: usize,
    pub valid_count: usize,
    pub invalid_count: usize,
    pub total_sets: u64,
    pub mean_sets: f64,
    pub mean_utilization_pct: f64,
    pub median_utilization_pct: f64,
    pub mean_wasted_area_mm2: f64,
    pub p50_ms: u64,
    pub p95_ms: u64,
    pub max_ms: u64,
    pub seed: u64,
    pub timeout_ms: u64,
    /// Server-side job identifier of the sweep that produced this summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<u64>,
    pub records: Vec<BenchFileRecord>,
}

impl BenchSummary {
    pub fn from_records(records: Vec<BenchFileRecord>, seed: u64, timeout_ms: u64) -> Self {
        let n = records.len();
        if n == 0 {
            return Self {
                files_evaluated: 0,
                valid_count: 0,
                invalid_count: 0,
                total_sets: 0,
                mean_sets: 0.0,
                mean_utilization_pct: 0.0,
                median_utilization_pct: 0.0,
                mean_wasted_area_mm2: 0.0,
                p50_ms: 0,
                p95_ms: 0,
                max_ms: 0,
                seed,
                timeout_ms,
                job_id: None,
                records,
            };
        }

        let valid_count = records.iter().filter(|r| r.valid).count();
        let invalid_count = n - valid_count;
        let total_sets: u64 = records.iter().map(|r| r.complete_sets as u64).sum();
        let mean_sets = (total_sets as f64) / (n as f64);
        let mean_utilization_pct =
            records.iter().map(|r| r.utilization_pct).sum::<f64>() / (n as f64);
        let mean_wasted_area_mm2 =
            records.iter().map(|r| r.wasted_area_mm2).sum::<f64>() / (n as f64);

        let mut utils: Vec<f64> = records.iter().map(|r| r.utilization_pct).collect();
        utils.sort_by(|a, b| a.total_cmp(b));
        let median_utilization_pct = if n % 2 == 1 {
            utils[n / 2]
        } else {
            0.5 * (utils[n / 2 - 1] + utils[n / 2])
        };

        let mut times: Vec<u64> = records.iter().map(|r| r.elapsed_ms).collect();
        times.sort_unstable();
        let p50_ms = times[(n - 1) * 50 / 100];
        let p95_ms = times[(n - 1) * 95 / 100];
        let max_ms = *times.last().unwrap_or(&0);

        Self {
            files_evaluated: n,
            valid_count,
            invalid_count,
            total_sets,
            mean_sets,
            mean_utilization_pct,
            median_utilization_pct,
            mean_wasted_area_mm2,
            p50_ms,
            p95_ms,
            max_ms,
            seed,
            timeout_ms,
            job_id: None,
            records,
        }
    }
}

#[derive(Debug, Error)]
pub enum SolveError {
    #[error("invalid input specification: {0}")]
    InvalidInput(String),
    #[error("invalid locked placements ({} violations)", .0.violations.len())]
    InvalidLockedPlacements(ValidationReport),
    #[error("unable to complete locked sets: {0}")]
    UncompletableLockedSets(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_raw_value_12_decimal_serialization_and_negative_zero() {
        let out = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "R1".to_string(),
                    shape: PlacementShape::Polygon {
                        vertices: vec![
                            [-0.0, 1e-15],
                            [10.5, -1e-13],
                            [1234.1234567890123, 0.0000001],
                        ],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "C1".to_string(),
                    shape: PlacementShape::Circle {
                        center: [-0.0, 45.25],
                    },
                },
            ],
        };
        let json = serde_json::to_string(&out).expect("serialize");
        assert!(
            json.contains("[0.000000000000,0.000000000000]"),
            "negative zero and sub-1e-12 must normalize to 0.000000000000: {json}"
        );
        assert!(
            json.contains("0.000000100000"),
            "small finite values must serialize without scientific notation: {json}"
        );
        assert!(!json.contains("e-"), "must not contain scientific notation: {json}");
        assert!(!json.contains("E-"), "must not contain scientific notation: {json}");
        assert!(
            !json.contains("-0.000000000000"),
            "must not emit negative zero token: {json}"
        );

        // Must reject non-finite floats
        let bad = OutputSpec {
            placements: vec![Placement {
                set_id: 1,
                piece_id: "C1".to_string(),
                shape: PlacementShape::Circle {
                    center: [f64::NAN, 10.0],
                },
            }],
        };
        assert!(serde_json::to_string(&bad).is_err());
    }
    /// Integer JSON literals (e.g. `"L": 6000`) re-serialize as `6000.0`; compare numerically.
    fn numbers_as_f64(v: serde_json::Value) -> serde_json::Value {
        use serde_json::Value;
        match v {
            Value::Number(n) => n
                .as_f64()
                .and_then(serde_json::Number::from_f64)
                .map_or(Value::Null, Value::Number),
            Value::Array(items) => Value::Array(items.into_iter().map(numbers_as_f64).collect()),
            Value::Object(map) => {
                Value::Object(map.into_iter().map(|(k, v)| (k, numbers_as_f64(v))).collect())
            }
            other => other,
        }
    }

    #[test]
    fn test_input_without_optional_constraints_roundtrips_identically() {
        let text = include_str!("../tests/fixtures/sample_trouser_and_circle.json");
        let original: serde_json::Value = serde_json::from_str(text).expect("fixture json");
        let spec: InputSpec = serde_json::from_str(text).expect("fixture input spec");
        assert!(spec.forbidden_zones.is_empty());
        assert!(spec.pieces.iter().all(|p| p.allowed_angles_deg.is_none()));
        let reserialized = serde_json::to_value(&spec).expect("serialize");
        assert_eq!(numbers_as_f64(original), numbers_as_f64(reserialized));
        let text_out = serde_json::to_string(&spec).expect("serialize");
        assert!(!text_out.contains("forbidden_zones"));
        assert!(!text_out.contains("allowed_angles_deg"));
    }

    #[test]
    fn test_optional_constraints_roundtrip_and_zone_shape_exclusivity() {
        let text = r#"{
            "L": 1000, "W": 500,
            "pieces": [
                {"id": "A", "quantity": 1, "vertices": [[0,0],[10,0],[10,10]],
                 "allowed_angles_deg": [[357.0, 3.0], [90.0, 90.0]]},
                {"id": "B", "quantity": 2, "radius": 5}
            ],
            "forbidden_zones": [
                {"vertices": [[100,100],[120,100],[120,120]]},
                {"center": [300, 200], "radius": 15}
            ]
        }"#;
        let spec: InputSpec = serde_json::from_str(text).expect("parse");
        assert_eq!(spec.forbidden_zones.len(), 2);
        assert_eq!(
            spec.forbidden_zones[1],
            ObstacleZone::Circle { center: [300.0, 200.0], radius: 15.0 }
        );
        assert_eq!(
            spec.pieces[0].allowed_angles_deg,
            Some(vec![[357.0, 3.0], [90.0, 90.0]])
        );
        let value = serde_json::to_value(&spec).expect("serialize");
        let back: InputSpec = serde_json::from_value(value.clone()).expect("reparse");
        assert_eq!(serde_json::to_value(&back).expect("serialize"), value);
        assert!(value["pieces"][1].get("allowed_angles_deg").is_none());

        for bad in [
            r#"{"vertices": [[0,0],[1,0],[1,1]], "radius": 3}"#,
            r#"{"center": [0, 0]}"#,
            r#"{"radius": 3}"#,
            r#"{}"#,
        ] {
            assert!(serde_json::from_str::<ObstacleZone>(bad).is_err(), "accepted {bad}");
        }
    }

    #[test]
    fn test_bench_summary_job_id_is_optional() {
        let mut summary = BenchSummary::from_records(Vec::new(), 7, 250);
        assert_eq!(summary.job_id, None);
        let json = serde_json::to_string(&summary).expect("serialize");
        assert!(!json.contains("job_id"));
        let back: BenchSummary = serde_json::from_str(&json).expect("parse");
        assert_eq!(back.job_id, None);
        summary.job_id = Some(42);
        let json = serde_json::to_string(&summary).expect("serialize");
        let back: BenchSummary = serde_json::from_str(&json).expect("parse");
        assert_eq!(back.job_id, Some(42));
    }

    #[test]
    fn test_safe_sheet_area_guards_non_finite_and_overflow() {
        assert_eq!(safe_sheet_area(100.0, 50.0), 5000.0);
        assert_eq!(safe_sheet_area(f64::NAN, 50.0), 0.0);
        assert_eq!(safe_sheet_area(f64::INFINITY, 50.0), 0.0);
        assert_eq!(safe_sheet_area(-1.0, 50.0), 0.0);
        assert_eq!(safe_sheet_area(1e200, 1e200), 0.0);
    }
}
