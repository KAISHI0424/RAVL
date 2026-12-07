//! `cargo run -p ravl-xtask -- assets <dir>`: writes `ravl`'s shell
//! completions and man pages to `<dir>`; `... -- man <dir>`: the man pages
//! only (T132); `... -- cli-docs <file>`: the command-line reference page
//! (`docs/cli.md`, T631).

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [task, dir] if task == "assets" || task == "man" => {
            let dir = PathBuf::from(dir);
            let result = if task == "assets" {
                ravl_xtask::write_assets(&dir)
            } else {
                ravl_xtask::write_man_pages(&dir)
            };
            match result {
                Ok(files) => {
                    for f in files {
                        println!("{}", f.display());
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("xtask {task}: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        [task, file] if task == "cli-docs" => {
            match std::fs::write(file, ravl_xtask::cli_markdown()) {
                Ok(()) => {
                    println!("{file}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("xtask cli-docs: {file}: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!(
                "usage: cargo run -p ravl-xtask -- (assets | man) <dir>\n       \
                 cargo run -p ravl-xtask -- cli-docs <file>"
            );
            ExitCode::from(2)
        }
    }
}
