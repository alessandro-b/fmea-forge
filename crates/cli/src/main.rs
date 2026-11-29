//! fmea-forge — FIDES 2009 failure-rate prediction CLI (Phase 1).
//!
//! `fmea-forge predict --bom bom.csv --profile profile.yaml [--out report.json]`
//! The output format follows the `--out` extension (.json / .csv); without
//! `--out` a human-readable table goes to stdout (brief §5 DoD).

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "fmea-forge",
    version = concat!(env!("CARGO_PKG_VERSION"), "+", env!("FMEA_FORGE_GIT")),
    about = "FIDES 2009 reliability prediction"
)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compute per-component and system failure rates for a BOM.
    Predict {
        /// BOM CSV (see README for the column reference).
        #[arg(long)]
        bom: PathBuf,
        /// Mission profile YAML (schema mission-profile/v1).
        #[arg(long)]
        profile: PathBuf,
        /// Output file; format from extension (.json, .csv). Omit for a
        /// table on stdout.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Project database operations (Phase 2).
    #[command(subcommand)]
    Project(ProjectCommand),
    /// FMEA operations on a project database (Phase 2).
    #[command(subcommand)]
    Fmea(FmeaCommand),
    /// AI advisory commands (Phase 3) — suggestions only, never in the
    /// calculation path; requires ANTHROPIC_API_KEY.
    #[command(subcommand)]
    Ai(AiCommand),
    /// Serve the local web dashboard for a project (127.0.0.1 only).
    Ui {
        #[arg(long)]
        db: PathBuf,
        /// Port (0 = pick a free one).
        #[arg(long, default_value_t = 8735)]
        port: u16,
        /// Do not open the browser automatically.
        #[arg(long)]
        no_open: bool,
    },
    /// Dry-run diagnostics: collect EVERY problem in the inputs (profile
    /// domains, per-row BOM errors, per-component engine errors, FMEA
    /// structure) without computing or persisting anything.
    Validate {
        #[arg(long)]
        bom: PathBuf,
        #[arg(long)]
        profile: PathBuf,
        #[arg(long)]
        fmea: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum AiCommand {
    /// Suggest FIDES catalogue codes for a raw BOM (`reference,description`).
    Classify {
        /// Raw BOM CSV with `reference` and `description` columns.
        #[arg(long)]
        raw_bom: PathBuf,
        /// open | restricted | sealed (restricted refuses: descriptions
        /// cannot leave the machine).
        #[arg(long, default_value = "open")]
        confidentiality: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Suggest missing failure modes/causes for the project FMEA.
    SuggestModes {
        #[arg(long)]
        db: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Critique the FMEA's coverage (findings printed, nothing persisted).
    Critique {
        #[arg(long)]
        db: PathBuf,
    },
    /// Explicitly accept suggestions by id — the human-approval step that
    /// merges them into the FMEA with provenance "AI suggested, accepted".
    Accept {
        #[arg(long)]
        db: PathBuf,
        #[arg(long)]
        suggestions: PathBuf,
        /// Comma-separated suggestion ids (e.g. S1,S3).
        #[arg(long, value_delimiter = ',')]
        ids: Vec<String>,
    },
}

#[derive(Subcommand)]
enum ProjectCommand {
    /// Create (or update) a project database.
    Init {
        #[arg(long)]
        db: PathBuf,
        #[arg(long)]
        name: String,
        /// open | restricted | sealed (brief section 2.5).
        #[arg(long, default_value = "open")]
        confidentiality: String,
    },
    /// Import input documents (any subset); each is validated, then stored
    /// verbatim in the database for traceability.
    Import {
        #[arg(long)]
        db: PathBuf,
        #[arg(long)]
        bom: Option<PathBuf>,
        #[arg(long)]
        profile: Option<PathBuf>,
        /// FMEA definition YAML (schema fmea/v1).
        #[arg(long)]
        fmea: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum FmeaCommand {
    /// Compute lambdas for the stored BOM, derive Occurrence and RPN for the
    /// stored FMEA tree, and persist all results.
    Compute {
        #[arg(long)]
        db: PathBuf,
    },
    /// Export the computed FMEA + lambda report to an .xlsx workbook.
    Export {
        #[arg(long)]
        db: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Print the failure-mode distribution reference catalogue.
    Modes {
        /// Optional filter, e.g. "capacitor".
        #[arg(long, default_value = "")]
        family: String,
    },
}

fn fail(e: String) -> ! {
    eprintln!("error: {e}");
    std::process::exit(1);
}

fn main() {
    let args = Args::parse();
    match args.command {
        Command::Project(cmd) => match cmd {
            ProjectCommand::Init {
                db,
                name,
                confidentiality,
            } => {
                cli::fmea_cmd::project_init(&db, &name, &confidentiality)
                    .unwrap_or_else(|e| fail(e));
                eprintln!("project '{name}' initialised in {}", db.display());
            }
            ProjectCommand::Import {
                db,
                bom,
                profile,
                fmea,
            } => {
                cli::fmea_cmd::project_import(
                    &db,
                    bom.as_deref(),
                    profile.as_deref(),
                    fmea.as_deref(),
                )
                .unwrap_or_else(|e| fail(e));
                eprintln!("import complete into {}", db.display());
            }
        },
        Command::Fmea(cmd) => match cmd {
            FmeaCommand::Compute { db } => {
                let summary = cli::fmea_cmd::fmea_compute(&db).unwrap_or_else(|e| fail(e));
                print!("{summary}");
            }
            FmeaCommand::Export { db, out } => {
                cli::xlsx::export_xlsx(&db, &out).unwrap_or_else(|e| fail(e));
                eprintln!("workbook written to {}", out.display());
            }
            FmeaCommand::Modes { family } => {
                print!("{}", cli::fmea_cmd::catalogue_listing(&family));
            }
        },
        Command::Ai(cmd) => {
            let result = match cmd {
                AiCommand::Accept {
                    db,
                    suggestions,
                    ids,
                } => {
                    // Accept is local-only: no provider, no network.
                    cli::ai_cmd::accept(&db, &suggestions, &ids)
                }
                other => {
                    let provider = harness::AnthropicProvider::from_env()
                        .unwrap_or_else(|e| fail(e.to_string()));
                    match other {
                        AiCommand::Classify {
                            raw_bom,
                            confidentiality,
                            out,
                        } => cli::ai_cmd::classify(&provider, &raw_bom, &confidentiality, &out),
                        AiCommand::SuggestModes { db, out } => {
                            cli::ai_cmd::suggest_modes(&provider, &db, &out)
                        }
                        AiCommand::Critique { db } => cli::ai_cmd::critique(&provider, &db),
                        AiCommand::Accept { .. } => unreachable!("handled above"),
                    }
                }
            };
            print!("{}", result.unwrap_or_else(|e| fail(e)));
        }
        Command::Ui { db, port, no_open } => {
            cli::ui::serve(&db, port, !no_open).unwrap_or_else(|e| fail(e));
        }
        Command::Validate { bom, profile, fmea } => {
            let report = cli::validate_cmd::validate(&bom, &profile, fmea.as_deref())
                .unwrap_or_else(|e| fail(e));
            print!("{}", report.summary);
            if !report.errors.is_empty() {
                std::process::exit(1);
            }
        }
        Command::Predict { bom, profile, out } => {
            let report = match cli::predict(&bom, &profile) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            };
            match out {
                None => print!("{}", report.to_table()),
                Some(path) => {
                    let text = match path.extension().and_then(|e| e.to_str()) {
                        Some("json") => report.to_json(),
                        Some("csv") => report.to_csv(),
                        _ => {
                            eprintln!("error: --out must end in .json or .csv (or be omitted for a table)");
                            std::process::exit(1);
                        }
                    };
                    if let Err(e) = std::fs::write(&path, text) {
                        eprintln!("error: cannot write '{}': {e}", path.display());
                        std::process::exit(1);
                    }
                    eprintln!("report written to {}", path.display());
                }
            }
        }
    }
}
