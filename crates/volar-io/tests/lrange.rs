//! T175: the surface flag `full_range` (AVL's `LRANGE`), against the
//! reference AVL itself.
//!
//! AVL uses `LRANGE` only in its `CPOM` command (OML surface pressures),
//! which refuses to run, printing "ERROR in CPOML: implemented only for
//! surfaces defined using full range of input airfoils", when any surface
//! has `LRANGE = F`. Each file in `tests/data/avl-quirks/lrange/` tests one
//! case of `ainput.f` lines 321, 669, 753, 835 and 937. `lrange.txt` lists
//! AVL's answer for each, made in that folder with
//!
//! ```text
//! for f in s*.avl; do
//!   out=$(printf "LOAD $f\nOPER\nX\nCPOM\n\nQUIT\n" | xvfb-run -a reference/build/avl-3.52/bin/avl 2>&1)
//!   if echo "$out" | grep -q "ERROR in CPOML"; then r=partial; else r=full; fi
//!   echo "${f%.avl} $r"
//! done
//! ```
//!
//! (with the path to the AVL binary adjusted, and `cpoml.dat` deleted after).

use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/lrange")
}

/// VOLAR's flag for every surface of each file, in file order.
const EXPECTED: &[(&str, &[bool])] = &[
    ("s01_none", &[true]),
    ("s02_naca_partial", &[false]),
    ("s03_airfoil_partial", &[false]),
    ("s04_afile_partial", &[false]),
    // The flag is cleared before AVL finds the bad quotes.
    ("s05_afile_bad_quotes", &[false]),
    // A later full-range airfoil on the same section does not set it back.
    ("s06_replaced", &[false]),
    ("s07_nearly_full", &[true]),
    // 0.01 and 0.99 themselves still count as the full range.
    ("s08_boundaries", &[true]),
    ("s09_clamped", &[true]),
    ("s10_one_number", &[true]),
    // No active section yet: AVL reports a misplaced line and moves on.
    ("s11_misplaced", &[true]),
    // A BFILE range never clears a surface's flag.
    ("s12_bfile", &[true]),
    ("s13_two_surfaces", &[false, true]),
    ("s14_yduplicate", &[false]),
    ("s15_unreadable", &[true]),
    ("s16_two_blanks", &[false]),
    ("s17_short_line", &[true]),
    ("s18_upper_only", &[false]),
    ("s19_body_then_surface", &[true]),
    // A tab is not the blank AVL looks for after the keyword.
    ("s20_tab_range", &[true]),
];

#[test]
fn surface_flags_match_avl_cpom() {
    let log = std::fs::read_to_string(dir().with_extension("txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let avl: Vec<(&str, &str)> = log
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_once(' ').unwrap())
        .collect();
    let names: Vec<&str> = EXPECTED.iter().map(|(n, _)| *n).collect();
    assert_eq!(avl.iter().map(|(n, _)| *n).collect::<Vec<_>>(), names);
    let mut files = std::fs::read_dir(dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    files.sort();
    assert_eq!(
        files,
        names.iter().map(|n| format!("{n}.avl")).collect::<Vec<_>>()
    );

    for ((name, flags), (_, verdict)) in EXPECTED.iter().zip(&avl) {
        let src = std::fs::read_to_string(dir().join(format!("{name}.avl"))).unwrap();
        let f = parse_avl(&src).unwrap_or_else(|e| panic!("{name}: {e}"));
        let ours: Vec<bool> = f.surfaces.iter().map(|s| s.full_range).collect();
        assert_eq!(ours, *flags, "{name}");
        let all = ours.iter().all(|&b| b);
        assert_eq!(*verdict, if all { "full" } else { "partial" }, "{name}");
    }
}
