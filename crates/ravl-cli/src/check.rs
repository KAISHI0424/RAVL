//! `ravl check <file.avl>`: load a configuration as AVL does and report it.

use std::path::Path;
use std::process::ExitCode;

use ravl_io::avl::{AvlFile, parse_avl_bytes_in_checking};

/// What `ravl check` prints for a file that loads: one line per warning, in
/// the order AVL meets them, then a summary. `name` is the file name as the
/// user gave it.
pub fn report(name: &str, file: &AvlFile) -> String {
    let mut out = String::new();
    for w in &file.warnings {
        out.push_str(&format!("{name}:{}: warning: {}\n", w.line, w.message));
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
    // AVL also stops while placing the strips of a surface whose Nspanwise
    // is too few for its sections; checked when AVL builds each surface.
    let spanwise =
        |s: &ravl_io::avl::Surface| ravl_geom::input::check_surface_spanwise(s).map_err(Into::into);
    // AVL reads bytes: text that is not UTF-8 is read as Latin-1.
    match parse_avl_bytes_in_checking(&bytes, dir, spanwise) {
        Ok(file) => {
            print!("{}", report(&name, &file));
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
            report("w.avl", &f),
            "w.avl:15: warning: misplaced line 'BSEC': no active body for this section\n\
             w.avl:16: warning: line ignored: 1 2 3 4\n\
             w.avl: loaded, 2 surfaces and 0 bodies (images included), 2 warnings\n"
        );
        let f = parse_avl("T\n0\n0 0 0\n1 1 1\n0 0 0\nBODY\nB\n4 1\n").unwrap();
        assert_eq!(
            report("b.avl", &f),
            "b.avl: loaded, 0 surfaces and 1 body (images included), 0 warnings\n"
        );
    }
}
