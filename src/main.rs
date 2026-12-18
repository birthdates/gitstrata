//! gitstrata — Interactive Git repository archeology & risk intelligence tool.

mod analysis;
mod complexity;
mod demo;
mod git;
mod json;
mod model;
mod render;
mod server;

use crate::model::{AnalysisConfig, AnalysisReport};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct CliOptions {
    command: String,
    repo: PathBuf,
    demo: bool,
    json: bool,
    no_color: bool,
    top: usize,
    since: Option<String>,
    range: Option<String>,
    output: Option<PathBuf>,
    host: String,
    port: u16,
    fail_above: Option<f64>,
    max_changeset: usize,
    min_shared: u64,
    min_confidence: f64,
    half_life_days: f64,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            command: "analyze".to_string(),
            repo: PathBuf::from("."),
            demo: false,
            json: false,
            no_color: false,
            top: 15,
            since: None,
            range: None,
            output: None,
            host: "127.0.0.1".to_string(),
            port: 7878,
            fail_above: None,
            max_changeset: 35,
            min_shared: 2,
            min_confidence: 0.35,
            half_life_days: 90.0,
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" || args[0] == "help" {
        print_help();
        return ExitCode::SUCCESS;
    }
    if args[0] == "-V" || args[0] == "--version" {
        println!("gitstrata {VERSION}");
        return ExitCode::SUCCESS;
    }

    let opts = match parse_args(&args) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("error: {msg}\nRun `gitstrata --help` for usage.");
            return ExitCode::from(2);
        }
    };

    match run(opts) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(opts: CliOptions) -> Result<ExitCode, String> {
    let cfg = AnalysisConfig {
        max_changeset: opts.max_changeset,
        min_shared_commits: opts.min_shared,
        min_coupling_confidence: opts.min_confidence,
        half_life_days: opts.half_life_days,
        since: opts.since.clone(),
    };

    let color = !opts.no_color && env::var_os("NO_COLOR").is_none();
    let is_demo = opts.demo || opts.command == "demo";

    let report: AnalysisReport = if is_demo {
        analysis::analyze_demo(&cfg)
    } else {
        analysis::analyze_repo(&opts.repo, &cfg, true, opts.range.as_deref())?
    };

    match opts.command.as_str() {
        "analyze" | "demo" => {
            if opts.json {
                println!("{}", analysis::report_to_json(&report));
            } else {
                print!(
                    "{}",
                    render::terminal::render_summary(&report, opts.top, color)
                );
            }
        }
        "hotspots" => {
            if opts.json {
                println!("{}", analysis::report_to_json(&report));
            } else {
                print!(
                    "{}",
                    render::terminal::render_hotspots(&report, opts.top, color)
                );
            }
        }
        "coupling" => {
            if opts.json {
                println!("{}", analysis::report_to_json(&report));
            } else {
                print!(
                    "{}",
                    render::terminal::render_coupling(&report, opts.top, color)
                );
            }
        }
        "ownership" => {
            if opts.json {
                println!("{}", analysis::report_to_json(&report));
            } else {
                print!(
                    "{}",
                    render::terminal::render_ownership(&report, opts.top, color)
                );
            }
        }
        "risk" => {
            let risk = report
                .risk
                .as_ref()
                .ok_or_else(|| "Unable to compute diff risk for this repository.".to_string())?;
            if opts.json {
                println!("{}", analysis::report_to_json(&report));
            } else {
                print!("{}", render::terminal::render_risk(risk, color));
            }
            if let Some(threshold) = opts.fail_above {
                if risk.score > threshold {
                    eprintln!(
                        "gate failed: risk score {:.1} exceeds threshold {:.1}",
                        risk.score, threshold
                    );
                    return Ok(ExitCode::from(1));
                }
            }
        }
        "export" => {
            let out_path = opts
                .output
                .unwrap_or_else(|| PathBuf::from("gitstrata-report.html"));
            let content =
                if opts.json || out_path.extension().and_then(|s| s.to_str()) == Some("json") {
                    analysis::report_to_json(&report)
                } else {
                    render::report::render_html_report(&report)
                };
            fs::write(&out_path, content)
                .map_err(|e| format!("Failed to write {}: {e}", out_path.display()))?;
            println!("Wrote interactive report to {}", out_path.display());
        }
        "serve" => {
            let repo_opt = if is_demo { None } else { Some(opts.repo) };
            server::serve(repo_opt, cfg, report, &opts.host, opts.port)?;
        }
        other => {
            return Err(format!("Unknown command: '{other}'"));
        }
    }

    Ok(ExitCode::SUCCESS)
}

fn parse_args(args: &[String]) -> Result<CliOptions, String> {
    let mut opts = CliOptions::default();
    let mut i = 0;

    if !args[0].starts_with('-') {
        let cmd = args[0].as_str();
        match cmd {
            "analyze" | "demo" | "hotspots" | "coupling" | "ownership" | "risk" | "export"
            | "serve" => {
                opts.command = cmd.to_string();
                i = 1;
            }
            other => return Err(format!("Unknown command: '{other}'")),
        }
    }

    while i < args.len() {
        let flag = args[i].as_str();
        let next = |idx: &mut usize| -> Result<String, String> {
            *idx += 1;
            args.get(*idx)
                .cloned()
                .ok_or_else(|| format!("Missing value for {flag}"))
        };

        match flag {
            "--repo" | "-C" => opts.repo = PathBuf::from(next(&mut i)?),
            "--demo" => opts.demo = true,
            "--json" => opts.json = true,
            "--no-color" => opts.no_color = true,
            "--top" | "-n" => {
                opts.top = next(&mut i)?
                    .parse::<usize>()
                    .map_err(|_| "Invalid integer for --top".to_string())?;
            }
            "--since" => opts.since = Some(next(&mut i)?),
            "--range" => opts.range = Some(next(&mut i)?),
            "--output" | "-o" => opts.output = Some(PathBuf::from(next(&mut i)?)),
            "--host" => opts.host = next(&mut i)?,
            "--port" | "-p" => {
                opts.port = next(&mut i)?
                    .parse::<u16>()
                    .map_err(|_| "Invalid port number for --port".to_string())?;
            }
            "--fail-above" => {
                opts.fail_above = Some(
                    next(&mut i)?
                        .parse::<f64>()
                        .map_err(|_| "Invalid number for --fail-above".to_string())?,
                );
            }
            "--max-changeset" => {
                opts.max_changeset = next(&mut i)?
                    .parse::<usize>()
                    .map_err(|_| "Invalid integer for --max-changeset".to_string())?;
            }
            "--min-shared" => {
                opts.min_shared = next(&mut i)?
                    .parse::<u64>()
                    .map_err(|_| "Invalid integer for --min-shared".to_string())?;
            }
            "--min-confidence" => {
                opts.min_confidence = next(&mut i)?
                    .parse::<f64>()
                    .map_err(|_| "Invalid float for --min-confidence".to_string())?;
            }
            "--half-life" => {
                opts.half_life_days = next(&mut i)?
                    .parse::<f64>()
                    .map_err(|_| "Invalid float for --half-life".to_string())?;
            }
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            other => return Err(format!("Unknown argument: {other}")),
        }
        i += 1;
    }

    Ok(opts)
}

fn print_help() {
    println!(
        "\
gitstrata {VERSION}
Interactive Git repository archeology, hotspots, temporal coupling & diff-risk analyzer.

USAGE:
    gitstrata <COMMAND> [OPTIONS]

COMMANDS:
    analyze      Full summary report (health score, hotspots, coupling, ownership, risk)
    hotspots     Rank files by churn × structural complexity
    coupling     Detect hidden temporal co-change pairs across commit history
    ownership    Show knowledge silos, directory ownership, and bus-factor alerts
    risk         Score working tree or commit-range diff for CI gating
    export       Write a self-contained interactive HTML (or JSON) report
    serve        Launch the built-in interactive web studio
    demo         Run full analysis on a built-in realistic synthetic repository

OPTIONS:
    --repo, -C <PATH>          Path to target Git repository (default: .)
    --demo                     Use built-in deterministic demo dataset
    --json                     Output RFC 8259 JSON instead of terminal tables
    --no-color                 Disable ANSI terminal colors
    --top, -n <N>              Limit rows in terminal tables (default: 15)
    --since <EXPR>             Pass --since=<EXPR> to git log (e.g. \"6 months ago\")
    --range <REV_RANGE>        Diff range for risk scoring (e.g. origin/main..HEAD)
    --output, -o <FILE>        Output path for `export` (default: gitstrata-report.html)
    --host <ADDR>              Bind address for `serve` (default: 127.0.0.1)
    --port, -p <PORT>          Port for `serve` (default: 7878)
    --fail-above <SCORE>       Exit with code 1 when `risk` score exceeds SCORE
    --max-changeset <N>        Ignore commits touching > N files in coupling (default: 35)
    --min-shared <N>           Minimum shared commits for coupling edge (default: 2)
    --min-confidence <FLOAT>   Minimum co-change confidence 0..1 (default: 0.35)
    --half-life <DAYS>         Ownership exponential decay half-life (default: 90)
    -h, --help                 Show this help message
    -V, --version              Show version information"
    );
}
