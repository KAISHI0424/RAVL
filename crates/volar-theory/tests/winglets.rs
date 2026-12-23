//! T440: winglets. A rectangular wing (AR 8, span 2, untwisted) with
//! vertical winglets of height h/b = 0.05, 0.1 and 0.2 (same chord),
//! against the optimum span efficiency of the same Trefftz-plane trace
//! ([`trefftz_optimum_efficiency`], Munk's minimum induced drag for a
//! nonplanar system, extrapolated from two panel sizes). The optimum's
//! own checks (flat wing 1, box wing against Prandtl's fit, biplane
//! against Prandtl's σ) are in the analytic module's unit tests.
//!
//! Span efficiency is `CL²/(π AR CDi)` from AVL's Trefftz plane, with the
//! wing's own area and span (the winglets add no reference area).
//!
//! Findings (4 chordwise vortices, 16 strips per half wing, winglets in
//! the wing's COMPONENT):
//! - The optimum for winglets is e = 1.112, 1.219, 1.419 at h/b 0.05,
//!   0.1, 0.2 (the box wing of h/b 0.2 reaches 1.472).
//! - The untwisted wing reaches 97.1%, 97.3% and 94.9% of it (the flat
//!   wing alone 97.2% of its optimum 1): winglets raise e by 11%, 22%
//!   and 38%, close to the optimum's gain, never above the optimum.
//! - In separate components (AVL's default) the winglets give only
//!   +0.3%, +1.5%, +5.0% at 16 strips (+1.2%, +4.0%, +10% at 32): the
//!   cross-component core at the junction, as for the T-tail (T434).
//!   The row's band formula was replaced by the computed optimum.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::trefftz_optimum_efficiency;

const AR: f64 = 8.0;
const HEIGHTS: [f64; 3] = [0.05, 0.1, 0.2];

/// Half wing (y symmetry) of span 2 and chord 0.25, with a vertical
/// winglet of height `h` at the tip when `h > 0`.
fn wing(h: f64, one_component: bool) -> String {
    let c = 2.0 / AR;
    let comp = if one_component { "COMPONENT\n1\n" } else { "" };
    let mut t = format!(
        "W\n0.0\n1 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n4 1.0 16 1.0\n{comp}\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c
    );
    if h > 0.0 {
        let n = (16.0 * h).ceil().max(3.0);
        t += &format!(
            "SURFACE\nWinglet\n4 1.0 {n} 1.0\n{comp}\
             SECTION\n0.0 1.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 {h} {c} 0.0\n"
        );
    }
    t
}

/// Trefftz-plane span efficiency.
fn efficiency(text: &str) -> f64 {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let ff = solve(&f, &mesh, &op, &[]).unwrap().far_field.value;
    ff.cl * ff.cl / (PI * AR * ff.cd)
}

/// Optimum span efficiency of the wing-and-winglets trace (span 2).
fn optimum(h: f64) -> f64 {
    let trace: &[(f64, f64)] = &[(-1.0, h), (-1.0, 0.0), (1.0, 0.0), (1.0, h)];
    let p = h / 4.0;
    2.0 * trefftz_optimum_efficiency(&[trace], p / 2.0) - trefftz_optimum_efficiency(&[trace], p)
}

#[test]
fn winglets_against_the_nonplanar_optimum() {
    let flat = efficiency(&wing(0.0, true));
    assert!(flat < 1.0 && flat > 0.96, "{flat}");
    let mut last = flat;
    for hb in HEIGHTS {
        let h = 2.0 * hb;
        let e = efficiency(&wing(h, true));
        let best = optimum(h);
        assert!(e > last, "h/b {hb}: {e} not above {last}");
        last = e;
        assert!(e < best && e > 0.94 * best, "h/b {hb}: {e} against {best}");
        // The gain follows the optimum's gain.
        let gain = e / flat - 1.0;
        let best_gain = best - 1.0;
        assert!(
            (gain / best_gain - 1.0).abs() < 0.1,
            "h/b {hb}: {gain} against {best_gain}"
        );
        // Separate components: little gain.
        let separate = efficiency(&wing(h, false)) / flat - 1.0;
        assert!(
            separate > 0.0 && separate < 0.4 * gain,
            "h/b {hb}: {separate} against {gain}"
        );
    }
}
