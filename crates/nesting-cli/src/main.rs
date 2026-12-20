use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand, ValueEnum};
use nesting_core::checker::{validate_exact, validate_input_spec};
use nesting_core::model::{
    safe_sheet_area, BenchFileRecord, BenchSummary, BudgetPreset, InputSpec, OutputSpec,
    PieceShape, SolverConfig,
};
use nesting_core::solver::solve_with_callback;

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliPreset {
    Fast,
    Balanced,
    Max,
}

impl From<CliPreset> for BudgetPreset {
    fn from(value: CliPreset) -> Self {
        match value {
            CliPreset::Fast => BudgetPreset::Fast5s,
            CliPreset::Balanced => BudgetPreset::Balanced30s,
            CliPreset::Max => BudgetPreset::Max115s,
        }
    }
}

#[derive(Parser)]
#[command(
    name = "nesting-cli",
    version,
    about = "Zero-network offline 2D garment nesting solver and exact IEEE-754 checker"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Solve a single nesting input JSON and write 12-decimal placements JSON
    Solve {
        /// Path to input JSON file
        input: PathBuf,
        /// Path to output placements JSON file
        #[arg(short, long)]
        output: PathBuf,
        /// Runtime budget preset (fast=5s, balanced=30s, max=115s)
        #[arg(long, value_enum, default_value_t = CliPreset::Fast)]
        preset: CliPreset,
        /// Explicit timeout in milliseconds (strictly overrides --preset; capped at 115000)
        #[arg(long)]
        timeout_ms: Option<u64>,
        /// Deterministic random seed
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Disable plateau early exit (run full budget unless n_max reached)
        #[arg(long)]
        no_early_stop: bool,
    },
    /// Validate a placements JSON against an input JSON using exact IEEE-754 geometry
    Check {
        /// Path to input JSON file
        input: PathBuf,
        /// Path to placements JSON file
        placements: PathBuf,
    },
    /// Validate every set_*.json input file in a dataset directory
    ValidateDataset {
        /// Directory containing set_000000.json..set_000999.json
        #[arg(long)]
        dir: PathBuf,
    },
    /// Run deterministic offline batch benchmark with mandatory post-serialization exact checking
    Bench {
        /// Directory containing set_000000.json..set_000999.json
        #[arg(long)]
        dir: PathBuf,
        /// Optional maximum number of files to evaluate
        #[arg(long)]
        limit: Option<usize>,
        /// Stride step across sorted dataset files (must be >= 1)
        #[arg(long, default_value_t = 1)]
        stride: usize,
        /// Explicit per-file timeout in milliseconds (strictly overrides --preset)
        #[arg(long)]
        timeout_ms: Option<u64>,
        /// Runtime budget preset when --timeout-ms is omitted
        #[arg(long, value_enum)]
        preset: Option<CliPreset>,
        /// Deterministic random seed
        #[arg(long, default_value_t = 42)]
        seed: u64,
        /// Optional path to write per-file CSV metrics
        #[arg(long)]
        csv_out: Option<PathBuf>,
        /// Optional path to write compact scalar JSON BenchSummary
        #[arg(long)]
        json_out: Option<PathBuf>,
    },
}

fn read_input(path: &Path) -> Result<InputSpec, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("failed to parse input JSON '{}': {e}", path.display()))
}

/// Wall-clock slack reserved for output serialization and process teardown.
fn io_slack_ms(budget_ms: u64) -> u64 {
    if budget_ms >= 1_000 {
        150
    } else {
        15
    }
}

/// Solver budget left after the time already spent on input I/O and the reserved
/// output slack, so the whole process stays inside the requested wall-clock budget.
fn solver_budget_ms(budget_ms: u64, spent_ms: u64) -> u64 {
    budget_ms
        .saturating_sub(spent_ms.saturating_add(io_slack_ms(budget_ms)))
        .max(10)
}

fn elapsed_ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Sorted regular files named `set_*.json` in `dir` (directories and other
/// non-file entries are skipped even when their names match).
fn list_set_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|de| de.file_type().is_ok_and(|ft| ft.is_file()))
        .map(|de| de.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|s| s.starts_with("set_") && s.ends_with(".json"))
        })
        .collect();
    files.sort();
    Ok(files)
}

/// Create `path` and stream content into it through a `BufWriter`, surfacing
/// every write and the final flush error.
fn write_buffered<F>(path: &Path, write: F) -> io::Result<()>
where
    F: FnOnce(&mut BufWriter<File>) -> io::Result<()>,
{
    let mut w = BufWriter::new(File::create(path)?);
    write(&mut w)?;
    w.flush()
}

fn write_bench_csv(path: &Path, records: &[BenchFileRecord]) -> io::Result<()> {
    write_buffered(path, |w| {
        writeln!(
            w,
            "file_name,piece_types,pieces_per_set,max_vertices,set_area_mm2,n_max,complete_sets,wasted_area_mm2,utilization_pct,elapsed_ms,valid"
        )?;
        for r in records {
            writeln!(
                w,
                "{},{},{},{},{:.2},{},{},{:.2},{:.4},{},{}",
                r.file_name,
                r.piece_types,
                r.pieces_per_set,
                r.max_vertices,
                r.set_area_mm2,
                r.n_max,
                r.complete_sets,
                r.wasted_area_mm2,
                r.utilization_pct,
                r.elapsed_ms,
                r.valid
            )?;
        }
        Ok(())
    })
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create dir '{}': {e}", parent.display()))?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Solve {
            input,
            output,
            preset,
            timeout_ms,
            seed,
            no_early_stop,
        } => {
            let wall_start = Instant::now();
            let spec = match read_input(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    return ExitCode::from(1);
                }
            };
            let budget_preset: BudgetPreset = if timeout_ms.is_some() {
                BudgetPreset::Custom
            } else {
                preset.into()
            };
            let budget_ms = timeout_ms
                .unwrap_or_else(|| budget_preset.default_timeout_ms())
                .clamp(10, 115_000);
            let cfg = SolverConfig {
                preset: budget_preset,
                timeout_ms: Some(solver_budget_ms(budget_ms, elapsed_ms(wall_start))),
                seed,
                early_stop: !no_early_stop,
                locked_placements: Vec::new(),
            };
            let outcome = match solve_with_callback(&spec, &cfg, None, |p| {
                eprintln!(
                    "[progress] sets={}/{} | util={:.2}% | WA={:.2} mm2 | L_used={:.1} mm | t={} ms",
                    p.complete_sets,
                    p.n_max,
                    p.utilization_pct,
                    p.wasted_area_mm2,
                    p.strip_length_mm,
                    p.elapsed_ms
                );
            }) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    return ExitCode::from(1);
                }
            };
            if let Err(e) = ensure_parent_dir(&output) {
                eprintln!("ERROR: {e}");
                return ExitCode::from(1);
            }
            // Compact streaming write: pretty-printing dense layouts costs seconds and
            // hundreds of MB, which would breach the wall-clock budget.
            if let Err(e) = write_buffered(&output, |w| {
                serde_json::to_writer(&mut *w, &outcome.output).map_err(io::Error::from)
            }) {
                eprintln!("ERROR: failed to write '{}': {e}", output.display());
                return ExitCode::from(1);
            }
            println!(
                "VALID: {} | complete_sets: {} | n_max: {} | wasted_area_mm2: {:.2} | utilization_pct: {:.2}% | elapsed_ms: {} | wall_ms: {}",
                outcome.report.valid,
                outcome.report.complete_sets,
                outcome.report.n_max,
                outcome.report.wasted_area_mm2,
                outcome.report.utilization_pct,
                outcome.elapsed_ms,
                elapsed_ms(wall_start)
            );
            if outcome.report.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Commands::Check { input, placements } => {
            let spec = match read_input(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    return ExitCode::from(1);
                }
            };
            let out_text = match fs::read_to_string(&placements) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("ERROR: failed to read '{}': {e}", placements.display());
                    return ExitCode::from(1);
                }
            };
            let out_spec: OutputSpec = match serde_json::from_str(&out_text) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("ERROR: failed to parse placements JSON: {e}");
                    return ExitCode::from(1);
                }
            };
            let report = validate_exact(&spec, &out_spec);
            println!(
                "VALID: {} | complete_sets: {} | n_max: {} | wasted_area_mm2: {:.2} | utilization_pct: {:.2}% | violations: {}",
                report.valid,
                report.complete_sets,
                report.n_max,
                report.wasted_area_mm2,
                report.utilization_pct,
                report.violations.len()
            );
            for v in &report.violations {
                eprintln!("  [{:?}] {}", v.kind, v.message);
            }
            if report.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Commands::ValidateDataset { dir } => {
            let files = match list_set_files(&dir) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("ERROR: failed to read directory '{}': {e}", dir.display());
                    return ExitCode::from(1);
                }
            };
            let total = files.len();
            let mut valid_count = 0usize;
            let mut errors = 0usize;
            for path in &files {
                match read_input(path).and_then(|spec| validate_input_spec(&spec)) {
                    Ok(_) => valid_count += 1,
                    Err(e) => {
                        errors += 1;
                        if errors <= 20 {
                            eprintln!("INVALID {}: {e}", path.display());
                        }
                    }
                }
            }
            println!("{valid_count}/{total} valid, {errors} errors");
            if errors == 0 && total > 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Commands::Bench {
            dir,
            limit,
            stride,
            timeout_ms,
            preset,
            seed,
            csv_out,
            json_out,
        } => {
            if stride == 0 {
                eprintln!("ERROR: --stride must be >= 1");
                return ExitCode::from(1);
            }
            let effective_preset: BudgetPreset = match (timeout_ms, preset) {
                (Some(_), _) => BudgetPreset::Custom,
                (None, Some(p)) => p.into(),
                (None, None) => BudgetPreset::Custom,
            };
            let effective_timeout_ms = timeout_ms
                .unwrap_or_else(|| match preset {
                    Some(p) => BudgetPreset::from(p).default_timeout_ms(),
                    None => 1_000,
                })
                .clamp(10, 115_000);

            let files = match list_set_files(&dir) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("ERROR: failed to read directory '{}': {e}", dir.display());
                    return ExitCode::from(1);
                }
            };

            let mut selected: Vec<PathBuf> = files.into_iter().step_by(stride).collect();
            if let Some(lim) = limit {
                selected.truncate(lim);
            }
            if selected.is_empty() {
                eprintln!("ERROR: no matching set_*.json files found in '{}'", dir.display());
                return ExitCode::from(1);
            }

            let total_files = selected.len();
            let mut records = Vec::with_capacity(total_files);

            for (idx, path) in selected.iter().enumerate() {
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("unknown.json")
                    .to_string();

                let wall_start = Instant::now();
                let spec = match read_input(path) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("ERROR parsing {file_name}: {e}");
                        records.push(BenchFileRecord {
                            file_name,
                            piece_types: 0,
                            pieces_per_set: 0,
                            max_vertices: 0,
                            set_area_mm2: 0.0,
                            n_max: 0,
                            complete_sets: 0,
                            wasted_area_mm2: 0.0,
                            utilization_pct: 0.0,
                            elapsed_ms: elapsed_ms(wall_start),
                            valid: false,
                        });
                        continue;
                    }
                };
                let cfg = SolverConfig {
                    preset: effective_preset,
                    timeout_ms: Some(solver_budget_ms(
                        effective_timeout_ms,
                        elapsed_ms(wall_start),
                    )),
                    seed,
                    early_stop: true,
                    locked_placements: Vec::new(),
                };

                let piece_types = spec.pieces.len();
                let pieces_per_set: u32 = spec
                    .pieces
                    .iter()
                    .fold(0u32, |acc, p| acc.saturating_add(p.quantity));
                let max_vertices = spec
                    .pieces
                    .iter()
                    .map(|p| match &p.shape {
                        PieceShape::Polygon { vertices } => vertices.len(),
                        PieceShape::Circle { .. } => 0,
                    })
                    .max()
                    .unwrap_or(0);

                // Anti-fingerprinting by construction: solver receives &InputSpec value only
                let outcome = match solve_with_callback(&spec, &cfg, None, |_| {}) {
                    Ok(o) => o,
                    Err(e) => {
                        eprintln!("ERROR solving {file_name}: {e}");
                        records.push(BenchFileRecord {
                            file_name,
                            piece_types,
                            pieces_per_set,
                            max_vertices,
                            set_area_mm2: 0.0,
                            n_max: 0,
                            complete_sets: 0,
                            wasted_area_mm2: safe_sheet_area(spec.l, spec.w),
                            utilization_pct: 0.0,
                            elapsed_ms: elapsed_ms(wall_start),
                            valid: false,
                        });
                        continue;
                    }
                };

                // Mandatory post-12-decimal JSON serialization round-trip exact validation gate.
                // Wall time covers read, solve and output serialization (not the bench-only check).
                let serialized = serde_json::to_string(&outcome.output).ok();
                let wall_ms = elapsed_ms(wall_start);
                let rt_report = serialized
                    .and_then(|s| serde_json::from_str::<OutputSpec>(&s).ok())
                    .map(|parsed| validate_exact(&spec, &parsed));

                let (valid, complete_sets, n_max, set_area_mm2, wasted_area_mm2, utilization_pct) =
                    match rt_report {
                        Some(rep) => (
                            rep.valid,
                            rep.complete_sets,
                            rep.n_max,
                            rep.set_area_mm2,
                            rep.wasted_area_mm2,
                            rep.utilization_pct,
                        ),
                        None => (false, 0, 0, 0.0, safe_sheet_area(spec.l, spec.w), 0.0),
                    };

                if !valid || wall_ms > 120_000 {
                    eprintln!(
                        "FAIL {file_name}: valid={valid}, elapsed_ms={wall_ms} (solver {} ms)",
                        outcome.elapsed_ms
                    );
                }

                records.push(BenchFileRecord {
                    file_name,
                    piece_types,
                    pieces_per_set,
                    max_vertices,
                    set_area_mm2,
                    n_max,
                    complete_sets,
                    wasted_area_mm2,
                    utilization_pct,
                    elapsed_ms: wall_ms,
                    valid,
                });

                if (idx + 1) % 50 == 0 || idx + 1 == total_files {
                    eprintln!(
                        "[bench] {}/{} evaluated (valid so far: {})",
                        idx + 1,
                        total_files,
                        records.iter().filter(|r| r.valid).count()
                    );
                }
            }

            let summary = BenchSummary::from_records(records, seed, effective_timeout_ms);

            if let Some(csv_path) = &csv_out {
                if let Err(e) = ensure_parent_dir(csv_path) {
                    eprintln!("ERROR: {e}");
                    return ExitCode::from(1);
                }
                if let Err(e) = write_bench_csv(csv_path, &summary.records) {
                    eprintln!("ERROR writing CSV '{}': {e}", csv_path.display());
                    return ExitCode::from(1);
                }
            }

            if let Some(json_path) = &json_out {
                if let Err(e) = ensure_parent_dir(json_path) {
                    eprintln!("ERROR: {e}");
                    return ExitCode::from(1);
                }
                if let Err(e) = write_buffered(json_path, |w| {
                    serde_json::to_writer(&mut *w, &summary).map_err(io::Error::from)
                }) {
                    eprintln!("ERROR writing JSON '{}': {e}", json_path.display());
                    return ExitCode::from(1);
                }
            }

            println!(
                "BENCH SUMMARY | files: {} | valid: {} | invalid_count: {} | mean_sets: {:.2} | mean_util: {:.2}% | median_util: {:.2}% | mean_WA: {:.1} mm2 | p50_ms: {} | p95_ms: {} | max_ms: {}",
                summary.files_evaluated,
                summary.valid_count,
                summary.invalid_count,
                summary.mean_sets,
                summary.mean_utilization_pct,
                summary.median_utilization_pct,
                summary.mean_wasted_area_mm2,
                summary.p50_ms,
                summary.p95_ms,
                summary.max_ms
            );

            // Exit code 2 strictly on geometric invalidity or hard 120s competition timeout breach
            if summary.invalid_count > 0 || summary.max_ms > 120_000 {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nesting_cli_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn solver_budget_reserves_io_slack_and_spent_time() {
        assert_eq!(solver_budget_ms(5_000, 40), 5_000 - 40 - 150);
        assert_eq!(solver_budget_ms(1_000, 0), 850);
        assert_eq!(solver_budget_ms(250, 5), 230);
        assert_eq!(solver_budget_ms(115_000, 0), 114_850);
        // Never starves the solver below its 10 ms floor
        assert_eq!(solver_budget_ms(20, 50), 10);
        assert_eq!(solver_budget_ms(10, u64::MAX), 10);
    }

    #[test]
    fn list_set_files_skips_directories_and_foreign_names() {
        let dir = scratch_dir("list");
        fs::write(dir.join("set_000002.json"), "{}").unwrap();
        fs::write(dir.join("set_000001.json"), "{}").unwrap();
        fs::write(dir.join("notes.json"), "{}").unwrap();
        fs::create_dir_all(dir.join("set_000000.json")).unwrap();

        let names: Vec<String> = list_set_files(&dir)
            .unwrap()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["set_000001.json", "set_000002.json"]);
        assert!(list_set_files(&dir.join("missing")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bench_csv_is_written_completely_and_errors_surface() {
        let dir = scratch_dir("csv");
        let record = BenchFileRecord {
            file_name: "set_000000.json".into(),
            piece_types: 2,
            pieces_per_set: 3,
            max_vertices: 8,
            set_area_mm2: 1234.5,
            n_max: 10,
            complete_sets: 7,
            wasted_area_mm2: safe_sheet_area(f64::MAX, f64::MAX),
            utilization_pct: 61.25,
            elapsed_ms: 251,
            valid: false,
        };
        let csv_path = dir.join("bench.csv");
        write_bench_csv(&csv_path, &[record]).unwrap();
        let text = fs::read_to_string(&csv_path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("file_name,"));
        assert_eq!(lines[1], "set_000000.json,2,3,8,1234.50,10,7,0.00,61.2500,251,false");

        // Writing into a directory path must fail instead of being silently ignored
        assert!(write_bench_csv(&dir, &[]).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compact_output_round_trips_through_buffered_writer() {
        let dir = scratch_dir("json");
        let out_path = dir.join("out.json");
        let output: OutputSpec = serde_json::from_str(
            r#"{"placements":[{"set_id":1,"piece_id":"A","center":[10.5,20.25]}]}"#,
        )
        .unwrap();
        write_buffered(&out_path, |w| {
            serde_json::to_writer(&mut *w, &output).map_err(io::Error::from)
        })
        .unwrap();
        let text = fs::read_to_string(&out_path).unwrap();
        assert!(!text.contains('\n'), "output must be compact: {text}");
        let parsed: OutputSpec = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.placements.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
