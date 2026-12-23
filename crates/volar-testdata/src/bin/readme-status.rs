//! Rewrite the task status table in `README.md` from `TASKS.md` (T145).
//!
//! Usage: `cargo run -p volar-testdata --bin readme-status [--check]`.
//! With `--check`, change nothing and exit with status 1 if the table is stale.

use std::fs;
use std::process::ExitCode;

use volar_testdata::status::{count_tasks, status_table, update_readme};
use volar_testdata::workspace_root;

fn main() -> ExitCode {
    let check = std::env::args().any(|a| a == "--check");
    let root = workspace_root();
    let run = || -> Result<bool, String> {
        let tasks = fs::read_to_string(root.join("TASKS.md")).map_err(|e| e.to_string())?;
        let readme = fs::read_to_string(root.join("README.md")).map_err(|e| e.to_string())?;
        let new = update_readme(&readme, &status_table(&count_tasks(&tasks)?))?;
        let changed = new != readme;
        if changed && !check {
            fs::write(root.join("README.md"), new).map_err(|e| e.to_string())?;
        }
        Ok(changed)
    };
    match run() {
        Ok(true) if check => {
            eprintln!(
                "README.md status table is out of date: run cargo run -p volar-testdata --bin readme-status"
            );
            ExitCode::FAILURE
        }
        Ok(changed) => {
            println!(
                "README.md status table {}",
                if changed {
                    "updated"
                } else {
                    "already current"
                }
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
