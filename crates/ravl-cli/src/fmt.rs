//! `ravl fmt <file.avl>`: print the file rewritten in RAVL's layout (task
//! T624).
//!
//! The file is loaded as `ravl check` loads it (so `fmt` accepts exactly
//! the files AVL accepts), then written by `ravl_io::avl::write_avl`:
//! every value AVL reads is kept, comments and spacing are not. Reading the
//! output back gives the same model.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use crate::check::{error_text, file_text, warning_lines};

/// The formatted text of `file` as bytes: Latin-1 bytes for a file read as
/// Latin-1 (names keep the file's bytes), UTF-8 otherwise.
pub fn formatted(file: &ravl_io::avl::AvlFile, latin1: bool) -> Result<Vec<u8>, String> {
    let text = ravl_io::avl::write_avl(file).map_err(|e| e.to_string())?;
    Ok(file_text(&text, latin1))
}

/// Runs `ravl fmt`: the formatted file on stdout, the file's warnings (as
/// `ravl check` prints them) on stderr. A file that can't be read, that
/// AVL refuses, or that can't be written gives exit code 1 and nothing on
/// stdout.
pub fn run(path: &Path) -> ExitCode {
    let name = path.display().to_string();
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("ravl fmt: can't read {name}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let dir = path.parent().unwrap_or(Path::new(""));
    let latin1 = ravl_io::text::decode(&bytes).latin1;
    let file = match ravl_geom::input::load_avl_bytes(&bytes, dir) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::io::stderr()
                .lock()
                .write_all(&error_text(&name, &bytes, latin1, &e));
            return ExitCode::FAILURE;
        }
    };
    let _ = std::io::stderr()
        .lock()
        .write_all(&warning_lines(&name, &file, latin1));
    match formatted(&file, latin1) {
        Ok(out) => {
            let mut stdout = std::io::stdout().lock();
            if stdout
                .write_all(&out)
                .and_then(|()| stdout.flush())
                .is_err()
            {
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ravl fmt: can't write {name} in RAVL's layout: {e}");
            ExitCode::FAILURE
        }
    }
}
