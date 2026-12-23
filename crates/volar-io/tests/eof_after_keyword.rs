//! T179: a `.avl` file that ends right after a keyword (or inside the
//! header), against the reference AVL itself.
//!
//! At the end of the file AVL's `RDLINE` returns the text `EOF` and leaves
//! `NLINE` as it was, and a further read returns `ERR`. Each file in
//! `tests/data/avl-quirks/eof/` (listed in `cases.txt`) ends right after its
//! last line: inside the header, or right after a keyword that needs a data
//! line, with a surface, section or body active as that keyword needs.
//! `eof.txt` records what AVL did, made in that folder with
//!
//! ```text
//! for f in *.avl; do printf "LOAD $f\nQUIT\n" | timeout 30 xvfb-run -a reference/build/avl-3.52/bin/avl; done
//! ```
//!
//! (with the path to the AVL binary adjusted). Most cases are a read error
//! on the keyword's own line. But after `AFILE` and `BFILE` (AVL looks for a
//! file named `EOF`) and after `CONTROL` and `DESIGN` (AVL declares a
//! variable named `EOF`), AVL goes on reading, gets `ERR` and loops for
//! ever; after `AIRFOIL` it quits without a message. VOLAR reports the
//! missing line as an error in every case, naming the file's last line,
//! which is the line AVL names when it reports a read error.

use std::collections::BTreeMap;

use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;

fn quirks(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks").join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The keywords after which AVL does not report a read error.
const AVL_HANGS: &[&str] = &["b_bfile", "c_afile", "c_control", "c_design"];
const AVL_EXITS: &[&str] = &["c_airfoil"];

#[test]
fn every_truncated_file_is_an_error_at_its_last_line() {
    let cases: Vec<String> = quirks("eof/cases.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    let avl: BTreeMap<String, String> = quirks("eof.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (a, b) = l.split_once(' ').unwrap();
            (a.to_string(), b.to_string())
        })
        .collect();
    assert_eq!(avl.len(), cases.len());
    assert_eq!(cases.len(), 26);

    let mut read_errors = 0;
    for name in &cases {
        let src = quirks(&format!("eof/{name}.avl"));
        let last = src.lines().count();
        let e = parse_avl(&src).expect_err(name);
        assert_eq!(e.line, last, "{name}: {e}");
        // After AIRFOIL the end of the file ends an empty list of points.
        let start = if name == "c_airfoil" {
            "AIRFOIL has 0 points; AVL 3.52 needs at least 2"
        } else {
            "file ended; expected "
        };
        assert!(e.message.starts_with(start), "{name}: {e}");
        let verdict = avl[name].as_str();
        if AVL_HANGS.contains(&name.as_str()) {
            assert_eq!(verdict, "hangs", "{name}");
        } else if AVL_EXITS.contains(&name.as_str()) {
            assert_eq!(verdict, "exits", "{name}");
        } else {
            assert_eq!(verdict, format!("read-error {last}"), "{name}");
            read_errors += 1;
        }
    }
    assert_eq!(read_errors, 21);
}

/// `tests/data/avl-quirks/airfoil-points/af<n>.avl`: an `AIRFOIL` with `n`
/// points followed by another `SECTION`. AVL hangs with 0 or 1 points
/// (`airfoil-points.txt`, made like `eof.txt`), so VOLAR refuses them.
#[test]
fn an_airfoil_needs_two_points() {
    let avl = quirks("airfoil-points.txt");
    for (n, verdict) in [(0, "hangs"), (1, "hangs"), (2, "loaded")] {
        assert!(avl.contains(&format!("af{n} {verdict}")), "af{n}");
        let src = quirks(&format!("airfoil-points/af{n}.avl"));
        let got = parse_avl(&src);
        if n < 2 {
            let e = got.expect_err("too few points");
            assert_eq!(e.line, 11);
            let s = if n == 1 { "" } else { "s" };
            assert_eq!(
                e.message,
                format!(
                    "AIRFOIL has {n} point{s}; AVL 3.52 needs at least 2 (it hangs or quits on fewer)"
                )
            );
        } else {
            let f = got.unwrap();
            assert_eq!(f.surfaces[0].sections.len(), 2);
        }
    }
}
