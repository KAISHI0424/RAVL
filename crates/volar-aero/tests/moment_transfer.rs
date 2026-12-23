//! T700: moving the moment reference point, in all three directions.
//!
//! Without rotation the flow does not know the reference point, so the
//! force stays and the moment about a point moved by `d` is the old one
//! minus `d x F`. In AVL the `F` of that cross product is the force of
//! the lattice and the bodies: the baseline drag `CDREF` (the run case's
//! `CDo`) is added to the force only, as if it always acted at the
//! reference point (T372). Roll and yaw are over `Bref`, pitch over
//! `Cref`.

mod common;

use common::{load_case, printed_point};
use proptest::prelude::*;
use std::sync::OnceLock;
use volar_aero::{OperatingPoint, References, Solution, references, solve, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;
use volar_testdata::{SOLVER_CASES, reference_case};

/// The limit, as a part of the largest moment coefficient about either
/// point.
const TOL: f64 = 1e-12;

fn run(case: &Case, mesh: &Mesh, p: &OperatingPoint) -> Solution {
    solve(&case.avl, mesh, p, &vec![0.0; mesh.n_designs]).unwrap()
}

fn arr(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// The baseline drag's force coefficient `CDREF*V*|V|`.
fn baseline_force(p: &OperatingPoint) -> [f64; 3] {
    let v = arr(vinfab(p.alpha, p.beta).v);
    let vmag = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| p.cdref * x * vmag)
}

/// The moment coefficients about a point moved by `d`, from those about
/// the first point and the force coefficient `f` that has a moment.
fn transferred(cm: [f64; 3], f: [f64; 3], d: [f64; 3], refs: References) -> [f64; 3] {
    let cross = [
        d[1] * f[2] - d[2] * f[1],
        d[2] * f[0] - d[0] * f[2],
        d[0] * f[1] - d[1] * f[0],
    ];
    [
        cm[0] - cross[0] / refs.bref,
        cm[1] - cross[1] / refs.cref,
        cm[2] - cross[2] / refs.bref,
    ]
}

fn peak(v: &[f64]) -> f64 {
    v.iter().fold(0.0f64, |a, x| a.max(x.abs()))
}

/// The errors of one move: (force, moment by AVL's rule, moment with the
/// whole force), the force as a part of its size, the moments as a part
/// of the largest moment about either point (a flat wing at zero angle
/// of attack has neither: its differences must be exactly zero).
/// `strict` also asks that lift, drag and side force stay.
fn check(case: &Case, mesh: &Mesh, p: &OperatingPoint, d: [f64; 3], strict: bool) -> [f64; 3] {
    let refs = references(&case.avl.header);
    let here = run(case, mesh, p);
    let mut q = p.clone();
    for (x, dx) in q.xyz_ref.iter_mut().zip(d) {
        *x += dx;
    }
    let there = run(case, mesh, &q);
    let (f0, f1) = (arr(here.totals.loads.cf), arr(there.totals.loads.cf));
    let (m0, m1) = (arr(here.totals.loads.cm), arr(there.totals.loads.cm));
    let f_size = peak(&f0).max(f64::MIN_POSITIVE);
    let force_err = (0..3).map(|l| (f1[l] - f0[l]).abs()).fold(0.0, f64::max) / f_size;
    let base = baseline_force(p);
    let with_moment: [f64; 3] = std::array::from_fn(|l| f0[l] - base[l]);
    let size = peak(&m0).max(peak(&m1)).max(f64::MIN_POSITIVE);
    let moment_err = |f: [f64; 3]| {
        let want = transferred(m0, f, d, refs);
        (0..3).map(|l| (m1[l] - want[l]).abs()).fold(0.0, f64::max) / size
    };
    if strict {
        let (a, b) = (&here.totals.loads, &there.totals.loads);
        for (x, y) in [(a.cl, b.cl), (a.cd, b.cd), (a.cy, b.cy)] {
            assert!((x - y).abs() <= 1e-13 * f_size, "{x:e} vs {y:e}");
        }
    }
    [force_err, moment_err(with_moment), moment_err(f0)]
}

/// Three moves, in chords and spans: along x, across y and z, and all
/// three at once.
const MOVES: [[f64; 3]; 3] = [[0.3, 0.0, 0.0], [0.0, 0.2, -0.4], [-1.1, 0.35, 0.7]];

#[test]
fn the_six_solver_samples_at_three_moves() {
    let mut worst = [0.0f64; 2];
    let mut with_baseline_drag = Vec::new();
    for name in SOLVER_CASES {
        let (case, mesh) = load_case(name);
        let st = &reference_case(name).unwrap().stability[0];
        let p = printed_point(&case, st, 0, name);
        let w = p.wrot;
        assert!(w.x.abs().max(w.y.abs()).max(w.z.abs()) < 1e-12, "{name}");
        let refs = references(&case.avl.header);
        for m in MOVES {
            let d = [m[0] * refs.cref, m[1] * refs.bref, m[2] * refs.cref];
            let [force, moment, whole] = check(&case, &mesh, &p, d, true);
            assert!(force <= 1e-13, "{name} {m:?}: force {force:e}");
            assert!(moment <= TOL, "{name} {m:?}: moment {moment:e}");
            worst = [worst[0].max(force), worst[1].max(moment)];
            // With the baseline drag in the cross product the identity is
            // missed, by the moment of that drag about the first point.
            if p.cdref == 0.0 {
                assert!(whole <= TOL, "{name} {m:?}");
            } else {
                assert!(whole > 1e-6, "{name} {m:?}: {whole:e}");
            }
        }
        if p.cdref != 0.0 {
            with_baseline_drag.push(name);
        }
    }
    eprintln!(
        "force moved by {:e}, moment off the identity by {:e}",
        worst[0], worst[1]
    );
    assert_eq!(with_baseline_drag, ["plane", "bd", "supra"]);
}

/// With a rotation rate the identity does not hold: the aircraft turns
/// about the reference point, so moving it changes the flow.
#[test]
fn with_a_rotation_the_flow_changes_with_the_reference_point() {
    let (case, mesh) = load_case("vanilla");
    let st = &reference_case("vanilla").unwrap().stability[0];
    let mut p = printed_point(&case, st, 0, "vanilla");
    let refs = references(&case.avl.header);
    p.wrot = Vec3::new(0.0, 0.05 * 2.0 / refs.cref, 0.0);
    let [force, moment, _] = check(&case, &mesh, &p, [0.3 * refs.cref, 0.0, 0.0], false);
    assert!(force > 1e-3 && moment > 1e-3, "{force:e} {moment:e}");
}

fn vanilla() -> &'static (Case, Mesh) {
    static CASE: OnceLock<(Case, Mesh)> = OnceLock::new();
    CASE.get_or_init(|| load_case("vanilla"))
}

fn bd() -> &'static (Case, Mesh) {
    static CASE: OnceLock<(Case, Mesh)> = OnceLock::new();
    CASE.get_or_init(|| load_case("bd"))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// Any state without rotation, any move, with and without a baseline
    /// drag; vanilla, and bd for its bodies.
    #[test]
    fn any_move_without_rotation(
        alpha in -12.0f64..12.0,
        beta in -12.0f64..12.0,
        deflections in prop::array::uniform4(-10.0f64..10.0),
        cdref in prop_oneof![Just(0.0), 0.001f64..0.05],
        d in prop::array::uniform3(-2.0f64..2.0),
        with_bodies in any::<bool>(),
    ) {
        let (case, mesh) = if with_bodies { bd() } else { vanilla() };
        let h = &case.avl.header;
        let refs = references(h);
        let dtr = std::f64::consts::PI / 180.0;
        let p = OperatingPoint {
            alpha: alpha * dtr,
            beta: beta * dtr,
            wrot: Vec3::ZERO,
            delcon: deflections[..mesh.n_controls].to_vec(),
            mach: h.mach,
            xyz_ref: h.xyz_ref,
            cdref,
        };
        let d = [d[0] * refs.cref, d[1] * refs.bref, d[2] * refs.cref];
        let [force, moment, whole] = check(case, mesh, &p, d, true);
        prop_assert!(force <= 1e-13, "force {force:e}");
        prop_assert!(moment <= TOL, "moment {moment:e}");
        if cdref == 0.0 {
            prop_assert!(whole <= TOL);
        }
    }
}
