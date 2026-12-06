//! `ravl check <file.avl>`: load a configuration as AVL does and report it.

use std::path::Path;
use std::process::ExitCode;

use ravl_io::avl::AvlFile;

/// The note `ravl check` prints for a file it read as Latin-1.
pub const LATIN1_NOTE: &str = "read as Latin-1: the file is not UTF-8";

/// What `ravl check` prints for a file that loads: one line per warning, in
/// the order AVL meets them, a note if the file was read as Latin-1 (it is
/// not UTF-8; see `ravl_io::text`), AVL's own summary after `LOAD` (Mach,
/// bodies, surfaces, strips, vortices, control and design variables,
/// symmetry planes; `ravl_geom::input::LoadSummary`), then RAVL's one-line
/// summary. `name` is the file name as the user gave it.
pub fn report(name: &str, file: &AvlFile, latin1: bool) -> String {
    let mut out = String::new();
    for w in &file.warnings {
        out.push_str(&format!("{name}:{}: warning: {}\n", w.line, w.message));
    }
    if latin1 {
        out.push_str(&format!("{name}: note: {LATIN1_NOTE}\n"));
    }
    // AVL's own summary after LOAD, as it prints it.
    if let Ok(summary) = ravl_geom::input::LoadSummary::of(file) {
        out.push_str(&summary.avl_text());
    }
    let (surfaces, bodies) = counts(file);
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    out.push_str(&format!(
        "{name}: loaded, {} and {} (images included), {}\n",
        plural(surfaces, "surface", "surfaces"),
        plural(bodies, "body", "bodies"),
        plural(file.warnings.len(), "warning", "warnings"),
    ));
    out
}

/// The surfaces and bodies AVL builds: the file's own plus the images
/// `YDUPLICATE` adds.
fn counts(file: &AvlFile) -> (usize, usize) {
    let surfaces = file
        .surfaces
        .iter()
        .map(|s| 1 + usize::from(s.y_duplicate.is_some()))
        .sum();
    let bodies = file
        .bodies
        .iter()
        .map(|b| 1 + usize::from(b.y_duplicate.is_some()))
        .sum();
    (surfaces, bodies)
}

/// How `ravl check` ended for a file.
#[derive(Debug)]
pub enum Outcome<'a> {
    /// The file loads; `latin1` when it was read as Latin-1.
    Loaded { file: &'a AvlFile, latin1: bool },
    /// AVL would refuse the file, or stop while building it.
    Refused(&'a ravl_io::lexer::LexError),
    /// The file can't be read (the message says why).
    Unreadable(String),
}

/// What `ravl check --json` prints: one JSON object on one line, keys in
/// alphabetical order (schema in `docs/cli-json.md`).
pub fn json_report(name: &str, outcome: &Outcome<'_>) -> String {
    use serde_json::json;
    let v = match outcome {
        Outcome::Loaded { file, latin1 } => {
            let (surfaces, bodies) = counts(file);
            let warnings: Vec<_> = file
                .warnings
                .iter()
                .map(|w| json!({"line": w.line, "message": w.message}))
                .collect();
            json!({
                "file": name,
                "status": "loaded",
                "latin1": latin1,
                "warnings": warnings,
                "surfaces": surfaces,
                "bodies": bodies,
            })
        }
        Outcome::Refused(e) => json!({
            "file": name,
            "status": "error",
            "error": {"line": e.line, "column": e.column, "message": e.message},
        }),
        Outcome::Unreadable(msg) => json!({
            "file": name,
            "status": "error",
            "error": {"line": null, "column": null, "message": msg},
        }),
    };
    format!("{v}\n")
}

/// Run `ravl check` on `path`: exit code 0 when the file loads, 1 when it
/// can't be read or AVL would refuse it (or stop while building it). With
/// `json`, the result goes to standard output as one JSON object
/// ([`json_report`]), errors included. With `controls`, a file that loads
/// is followed by AVL's variable/constraint table
/// ([`ravl_geom::input::variable_table`]), written as AVL's bytes.
pub fn run(path: &Path, json: bool, controls: bool) -> ExitCode {
    let name = path.display().to_string();
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            let msg = format!("can't read {name}: {e}");
            if json {
                print!("{}", json_report(&name, &Outcome::Unreadable(msg)));
            } else {
                eprintln!("ravl check: {msg}");
            }
            return ExitCode::FAILURE;
        }
    };
    let dir = path.parent().unwrap_or(Path::new(""));
    // AVL reads bytes (text that is not UTF-8 is read as Latin-1), samples
    // each airfoil and body shape at its line, and stops while placing the
    // strips of a surface whose Nspanwise is too few for its sections.
    let result = ravl_geom::input::load_avl_bytes(&bytes, dir);
    let latin1 = ravl_io::text::decode(&bytes).latin1;
    if json {
        let outcome = match &result {
            Ok(file) => Outcome::Loaded { file, latin1 },
            Err(e) => Outcome::Refused(e),
        };
        print!("{}", json_report(&name, &outcome));
        return if result.is_ok() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    match result {
        Ok(file) => {
            print!("{}", report(&name, &file, latin1));
            if controls {
                use std::io::Write;
                let mut out = std::io::stdout().lock();
                // Names are AVL's bytes, which may cut a UTF-8 character.
                if out
                    .write_all(&ravl_geom::input::variable_table(&file))
                    .and_then(|()| out.flush())
                    .is_err()
                {
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{name}:{}:{}: error: {}", e.line, e.column, e.message);
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ravl_io::avl::parse_avl;

    #[test]
    fn report_counts_images_and_warnings() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1\nYDUPLICATE\n0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\nBSEC\n1 2 3 4\n";
        let f = parse_avl(src).unwrap();
        assert_eq!(
            report("w.avl", &f, false),
            "w.avl:15: warning: misplaced line 'BSEC': no active body for this section\n\
             w.avl:16: warning: line ignored: 1 2 3 4\n \
             Mach =    0.0000\n\n    0 Bodies\n    2 Solid surfaces\n    0 Strips\n    0 Vortices\n\n    \
             0 Control variables\n    0 Design parameters\n\
             w.avl: loaded, 2 surfaces and 0 bodies (images included), 2 warnings\n"
        );
        let f = parse_avl("T\n0\n0 0 0\n1 1 1\n0 0 0\nBODY\nB\n4 1\n").unwrap();
        let avl = format!(
            " Mach ={:>10}\n\n    1 Bodies\n    0 Solid surfaces\n    0 Strips\n    0 Vortices\n\n{}",
            "0.0000", "    0 Control variables\n    0 Design parameters\n"
        );
        assert_eq!(
            report("b.avl", &f, false),
            format!("{avl}b.avl: loaded, 0 surfaces and 1 body (images included), 0 warnings\n")
        );
        assert_eq!(
            report("b.avl", &f, true),
            format!(
                "b.avl: note: read as Latin-1: the file is not UTF-8\n{avl}\
                 b.avl: loaded, 0 surfaces and 1 body (images included), 0 warnings\n"
            )
        );
    }

    #[test]
    fn json_report_exact() {
        let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1\nYDUPLICATE\n0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\nBSEC\n1 2 3 4\n";
        let f = parse_avl(src).unwrap();
        assert_eq!(
            json_report(
                "w.avl",
                &Outcome::Loaded {
                    file: &f,
                    latin1: false
                }
            ),
            "{\"bodies\":0,\"file\":\"w.avl\",\"latin1\":false,\"status\":\"loaded\",\
             \"surfaces\":2,\"warnings\":[{\"line\":15,\"message\":\"misplaced line 'BSEC': \
             no active body for this section\"},{\"line\":16,\"message\":\"line ignored: 1 2 3 \
             4\"}]}\n"
        );
        let e = ravl_io::lexer::LexError {
            line: 3,
            column: 7,
            message: "bad \"number\"\t\u{e9}".into(),
        };
        assert_eq!(
            json_report("a b.avl", &Outcome::Refused(&e)),
            "{\"error\":{\"column\":7,\"line\":3,\"message\":\"bad \\\"number\\\"\\t\u{e9}\"},\
             \"file\":\"a b.avl\",\"status\":\"error\"}\n"
        );
        assert_eq!(
            json_report("x", &Outcome::Unreadable("can't read x".into())),
            "{\"error\":{\"column\":null,\"line\":null,\"message\":\"can't read x\"},\
             \"file\":\"x\",\"status\":\"error\"}\n"
        );
    }

    proptest::proptest! {
        /// Any warnings and file name survive the JSON round trip, on one line.
        #[test]
        fn json_round_trips(
            name in "\\PC{0,20}",
            ws in proptest::collection::vec((0usize..100_000, "\\PC{0,40}|[\\x00-\\x1f\"\\\\]{0,5}"), 0..6),
            latin1: bool,
        ) {
            let f = AvlFile {
                header: parse_avl("T\n0\n0 0 0\n1 1 1\n0 0 0\n").unwrap().header,
                surfaces: Vec::new(),
                bodies: Vec::new(),
                warnings: ws.iter().map(|(l, m)| ravl_io::Warning::new(*l, m.clone())).collect(),
            };
            let out = json_report(&name, &Outcome::Loaded { file: &f, latin1 });
            proptest::prop_assert!(out.ends_with('\n'));
            proptest::prop_assert_eq!(out.matches('\n').count(), 1);
            let v: serde_json::Value = serde_json::from_str(&out).unwrap();
            proptest::prop_assert_eq!(v["file"].as_str(), Some(name.as_str()));
            proptest::prop_assert_eq!(v["latin1"].as_bool(), Some(latin1));
            let got: Vec<(usize, String)> = v["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| (w["line"].as_u64().unwrap() as usize, w["message"].as_str().unwrap().to_string()))
                .collect();
            proptest::prop_assert_eq!(got, ws);
        }
    }
}
