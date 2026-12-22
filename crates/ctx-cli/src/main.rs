mod hook;
mod watch;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use ctx_core::alloc::BudgetTooSmall;
use ctx_core::build::NoSeeds;
use ctx_core::bundle::{Bundle, Expansion};
use ctx_core::seeds::Request;
use ctx_core::{config::Config, git::Repo, index, memory, ops, route, stats};
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

/// Exit codes are part of the interface, see docs/FORMAT.md.
mod exit {
    pub const RED: u8 = 1;
    pub const ERROR: u8 = 2;
    pub const BUDGET: u8 = 3;
    pub const NO_SEEDS: u8 = 4;
}

#[derive(Parser)]
#[command(name = "ctx", version, about = "Context compiler for coding agents")]
struct Cli {
    /// Run as if started in this directory
    #[arg(short = 'C', long, global = true, default_value = ".")]
    dir: PathBuf,
    /// Machine-readable output
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Build or update the code graph under .git/ctx
    Index {
        /// Keep running and update on file changes
        #[arg(long)]
        watch: bool,
        /// Import an lcov or Cobertura report to link tests to code
        #[arg(long, value_name = "REPORT")]
        coverage: Option<PathBuf>,
        /// Test file the report belongs to, if it has no TN: records
        #[arg(long, requires = "coverage")]
        coverage_test: Option<String>,
    },
    /// Compile the context bundle for a task and print it
    Build(BuildArgs),
    /// Print the current bundle
    Show {
        /// Print references only, without code
        #[arg(long)]
        refs: bool,
    },
    /// Add code to the current bundle; without --path and --symbol: confirm a draft
    Expand {
        /// path, path:10-20, or a file that is about to be created
        #[arg(long = "path", value_name = "PATH")]
        paths: Vec<String>,
        /// Class.method or path#symbol
        #[arg(long = "symbol", value_name = "SYMBOL")]
        symbols: Vec<String>,
        #[arg(long, default_value = "")]
        reason: String,
    },
    /// Check the work tree against the bundle and run the tests; exit code 1 means red
    Verify {
        /// Commit the bundle was built at, if the work is already committed
        #[arg(long)]
        base: Option<String>,
        /// Skip the test run; the report says so
        #[arg(long)]
        no_tests: bool,
        /// Run nothing, only say whether the current state has passed: verified, unverified or unchanged
        #[arg(long, conflicts_with_all = ["base", "no_tests"])]
        status: bool,
    },
    /// Confirm that a touched invariant still holds
    Ack {
        id: String,
        #[arg(long)]
        reason: String,
    },
    /// Blast radius of the current bundle, with a model and effort for each step
    Route,
    /// Attach a note to code; it is dropped from bundles as soon as that code changes
    Remember {
        /// path#symbol
        #[arg(long, value_name = "PLACE")]
        at: String,
        text: String,
    },
    /// List notes and whether they still match the code
    Memory {
        /// Delete the notes that do not
        #[arg(long)]
        prune: bool,
    },
    /// Summarize the local log: bundle sizes, expansions, verdicts, searches outside the bundle
    Stats,
    /// MCP server on stdin and stdout
    Mcp {
        /// The agent runs `ctx hook stop`: do not ask the model to call ctx_verify
        #[arg(long)]
        gate_hook: bool,
    },
    /// Hooks for coding agents, see adapters/
    Hook {
        #[command(subcommand)]
        event: hook::Hook,
    },
}

#[derive(Args)]
struct BuildArgs {
    /// Task description
    #[arg(long, short, default_value = "")]
    task: String,
    /// Read the task from a file, `-` for stdin
    #[arg(long, conflicts_with = "task")]
    task_file: Option<PathBuf>,
    /// File with a stack trace or test output, `-` for stdin
    #[arg(long)]
    trace: Option<PathBuf>,
    /// Failing test: path, path::name or "path > title"
    #[arg(long = "test", value_name = "TEST")]
    tests: Vec<String>,
    /// Relevant place: path, path:line or path#symbol
    #[arg(long = "path", value_name = "PATH")]
    paths: Vec<String>,
    /// Token budget; default from .ctx/config.toml, else 12000
    #[arg(long)]
    budget: Option<u32>,
    /// sharp: expand on demand. auto: one mandatory expansion step before work starts
    #[arg(long, value_enum, default_value = "sharp")]
    expand: Mode,
    /// Print references only, without code
    #[arg(long)]
    refs: bool,
    /// Negative control for the fixtures: leave out the bodies of the seeds, which must fail
    #[arg(long, hide = true)]
    no_seed_body: bool,
}

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Mode {
    Sharp,
    Auto,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("ctx: {e:#}");
            ExitCode::from(if e.is::<BudgetTooSmall>() {
                exit::BUDGET
            } else if e.is::<NoSeeds>() {
                exit::NO_SEEDS
            } else {
                exit::ERROR
            })
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    match cli.cmd {
        // Both must also work where there is no repository.
        Cmd::Mcp { gate_hook } => {
            let opts = ctx_mcp::Options { dir: &cli.dir, gate_hook };
            ctx_mcp::serve(opts, std::io::stdin().lock(), std::io::stdout().lock())?;
            return Ok(ExitCode::SUCCESS);
        }
        Cmd::Hook { event } => {
            return Ok(match hook::run(event, &read_input("-".as_ref())?) {
                Ok(answer) => {
                    if let Some(a) = answer {
                        println!("{a}");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("ctx hook: {e:#}");
                    ExitCode::from(exit::RED)
                }
            });
        }
        _ => {}
    }
    let repo = Repo::open(&cli.dir)?;
    match cli.cmd {
        Cmd::Index { watch, coverage, coverage_test } => {
            print_report(&index::update(&repo)?.1, cli.json)?;
            if let Some(file) = coverage {
                let n = index::import_coverage(&repo, &read_input(&file)?, coverage_test.as_deref())?;
                eprintln!("imported {n} coverage records");
                index::update(&repo)?;
            }
            if watch {
                watch::run(&repo, |r| print_report(r, cli.json))?;
            }
        }
        Cmd::Build(a) => {
            let req = Request {
                task: match &a.task_file {
                    Some(f) => read_input(f)?,
                    None => a.task,
                },
                trace: a.trace.as_deref().map(read_input).transpose()?.unwrap_or_default(),
                failing_tests: a.tests,
                paths: a.paths,
                no_seed_body: a.no_seed_body,
            };
            let b = ops::build(&repo, &req, a.budget, a.expand == Mode::Auto)?;
            print_bundle(&repo, &b, cli.json, a.refs)?;
        }
        Cmd::Show { refs } => print_bundle(&repo, &ops::current(&repo)?, cli.json, refs)?,
        Cmd::Expand { paths, symbols, reason } => {
            let (b, added) = ops::expand(&repo, Expansion { reason, paths, symbols })?;
            if cli.json {
                let v = serde_json::json!({"hash": b.hash, "used": b.used, "budget": b.budget,
                    "added": added.blocks, "missing": added.missing});
                println!("{v}");
            } else {
                print!("{}", ops::render_added(&repo, &added));
            }
        }
        Cmd::Verify { status: true, .. } => {
            let status = ctx_verify::status(&repo)?;
            println!("{}", serde_json::to_value(status)?.as_str().unwrap_or_default());
            if status == ctx_verify::Status::Unverified {
                return Ok(ExitCode::from(exit::RED));
            }
        }
        Cmd::Verify { base, no_tests, .. } => {
            let r = ctx_verify::verify(&repo, &ctx_verify::Options { base, skip_tests: no_tests })?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&r)?);
            } else {
                print!("{}", r.text());
            }
            if !r.green {
                return Ok(ExitCode::from(exit::RED));
            }
        }
        Cmd::Ack { id, reason } => {
            for place in ctx_verify::ack(&repo, &id, &reason)? {
                println!("acknowledged {id} at {place}");
            }
        }
        Cmd::Route => {
            let b = ops::current(&repo)?;
            let (g, _) = index::update(&repo)?;
            let r = route::route(&g, &b, &Config::load(&repo.root)?.router);
            print!("{}", if cli.json { serde_json::to_string_pretty(&r)? + "\n" } else { r.text() });
        }
        Cmd::Remember { at, text } => {
            let (g, _) = index::update(&repo)?;
            let n = memory::remember(&repo, &g, &at, &text)?;
            println!("{} at {}#{}", n.id, n.path, n.symbol);
        }
        Cmd::Memory { prune } => {
            let (g, _) = index::update(&repo)?;
            if prune {
                for n in memory::prune(&repo, &g)? {
                    println!("deleted {} at {}#{}: {}", n.id, n.path, n.symbol, n.text);
                }
                return Ok(ExitCode::SUCCESS);
            }
            let notes = memory::list(&repo, &g)?;
            if cli.json {
                let v: Vec<_> =
                    notes.iter().map(|(n, s)| serde_json::json!({"note": n, "state": s})).collect();
                println!("{}", serde_json::to_string_pretty(&v)?);
            } else {
                for (n, s) in notes {
                    let s = format!("{s:?}").to_lowercase();
                    println!("{:<5} {s:<9} {}#{}: {}", n.id, n.path, n.symbol, n.text);
                }
            }
        }
        Cmd::Stats => {
            let s = stats::of(&repo);
            print!("{}", if cli.json { format!("{s:#}\n") } else { stats::text(&s) });
        }
        Cmd::Mcp { .. } | Cmd::Hook { .. } => unreachable!("handled above"),
    }
    Ok(ExitCode::SUCCESS)
}

fn print_bundle(repo: &Repo, b: &Bundle, json: bool, refs: bool) -> Result<()> {
    match (json, refs) {
        (true, _) => println!("{}", serde_json::to_string_pretty(b)?),
        (_, true) => print!("{}", b.render(None)),
        _ => print!("{}", ops::render(repo, b)),
    }
    Ok(())
}

fn read_input(p: &std::path::Path) -> Result<String> {
    let mut bytes = Vec::new();
    if p.as_os_str() == "-" {
        std::io::stdin().read_to_end(&mut bytes)?;
    } else {
        bytes = std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn print_report(r: &index::Report, json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string(r)?);
    } else {
        println!(
            "indexed {} files, {} lines, {} nodes, {} edges ({} parsed, {} removed) in {} ms",
            r.files, r.lines, r.nodes, r.edges, r.parsed, r.removed, r.millis
        );
    }
    Ok(())
}
