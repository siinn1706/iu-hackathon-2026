use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use nesting_core::checker::{validate_exact, validate_input_spec};
use nesting_core::model::{
    BenchFileRecord, BenchSummary, BudgetPreset, InputSpec, OutputSpec, PieceShape, SolverConfig,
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

fn read_input(path: &PathBuf) -> Result<InputSpec, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("failed to parse input JSON '{}': {e}", path.display()))
}

fn ensure_parent_dir(path: &PathBuf) -> Result<(), String> {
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
            let spec = match read_input(&input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    return ExitCode::from(1);
                }
            };
            let cfg = SolverConfig {
                preset: if timeout_ms.is_some() {
                    BudgetPreset::Custom
                } else {
                    preset.into()
                },
                timeout_ms,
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
            let json = match serde_json::to_string_pretty(&outcome.output) {
                Ok(j) => j,
                Err(e) => {
                    eprintln!("ERROR: failed to serialize output: {e}");
                    return ExitCode::from(1);
                }
            };
            if let Err(e) = fs::write(&output, json) {
                eprintln!("ERROR: failed to write '{}': {e}", output.display());
                return ExitCode::from(1);
            }
            println!(
                "VALID: {} | complete_sets: {} | n_max: {} | wasted_area_mm2: {:.2} | utilization_pct: {:.2}% | elapsed_ms: {}",
                outcome.report.valid,
                outcome.report.complete_sets,
                outcome.report.n_max,
                outcome.report.wasted_area_mm2,
                outcome.report.utilization_pct,
                outcome.elapsed_ms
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
            let entries = match fs::read_dir(&dir) {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("ERROR: failed to read directory '{}': {e}", dir.display());
                    return ExitCode::from(1);
                }
            };
            let mut files: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|de| de.path()))
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map_or(false, |s| s.starts_with("set_") && s.ends_with(".json"))
                })
                .collect();
            files.sort();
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

            let entries = match fs::read_dir(&dir) {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("ERROR: failed to read directory '{}': {e}", dir.display());
                    return ExitCode::from(1);
                }
            };
            let mut files: Vec<PathBuf> = entries
                .filter_map(|e| e.ok().map(|de| de.path()))
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map_or(false, |s| s.starts_with("set_") && s.ends_with(".json"))
                })
                .collect();
            files.sort();

            let mut selected: Vec<PathBuf> = files.into_iter().step_by(stride).collect();
            if let Some(lim) = limit {
                selected.truncate(lim);
            }
            if selected.is_empty() {
                eprintln!("ERROR: no matching set_*.json files found in '{}'", dir.display());
                return ExitCode::from(1);
            }

            let cfg = SolverConfig {
                preset: effective_preset,
                timeout_ms: Some(effective_timeout_ms),
                seed,
                early_stop: true,
                locked_placements: Vec::new(),
            };

            let total_files = selected.len();
            let mut records = Vec::with_capacity(total_files);

            for (idx, path) in selected.iter().enumerate() {
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("unknown.json")
                    .to_string();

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
                            elapsed_ms: 0,
                            valid: false,
                        });
                        continue;
                    }
                };

                let piece_types = spec.pieces.len();
                let pieces_per_set: u32 = spec.pieces.iter().map(|p| p.quantity).sum();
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
                            wasted_area_mm2: spec.l * spec.w,
                            utilization_pct: 0.0,
                            elapsed_ms: 0,
                            valid: false,
                        });
                        continue;
                    }
                };

                // Mandatory post-12-decimal JSON serialization round-trip exact validation gate
                let rt_report = serde_json::to_string(&outcome.output)
                    .ok()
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
                        None => (false, 0, 0, 0.0, spec.l * spec.w, 0.0),
                    };

                if !valid || outcome.elapsed_ms > 120_000 {
                    eprintln!(
                        "FAIL {file_name}: valid={valid}, elapsed_ms={}",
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
                    elapsed_ms: outcome.elapsed_ms,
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
                match fs::File::create(csv_path) {
                    Ok(mut f) => {
                        let _ = writeln!(
                            f,
                            "file_name,piece_types,pieces_per_set,max_vertices,set_area_mm2,n_max,complete_sets,wasted_area_mm2,utilization_pct,elapsed_ms,valid"
                        );
                        for r in &summary.records {
                            let _ = writeln!(
                                f,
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
                            );
                        }
                    }
                    Err(e) => {
                        eprintln!("ERROR writing CSV '{}': {e}", csv_path.display());
                        return ExitCode::from(1);
                    }
                }
            }

            if let Some(json_path) = &json_out {
                if let Err(e) = ensure_parent_dir(json_path) {
                    eprintln!("ERROR: {e}");
                    return ExitCode::from(1);
                }
                match serde_json::to_string(&summary) {
                    Ok(json) => {
                        if let Err(e) = fs::write(json_path, json) {
                            eprintln!("ERROR writing JSON '{}': {e}", json_path.display());
                            return ExitCode::from(1);
                        }
                    }
                    Err(e) => {
                        eprintln!("ERROR serializing summary: {e}");
                        return ExitCode::from(1);
                    }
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
