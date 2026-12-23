//! T1066: the alpha-dot derivatives with the tail near the wing's wake,
//! with and without the wake's vortex cores.
//!
//! The wing and tail of `alpha_dot_convergence.rs` (T1025), the tail 0.3
//! above the wake, at the same three densities, each doubling both
//! surfaces' chordwise and spanwise counts; once with AVL's default cores
//! (`VRCOREC` 0, `VRCOREW` 2: twice the strip width) and once with
//! `CORE 0 0`, where every vortex is a line.
//!
//! Findings:
//! - The coarse-mesh error comes from the cores. As lines the wake legs
//!   give Cm per alpha-hat -7.840, -7.818 and -7.821: the change shrinks
//!   by a factor 9 per doubling, and the coarsest mesh is within 0.3% of
//!   the finest. Cm_alpha (-2.063, -2.071, -2.072) shrinks by 17.
//! - With the default cores it is -9.500, -9.145 and -8.222, 21%, 17% and
//!   5% too large in size: the change GROWS with the first two doublings,
//!   because the core (twice the strip width: 1.6 at mid-semispan on the
//!   coarsest mesh, 0.4 on the finest) has to come down to the 0.3 between
//!   wake and tail before the tail feels the full downwash. Cm_alpha is
//!   10%, 8% and 2% too small.
//! - Half the width factor (`CORE 0 1`) on one mesh gives nearly the
//!   default's answer one doubling finer (-9.487, -8.220, -7.863): the
//!   core's width against the tail's height sets the error, not the
//!   lattice's density.

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::lag::alpha_dot_derivatives;
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.25, 0.0, 0.0];

/// Quasi-steady `Cm_α` and Cm per alpha-hat with `k` times the coarsest
/// counts and the header line `core`.
fn moments(k: usize, core: &str) -> [f64; 2] {
    let (wc, ws, tc, ts) = (4 * k, 8 * k, 3 * k, 4 * k);
    let src = format!(
        "Wing and tail\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n{core}0.0\n\
         SURFACE\nWing\n{wc} 1.0 {ws} 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
         SURFACE\nTail\n{tc} 1.0 {ts} 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
         SECTION\n4 0 0.3 0.5 0\nSECTION\n4 1.5 0.3 0.5 0\n"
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
    let s = p.solve(&avl, &mesh, &pt, &[]).unwrap();
    let d = alpha_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
    // At alpha 0 the wind's alpha derivative is +z.
    [s.totals.derivs.u[2].cm.y, d.cm[1]]
}

#[test]
fn the_cores_set_the_coarse_mesh_error() {
    let at = |core: &str| [1, 2, 4].map(|k| moments(k, core));
    let lines = at("CORE\n0 0 1\n");
    let default = at("");
    let half = at("CORE\n0 1 1\n");
    println!("lines {lines:?}\ndefault cores {default:?}\nhalf width {half:?}");
    let close = |got: [[f64; 2]; 3], want: [[f64; 2]; 3]| {
        for (g, w) in got.iter().flatten().zip(want.iter().flatten()) {
            assert!((g - w).abs() < 1e-6, "{got:?}");
        }
    };
    close(
        lines,
        [
            [-2.062924542, -7.839930277],
            [-2.071129178, -7.818098109],
            [-2.071601193, -7.820505731],
        ],
    );
    close(
        default,
        [
            [-1.860991962, -9.500479628],
            [-1.909459917, -9.144646420],
            [-2.022684827, -8.222009464],
        ],
    );
    // AVL's defaults are what an absent CORE line means.
    assert_eq!(at("CORE\n0 2 0.75\n"), default);
    for i in 0..2 {
        // Lines: the change shrinks by at least 2 per doubling.
        let change = |v: &[[f64; 2]; 3]| [v[1][i] - v[0][i], v[2][i] - v[1][i]].map(f64::abs);
        let [first, second] = change(&lines);
        assert!(first >= 2.0 * second, "{first} {second}");
        // Default cores: it grows instead.
        let [first, second] = change(&default);
        assert!(first < second, "{first} {second}");
        // Half the width is the default one doubling finer.
        for k in 0..2 {
            let gap = half[k][i] / default[k + 1][i] - 1.0;
            assert!(gap.abs() < 0.06, "{k}: {gap}");
        }
    }
}
