use clap::{Parser, Subcommand};
use std::process;

mod commands;
mod core;
mod index;

use commands::{blame, diff, impact, init, scan, status, test_impact};

#[derive(Parser, Debug)]
#[command(
    name = "semver-agent",
    about = "Entity-level version control: track functions, not lines",
    version = "0.1.0"
)]
struct Cli {
    #[arg(short, long, help = "Verbose output")]
    verbose: bool,

    #[arg(short, long, help = "Output format [json|yaml|text]")]
    output: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    #[command(about = "Initialize semver-agent database in current repo")]
    Init {
        #[arg(long, help = "Force reinitialize")]
        force: bool,
    },
    #[command(about = "Scan and index current HEAD")]
    Scan {
        #[arg(short, help = "Parallel workers")]
        workers: Option<usize>,
    },
    #[command(about = "Entity-level diff between two commits")]
    Diff {
        #[arg(long, help = "Base commit")]
        from: String,
        #[arg(long, help = "Target commit")]
        to: String,
    },
    #[command(about = "Blame an entity (function/struct)")]
    Blame {
        #[arg(long, help = "File path")]
        file: String,
        #[arg(long, help = "Entity name")]
        name: String,
        #[arg(long, help = "Commit to start from")]
        commit: Option<String>,
    },
    #[command(about = "Impact analysis for an entity")]
    Impact {
        #[arg(long, help = "File path")]
        file: String,
        #[arg(long, help = "Entity name")]
        name: String,
    },
    #[command(about = "Show test impact for a commit")]
    TestImpact {
        #[arg(long, help = "Commit hash")]
        commit: String,
    },
    #[command(about = "Show current index status")]
    Status,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    let output_format = cli.output.unwrap_or_else(|| {
        if cli.verbose { "text".to_string() } else { "json".to_string() }
    });

    let result: Result<String, Box<dyn std::error::Error>> = match cli.command {
        Command::Init { force } => Ok(init::run(force)?),
        Command::Scan { workers } => Ok(scan::run(workers)?),
        Command::Diff { from, to } => Ok(diff::run(&from, &to)?),
        Command::Blame { file, name, commit } => Ok(blame::run(&file, &name, commit.as_deref())?),
        Command::Impact { file, name } => Ok(impact::run(&file, &name)?),
        Command::TestImpact { commit } => Ok(test_impact::run(&commit)?),
        Command::Status => Ok(status::run()?),
    };

    match result {
        Ok(output) => {
            print_output(&output, &output_format);
            process::exit(0);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
            process::exit(1);
        }
    }
}

fn print_output(output: &str, format: &str) {
    match format {
        "json" => {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(output) {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_else(|_| output.to_string()));
            } else {
                println!("{}", output);
            }
        }
        _ => println!("{}", output),
    }
}