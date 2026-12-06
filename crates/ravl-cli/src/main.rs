//! `ravl`: the RAVL command-line program.
//!
//! Each subcommand is one job on AVL's files. Subcommands whose task is not
//! done yet are listed so `--help` shows the plan, and say so when run.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// `--version` text: RAVL's version and the AVL version it ports.
const LONG_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (Rust port of AVL 3.52)");

#[derive(Debug, Parser)]
#[command(
    name = "ravl",
    // Usage lines say `ravl`, not the file name (`ravl.exe` on Windows).
    bin_name = "ravl",
    version = env!("CARGO_PKG_VERSION"),
    long_version = LONG_VERSION,
    about = "RAVL: a Rust port of MIT's AVL (Drela and Youngren)",
    long_about = "RAVL: a Rust port of MIT's AVL 3.52 (Mark Drela and Harold Youngren), \
                  a vortex-lattice program for aerodynamics and flight dynamics.",
    propagate_version = true,
    subcommand_required = true,
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Load a configuration (.avl) as AVL does and report its problems
    Check {
        /// The .avl file
        file: PathBuf,
    },
    /// Print the mass summary of a mass file (.mass), as AVL's MASS command does
    Mass {
        /// The .mass file
        file: PathBuf,
    },
}

impl Command {
    /// The subcommand's name and the task that will implement it.
    fn pending_task(&self) -> (&'static str, &'static str) {
        match self {
            Command::Check { .. } => ("check", "T190"),
            Command::Mass { .. } => ("mass", "T113"),
        }
    }
}

fn run(cli: Cli) -> ExitCode {
    let (name, task) = cli.command.pending_task();
    eprintln!("ravl {name}: not implemented yet (task {task})");
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    run(Cli::parse())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn version_names_avl() {
        assert_eq!(
            LONG_VERSION,
            format!("{} (Rust port of AVL 3.52)", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn every_subcommand_names_its_task() {
        let names: Vec<String> = Cli::command()
            .get_subcommands()
            .map(|c| c.get_name().to_string())
            .collect();
        assert_eq!(names, ["check", "mass"]);
        for (args, name, task) in [
            (["ravl", "check", "a.avl"], "check", "T190"),
            (["ravl", "mass", "a.mass"], "mass", "T113"),
        ] {
            let cli = Cli::try_parse_from(args).unwrap();
            assert_eq!(cli.command.pending_task(), (name, task));
        }
    }
}
