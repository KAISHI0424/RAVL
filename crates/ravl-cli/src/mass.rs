//! `ravl mass <file.mass>`: print a mass file's summary as AVL's `MASS`
//! command prints it (`MASGET`, then `MASSHO`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The `.avl` file whose reference point (`Xref Yref Zref`) the summary
/// prints: `avl` if given, otherwise `<name>.avl` beside the mass file, as
/// AVL's `LOAD` pairs `<name>.avl` with `<name>.mass`.
pub fn avl_for(mass: &Path, avl: Option<&Path>) -> Option<PathBuf> {
    if let Some(a) = avl {
        return Some(a.to_path_buf());
    }
    let beside = mass.with_extension("avl");
    beside.is_file().then_some(beside)
}

/// The reference point of the `.avl` file at `path`, loaded as AVL loads it.
fn reference_point(path: &Path) -> Result<[f64; 3], String> {
    let name = path.display();
    let bytes = std::fs::read(path).map_err(|e| format!("can't read {name}: {e}"))?;
    let dir = path.parent().unwrap_or(Path::new(""));
    ravl_geom::input::load_avl_bytes(&bytes, dir)
        .map(|f| f.header.xyz_ref)
        .map_err(|e| format!("{name}:{}:{}: error: {}", e.line, e.column, e.message))
}

/// Run `ravl mass`: the summary on stdout, the reader's warnings on stderr
/// (`<file>:<line>: warning: <message>`, as `ravl check` prints them).
/// AVL prints unit names byte for byte, so the summary of a file read as
/// Latin-1 is written as Latin-1 bytes, with the Latin-1 note on stderr.
/// Without an `.avl` file the reference point is the origin, with a note on
/// stderr. A mass or `.avl` file that can't be read, or an `.avl` file AVL
/// would refuse, is an error (exit code 1).
pub fn run(path: &Path, avl: Option<&Path>) -> ExitCode {
    let name = path.display().to_string();
    let file = match ravl_io::mass::read_mass_file(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("ravl mass: can't read {name}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let xyz_ref = match avl_for(path, avl) {
        Some(a) => match reference_point(&a) {
            Ok(r) => r,
            Err(msg) => {
                eprintln!("ravl mass: {msg}");
                return ExitCode::FAILURE;
            }
        },
        None => {
            eprintln!("{name}: note: no .avl file, so the reference point is 0 0 0");
            [0.0; 3]
        }
    };
    for w in &file.warnings {
        eprintln!("{name}:{}: warning: {}", w.line, w.message);
    }
    if file.latin1 {
        eprintln!("{name}: note: {}", crate::check::LATIN1_NOTE);
    }
    let report = file.report(xyz_ref);
    // A Latin-1 file's text has no character past U+00FF.
    let bytes = match ravl_io::text::latin1_bytes(&report).filter(|_| file.latin1) {
        Some(b) => b,
        None => report.into_bytes(),
    };
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if out.write_all(&bytes).and_then(|()| out.flush()).is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
