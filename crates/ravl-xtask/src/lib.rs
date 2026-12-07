//! Build helper for RAVL (task T132): writes the shell completions and man
//! pages of the `ravl` program from its argument definitions
//! ([`ravl_cli::cli::Cli`]), so they always match the program.
//!
//! Run `cargo run -p ravl-xtask -- assets <dir>` to write them to `<dir>`,
//! or `cargo run -p ravl-xtask -- man <dir>` for the man pages only (the
//! snapshot test's `crates/ravl-xtask/tests/data/man` is refreshed so).

use std::io;
use std::path::{Path, PathBuf};

use clap::CommandFactory;
use clap_complete::Shell;
use ravl_cli::cli::Cli;

/// The shells completions are written for.
pub const SHELLS: [Shell; 4] = [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::PowerShell];

/// The `ravl` command as clap builds it.
pub fn command() -> clap::Command {
    Cli::command()
}

/// The completion script of `ravl` for `shell`.
pub fn completion(shell: Shell) -> Vec<u8> {
    let mut cmd = command();
    let mut out = Vec::new();
    clap_complete::generate(shell, &mut cmd, "ravl", &mut out);
    out
}

/// The completion script's file name for `shell`, as shells look for it.
pub fn completion_file_name(shell: Shell) -> &'static str {
    match shell {
        Shell::Bash => "ravl.bash",
        Shell::Zsh => "_ravl",
        Shell::Fish => "ravl.fish",
        Shell::PowerShell => "_ravl.ps1",
        _ => unreachable!("no completion file for {shell}"),
    }
}

/// The man pages: `ravl.1` and one `ravl-<subcommand>.1` per subcommand,
/// as (file name, roff text).
pub fn man_pages() -> io::Result<Vec<(String, Vec<u8>)>> {
    // Building propagates the version and help flags to the subcommands.
    let mut cmd = command();
    cmd.build();
    let mut pages = Vec::new();
    let mut page = |name: String, c: clap::Command| -> io::Result<()> {
        let mut out = Vec::new();
        clap_mangen::Man::new(c).render(&mut out)?;
        pages.push((format!("{name}.1"), out));
        Ok(())
    };
    page("ravl".to_string(), cmd.clone())?;
    for sub in cmd.get_subcommands() {
        let name = format!("ravl-{}", sub.get_name());
        page(name.clone(), sub.clone().name(name))?;
    }
    Ok(pages)
}

/// Writes the man pages into `dir` (created if missing) and returns the
/// files written.
///
/// # Errors
/// Any I/O error creating `dir` or writing a file.
pub fn write_man_pages(dir: &Path) -> io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    for (name, text) in man_pages()? {
        let path = dir.join(name);
        std::fs::write(&path, text)?;
        written.push(path);
    }
    Ok(written)
}

/// Writes every completion script and man page into `dir` (created if
/// missing) and returns the files written, in a fixed order.
///
/// # Errors
/// Any I/O error creating `dir` or writing a file.
pub fn write_assets(dir: &Path) -> io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut written = Vec::new();
    for shell in SHELLS {
        let path = dir.join(completion_file_name(shell));
        std::fs::write(&path, completion(shell))?;
        written.push(path);
    }
    written.extend(write_man_pages(dir)?);
    Ok(written)
}
