mod watch;

use anyhow::Result;
use clap::{Parser, Subcommand};
use ctx_core::{git::Repo, index};
use std::path::PathBuf;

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
        /// Import an lcov report to link tests to code
        #[arg(long, value_name = "LCOV")]
        coverage: Option<PathBuf>,
        /// Test file the report belongs to, if it has no TN: records
        #[arg(long, requires = "coverage")]
        coverage_test: Option<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let repo = Repo::open(&cli.dir)?;
    match cli.cmd {
        Cmd::Index { watch, coverage, coverage_test } => {
            print_report(&index::update(&repo)?.1, cli.json)?;
            if let Some(file) = coverage {
                let n =
                    index::import_coverage(&repo, &std::fs::read_to_string(file)?, coverage_test.as_deref())?;
                eprintln!("imported {n} coverage records");
                index::update(&repo)?;
            }
            if watch {
                watch::run(&repo, |r| print_report(r, cli.json))?;
            }
        }
    }
    Ok(())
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
