//! T208: `blended_slope` against MAKESURF's camber-slope block (probe
//! `camber_slope`, amake.f lines 517-528), on six section pairs (flat, NACA
//! 2412, 0012, 4415 over x/c 0.1-0.9, 6409, AFILE sd7037 and ag35 over x/c
//! 0.2-0.8), four span fractions, three chord sets and nine chord fractions.
//! The sections are built by VOLAR's own ports (bit-identical to AVL's on
//! Linux), so every slope must match bit for bit on Linux; elsewhere, where
//! the AFILE sections' `cos` may differ in the last bit, to 1e-12.

use proptest::prelude::*;
use volar_geom::airfoil::section_airfoil;
use volar_geom::naca::naca4;
use volar_geom::section::{SectionShape, blended_slope};
use volar_io::coords::read_coordinates;
use volar_testdata::{probe_rows, workspace_root};

fn afile(name: &str, range: [f64; 2]) -> SectionShape {
    let path = workspace_root().join(format!("reference/avl-3.52/runs/{name}.dat"));
    let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let f = read_coordinates(&text).unwrap();
    let (x, y): (Vec<f64>, Vec<f64>) = f.points.iter().map(|p| (p[0], p[1])).unzip();
    section_airfoil(&x, &y, range).unwrap().into()
}

/// The probe's sections, 1 to 7.
fn sections() -> Vec<SectionShape> {
    vec![
        SectionShape::flat(),
        naca4(2412, [0.0, 1.0]).into(),
        naca4(12, [0.0, 1.0]).into(),
        naca4(4415, [0.1, 0.9]).into(),
        afile("sd7037", [0.0, 1.0]),
        afile("ag35", [0.2, 0.8]),
        naca4(6409, [0.0, 1.0]).into(),
    ]
}

const PAIRS: [(usize, usize); 6] = [(1, 2), (3, 4), (5, 6), (2, 5), (1, 1), (7, 3)];

#[test]
fn matches_avl_on_every_pair_and_station() {
    let s = sections();
    let rows = probe_rows("camber_slope").unwrap();
    assert_eq!(rows.len(), 6 * 4 * 3 * 9);
    let linux = volar_testdata::GLIBC_MATH;
    let mut nonzero = 0;
    for (i, r) in rows.iter().enumerate() {
        let pair = r[0] as usize;
        assert_eq!(pair, i / (4 * 3 * 9) + 1);
        let (l, rt) = PAIRS[pair - 1];
        let (fc, chords, xc) = (r[1], [r[2], r[3], r[4]], r[5]);
        let got = blended_slope(&s[l - 1], &s[rt - 1], xc, fc, chords);
        let ok = if linux {
            got.to_bits() == r[6].to_bits()
        } else {
            (got - r[6]).abs() <= 1e-12
        };
        assert!(
            ok,
            "pair {pair}, fc {fc}, chords {chords:?}, xc {xc}: {got:e} vs AVL {:e}",
            r[6]
        );
        nonzero += usize::from(r[6] != 0.0);
    }
    // Every pair but flat-flat and the symmetric ends gives real slopes.
    assert!(nonzero > 400, "{nonzero}");
}

#[test]
fn flat_sections_give_zero() {
    let f = SectionShape::flat();
    for xc in [0.0, 0.3, 1.0, -0.5, 2.0] {
        assert_eq!(blended_slope(&f, &f, xc, 0.4, [1.0, 2.0, 1.5]), 0.0);
    }
}

proptest! {
    /// At fc = 0 the left section's slope (times its chord ratio), at fc = 1
    /// the right one's; equal sections and chords give that section's slope
    /// at every fc, to rounding.
    #[test]
    fn ends_and_equal_sections(des in 0i32..10000, xc in 0.0f64..1.0, fc in 0.0f64..1.0,
                               c in 0.1f64..3.0) {
        let a: SectionShape = naca4(des, [0.0, 1.0]).into();
        let b: SectionShape = naca4(2412, [0.0, 1.0]).into();
        let sa = blended_slope(&a, &a, xc, 0.0, [1.0, 1.0, 1.0]);
        prop_assert_eq!(blended_slope(&a, &b, xc, 0.0, [c, 1.0, c]), sa);
        let sb = blended_slope(&b, &b, xc, 1.0, [1.0, 1.0, 1.0]);
        prop_assert_eq!(blended_slope(&a, &b, xc, 1.0, [1.0, c, c]), sb);
        let mid = blended_slope(&a, &a, xc, fc, [c, c, c]);
        prop_assert!((mid - sa).abs() <= 1e-15 * (1.0 + sa.abs()));
    }
}
