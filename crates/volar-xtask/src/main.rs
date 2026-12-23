//! `cargo run -p volar-xtask -- assets <dir>`: writes `volar`'s shell
//! completions and man pages to `<dir>`; `... -- man <dir>`: the man pages
//! only (T132); `... -- cli-docs <file>`: the command-line reference page
//! (`docs/cli.md`, T631).

use std::path::PathBuf;
use std::process::ExitCode;

/// The stack of the thread the tasks run on. Windows gives the main
/// thread 1 MiB, which building `volar`'s clap command overflowed in debug
/// builds (CI on #515), as `volar` itself did (T1156).
const STACK_BYTES: usize = 64 << 20;

fn main() -> ExitCode {
    std::thread::Builder::new()
        .name("xtask".into())
        .stack_size(STACK_BYTES)
        .spawn(run)
        .expect("spawn the xtask thread")
        .join()
        .unwrap_or_else(|e| std::panic::resume_unwind(e))
}

fn run() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [task, dir] if task == "assets" || task == "man" => {
            let dir = PathBuf::from(dir);
            let result = if task == "assets" {
                volar_xtask::write_assets(&dir)
            } else {
                volar_xtask::write_man_pages(&dir)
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
            match std::fs::write(file, volar_xtask::cli_markdown()) {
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
                "usage: cargo run -p volar-xtask -- (assets | man) <dir>\n       \
                 cargo run -p volar-xtask -- cli-docs <file>"
            );
            ExitCode::from(2)
        }
    }
}
