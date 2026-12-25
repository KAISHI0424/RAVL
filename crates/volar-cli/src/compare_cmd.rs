//! `volar compare FIRST SECOND [--case N] [--strips] [--changed] [--json]`
//! (tasks T2960, T2964, T2967): prints the differences of two `volar solve --json` files ([`volar_cli::compare`]).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};
use volar_cli::compare::{cases_of, compared, pairs, text};

/// Runs `volar compare`: exit 0 when the files could be compared, whatever
/// their differences, 1 when they couldn't.
pub fn run(
    first: &Path,
    second: &Path,
    case: Option<usize>,
    strips: bool,
    (changed, as_json): (bool, bool),
) -> ExitCode {
    let cases = match comparisons(first, second, case, strips) {
        Ok(cases) => cases,
        Err(e) => {
            eprintln!("volar compare: {e}");
            return ExitCode::FAILURE;
        }
    };
    if as_json {
        let (a, b) = (first.display().to_string(), second.display().to_string());
        println!("{}", json!({ "first": a, "second": b, "cases": cases }));
    } else {
        let parts: Vec<String> = cases.iter().map(|c| text(c, changed)).collect();
        print!("{}", parts.join("\n"));
    }
    ExitCode::SUCCESS
}

/// The comparison of every pair of run cases.
fn comparisons(
    first: &Path,
    second: &Path,
    case: Option<usize>,
    strips: bool,
) -> Result<Vec<Value>, String> {
    let read = |p: &Path| {
        let name = p.display().to_string();
        let text = std::fs::read_to_string(p).map_err(|e| format!("can't read {name}: {e}"))?;
        cases_of(&name, &text)
    };
    let (a, b) = (read(first)?, read(second)?);
    let pairs = pairs(&a, &b, case)?;
    Ok(pairs
        .into_iter()
        .map(|(i, j)| compared(&a[i], &b[j], strips))
        .collect())
}
