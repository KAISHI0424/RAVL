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
    // AVL counts the image surfaces and bodies YDUPLICATE adds.
    let surfaces: usize = file
        .surfaces
        .iter()
        .map(|s| 1 + usize::from(s.y_duplicate.is_some()))
        .sum();
    let bodies: usize = file
        .bodies
        .iter()
        .map(|b| 1 + usize::from(b.y_duplicate.is_some()))
        .sum();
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

/// Run `ravl check` on `path`: exit code 0 when the file loads, 1 when it
/// can't be read or AVL would refuse it (or stop while building it).
pub fn run(path: &Path) -> ExitCode {
    let name = path.display().to_string();
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("ravl check: can't read {name}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let dir = path.parent().unwrap_or(Path::new(""));
    // AVL reads bytes (text that is not UTF-8 is read as Latin-1), samples
    // each airfoil and body shape at its line, and stops while placing the
    // strips of a surface whose Nspanwise is too few for its sections.
    match ravl_geom::input::load_avl_bytes(&bytes, dir) {
        Ok(file) => {
            let latin1 = ravl_io::text::decode(&bytes).latin1;
            print!("{}", report(&name, &file, latin1));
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
}
