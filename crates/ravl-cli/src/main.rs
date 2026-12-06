//! `ravl`: the RAVL command-line program.
//!
//! Each subcommand is one job on AVL's files. Subcommands whose task is not
//! done yet are listed so `--help` shows the plan, and say so when run.

mod check;
mod mass;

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
        /// Print the result as one JSON object (see docs/cli-json.md)
        #[arg(long)]
        json: bool,
        /// After the report, print AVL's variable/constraint table with the
        /// D1 ... Dn control variables, as OPER first shows it (with --json:
        /// a "controls" list)
        #[arg(long)]
        controls: bool,
        /// After the report, print the file's counts against AVL 3.52's array
        /// limits (with --json: a "limits" list)
        #[arg(long)]
        limits: bool,
    },
    /// Print the mass summary of a mass file (.mass), as AVL's MASS command does
    Mass {
        /// The .mass file
        file: PathBuf,
        /// The .avl file whose reference point (Xref Yref Zref) the summary
        /// prints [default: <name>.avl beside the mass file, if any]
        #[arg(long)]
        avl: Option<PathBuf>,
        /// Print the summary as one JSON object (see docs/cli-json.md)
        #[arg(long)]
        json: bool,
    },
}

impl Command {
    /// For a subcommand not implemented yet: its name and the task that will
    /// implement it.
    fn pending_task(&self) -> Option<(&'static str, &'static str)> {
        match self {
            Command::Check { .. } | Command::Mass { .. } => None,
        }
    }
}

fn run(cli: Cli) -> ExitCode {
    if let Some((name, task)) = cli.command.pending_task() {
        eprintln!("ravl {name}: not implemented yet (task {task})");
        return ExitCode::FAILURE;
    }
    match cli.command {
        Command::Check {
            file,
            json,
            controls,
            limits,
        } => check::run(&file, json, controls, limits),
        Command::Mass { file, avl, json } => mass::run(&file, avl.as_deref(), json),
    }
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
    fn pending_subcommands_name_their_task() {
        let names: Vec<String> = Cli::command()
            .get_subcommands()
            .map(|c| c.get_name().to_string())
            .collect();
        assert_eq!(names, ["check", "mass"]);
        let cli = Cli::try_parse_from(["ravl", "mass", "a.mass"]).unwrap();
        assert_eq!(cli.command.pending_task(), None);
        let cli = Cli::try_parse_from(["ravl", "check", "a.avl"]).unwrap();
        assert_eq!(cli.command.pending_task(), None);
    }

    #[test]
    fn check_takes_json_before_or_after_the_file() {
        for args in [
            ["ravl", "check", "--json", "a.avl"],
            ["ravl", "check", "a.avl", "--json"],
        ] {
            let cli = Cli::try_parse_from(args).unwrap();
            assert!(matches!(cli.command, Command::Check { json: true, .. }));
        }
        let cli = Cli::try_parse_from(["ravl", "check", "a.avl"]).unwrap();
        assert!(matches!(cli.command, Command::Check { json: false, .. }));
        assert!(Cli::try_parse_from(["ravl", "check", "--json"]).is_err());
        // T296: `ravl mass` takes --json too.
        for args in [
            ["ravl", "mass", "--json", "a.mass"],
            ["ravl", "mass", "a.mass", "--json"],
        ] {
            let cli = Cli::try_parse_from(args).unwrap();
            assert!(matches!(cli.command, Command::Mass { json: true, .. }));
        }
        let cli = Cli::try_parse_from(["ravl", "mass", "a.mass"]).unwrap();
        assert!(matches!(cli.command, Command::Mass { json: false, .. }));
    }

    #[test]
    fn check_controls_flag_alone_and_with_json() {
        for args in [
            ["ravl", "check", "--controls", "a.avl"],
            ["ravl", "check", "a.avl", "--controls"],
        ] {
            let cli = Cli::try_parse_from(args).unwrap();
            assert!(matches!(
                cli.command,
                Command::Check {
                    controls: true,
                    json: false,
                    ..
                }
            ));
        }
        let cli = Cli::try_parse_from(["ravl", "check", "a.avl"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Check {
                controls: false,
                ..
            }
        ));
        let cli = Cli::try_parse_from(["ravl", "check", "--controls", "--json", "a.avl"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Check {
                controls: true,
                json: true,
                ..
            }
        ));
        assert!(Cli::try_parse_from(["ravl", "mass", "--controls", "a.mass"]).is_err());
    }
}
