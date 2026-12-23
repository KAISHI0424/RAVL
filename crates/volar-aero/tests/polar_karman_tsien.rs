//! T1339: `SpanPolars::karman_tsien` makes `strip_lookup` read each
//! section's Mach-0 table with the Karman-Tsien rule
//! (`compress::lookup_karman_tsien`).
//!
//! - test.avl with tests/data/polars/test.polars (Wing root.csv -> tip.csv,
//!   H-stab root.csv): every strip's lookup with the switch equals the
//!   blend of `lookup_karman_tsien` of its two sections (AVL's CDCL
//!   weights) to 1e-12 at Mach 0.5 and 0.7, and the plain lookup bit for
//!   bit at Mach 0.
//! - A side file reads with the switch off.

use volar_aero::compress::lookup_karman_tsien;
use volar_aero::polar::{read_side_file, strip_lookup, strip_weights};
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn strip_lookups_with_the_rule() {
    let path = runs_dir().join("test.avl");
    let case = volar_io::case::load(&path).unwrap();
    let dir = workspace_root().join("tests/data/polars");
    let text = std::fs::read_to_string(dir.join("test.polars")).unwrap();
    let plain = read_side_file(&text, &case.avl, &dir).unwrap();
    assert!(!plain.karman_tsien);
    let mut kt = plain.clone();
    kt.karman_tsien = true;
    let weights = strip_weights(&case.avl).unwrap();
    assert!(weights.len() > 10);
    let mut checked = 0;
    for w in &weights {
        for cl in [-0.2, 0.3, 0.7] {
            let a = strip_lookup(&kt, w, cl, 6e5, 0.0);
            let b = strip_lookup(&plain, w, cl, 6e5, 0.0);
            assert_eq!(format!("{a:?}"), format!("{b:?}"));
            for m in [0.5, 0.7] {
                let Some(got) = strip_lookup(&kt, w, cl, 6e5, m) else {
                    continue;
                };
                let secs = &kt.sections[w.surface];
                let at = |k: Option<usize>| {
                    k.map_or((0.0, 0.0), |k| {
                        let p = lookup_karman_tsien(&kt.tables[k], cl, 6e5, m);
                        (p.cd, p.cm)
                    })
                };
                let (l, r) = (secs[w.section], secs[w.section + 1]);
                let (a, b) = (at(l), at(r));
                let fc = if l == r { 0.0 } else { w.frac };
                let cd = (1.0 - fc) * a.0 + fc * b.0;
                let cm = (1.0 - fc) * a.1 + fc * b.1;
                assert!((got.cd - cd).abs() <= 1e-12 * cd.abs(), "{w:?} {cl} {m}");
                assert!((got.cm - cm).abs() <= 1e-12 * cm.abs(), "{w:?} {cl} {m}");
                // And not the plain lookup's cm.
                let p = strip_lookup(&plain, w, cl, 6e5, m).unwrap();
                assert_ne!(p.cm, got.cm);
                checked += 1;
            }
        }
    }
    assert!(checked > 40, "{checked}");
}
