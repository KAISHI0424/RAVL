//! `volar compare FIRST SECOND [--case N] [--strips]` (task T2960): prints the
//! differences of two `volar solve --json` files ([`volar_cli::compare`]).

use std::path::Path;
use std::process::ExitCode;

use volar_cli::compare::{cases_of, pairs, text};

/// Runs `volar compare`: exit 0 when the files could be compared, whatever
/// their differences, 1 when they couldn't.
pub fn run(first: &Path, second: &Path, case: Option<usize>, strips: bool) -> ExitCode {
    match compared(first, second, case, strips) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("volar compare: {e}");
            ExitCode::FAILURE
        }
    }
}

fn compared(
    first: &Path,
    second: &Path,
    case: Option<usize>,
    strips: bool,
) -> Result<String, String> {
    let read = |p: &Path| {
        let name = p.display().to_string();
        let text = std::fs::read_to_string(p).map_err(|e| format!("can't read {name}: {e}"))?;
        cases_of(&name, &text)
    };
    let (a, b) = (read(first)?, read(second)?);
    let parts: Vec<String> = pairs(&a, &b, case)?
        .into_iter()
        .map(|(i, j)| text(&a[i], &b[j], strips))
        .collect();
    Ok(parts.join("\n"))
}
