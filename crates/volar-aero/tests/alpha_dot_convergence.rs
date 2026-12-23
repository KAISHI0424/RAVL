//! T1025 (plan A7): mesh convergence of the alpha-dot derivatives on a
//! generated wing-tail model (the wing and tail of
//! `alpha_dot_derivatives.rs`, tail at x 4 but z 1.0), at three
//! densities, each doubling the chordwise and spanwise counts of both
//! surfaces (wing 4 x 8 to 16 x 32, tail 3 x 4 to 12 x 16).
//!
//! Measured (2026-12-11): CL per alpha-hat 2.0465, 1.8662, 1.8284 and Cm
//! per alpha-hat -7.5946, -6.9240, -6.7835; the change shrinks by a
//! factor 4.8 per doubling. A fourth density (wing 32 x 64, 10 s in a
//! release build, left out to keep CI fast) gave 1.8257 and -6.7733, a
//! factor 13.8 more.
//!
//! Why z 1.0: with the tail 0.3 above the wing's wake (T1022's model) the
//! wake legs' vortex cores (AVL's default `VRCOREW` 2, twice the strip
//! width) reach the tail's control points on the coarse meshes, and the
//! lattice's own quasi-steady Cm_alpha converges unevenly there too
//! (-1.861, -1.909, -2.023, -2.066: changes 0.048, 0.113, 0.044), as does
//! Cm per alpha-hat (-9.500, -9.145, -8.222, -7.864). At z 1.0 the cores
//! stay clear and both converge steadily (Cm_alpha -2.094, -2.181,
//! -2.199, -2.200).

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::lag::alpha_dot_derivatives;
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.25, 0.0, 0.0];

/// (CL, Cm) per alpha-hat with `k` times the coarsest counts.
fn derivatives(k: usize) -> (f64, f64) {
    let (wc, ws, tc, ts) = (4 * k, 8 * k, 3 * k, 4 * k);
    let src = format!(
        "Wing and tail\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n{wc} 1.0 {ws} 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
         SURFACE\nTail\n{tc} 1.0 {ts} 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
         SECTION\n4 0 1.0 0.5 0\nSECTION\n4 1.5 1.0 0.5 0\n"
    );
    let avl = parse_avl(&src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let pt = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: XREF,
        cdref: 0.0,
    };
    let d = alpha_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
    (d.cl, d.cm[1])
}

#[test]
fn changes_shrink_with_every_doubling() {
    let values: Vec<(f64, f64)> = [1, 2, 4].iter().map(|&k| derivatives(k)).collect();
    eprintln!("{values:?}");
    for (name, pick) in [("CL", 0usize), ("Cm", 1)] {
        let v: Vec<f64> = values
            .iter()
            .map(|x| if pick == 0 { x.0 } else { x.1 })
            .collect();
        let d: Vec<f64> = v.windows(2).map(|w| w[1] - w[0]).collect();
        // Monotone: every change has the same sign.
        assert!(
            d.iter().all(|x| x.signum() == d[0].signum()),
            "{name}: {v:?}"
        );
        let ratios: Vec<f64> = d.windows(2).map(|w| w[0] / w[1]).collect();
        eprintln!("{name}: {v:?}, change ratios {ratios:?}");
        // Halves at least once per doubling.
        for r in &ratios {
            assert!(*r >= 2.0, "{name}: ratios {ratios:?}");
        }
    }
}
