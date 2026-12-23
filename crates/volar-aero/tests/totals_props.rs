//! T364: invariants of the totals (AERO's `CFTOT`, `CMTOT`, `CLTOT`,
//! `CDTOT`, `CYTOT` and the Trefftz plane's `CLFF`, `CDFF`, `CYFF`, `SPANEF`),
//! on vanilla and on generated wings:
//! - moving the geometry and `XYZREF` together changes nothing;
//! - scaling every length by k, with `Sref` k^2 and `Cref`, `Bref` k (and
//!   the rotation rates 1/k, so pb/2V, qc/2V, rb/2V stay) changes nothing;
//! - mirroring the flow (sideslip, roll and yaw rate to minus themselves)
//!   on a left-right symmetric case flips CY, Cl and Cn and leaves the rest.
//!
//! All to `TOL` of the case's largest coefficient. Moving the geometry
//! alone (a wrong moment arm) must change the pitching moment by far more.

use proptest::prelude::*;
use volar_aero::{OperatingPoint, Solution, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::runs_dir;

const TOL: f64 = 1e-12;

/// The compared numbers: CX, CY, CZ, Cl, Cm, Cn (body axes), CL, CD, CY
/// (stability axes), CLff, CDff, CYff, e.
fn totals(s: &Solution) -> [f64; 13] {
    let l = &s.totals.loads;
    let ff = s.far_field.value;
    [
        l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy, ff.cl, ff.cd, ff.cy,
        ff.spanef,
    ]
}

/// Which entries flip sign when the flow is mirrored left to right.
const MIRROR_FLIPS: [bool; 13] = [
    false, true, false, true, false, true, false, false, true, false, false, true, false,
];

fn run(avl: &AvlFile, p: &OperatingPoint) -> [f64; 13] {
    let mesh = Mesh::from_avl(avl, &runs_dir(), false).unwrap();
    let sol = solve(avl, &mesh, p, &vec![0.0; mesh.n_designs]).unwrap();
    totals(&sol)
}

/// The largest difference of `got` from `want` (after `flip`), as a part
/// of `want`'s largest entry but `e` (span efficiency is not a coefficient).
fn rel(got: &[f64; 13], want: &[f64; 13], flip: [bool; 13]) -> f64 {
    let peak = want[..12].iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mut err = 0.0f64;
    for (k, ((g, w), f)) in got.iter().zip(want).zip(flip).enumerate() {
        let w = if f { -w } else { *w };
        let scale = if k == 12 { w.abs().max(1.0) } else { peak };
        err = err.max((g - w).abs() / scale);
    }
    err
}

fn vanilla() -> AvlFile {
    let src = std::fs::read_to_string(runs_dir().join("vanilla.avl")).unwrap();
    parse_avl(&src).unwrap()
}

/// A tapered, swept, twisted wing mirrored about y = 0 (no airfoil, so
/// flat camber; the incidence carries the load).
#[allow(clippy::too_many_arguments)]
fn wing(
    span: f64,
    root: f64,
    tip: f64,
    sweep: f64,
    dihedral: f64,
    twist: f64,
    nc: usize,
    ns: usize,
) -> AvlFile {
    let sref = span * (root + tip);
    let src = format!(
        "Generated wing\n0.0\n0 0 0.0\n{sref} {cref} {bref}\n0.1 0.0 0.05\n0.0\n\
         SURFACE\nWing\n{nc} 1.0 {ns} 1.0\nYDUPLICATE\n0.0\nANGLE\n2.0\n\
         SECTION\n0 0 0 {root} 0\nSECTION\n{sweep} {span} {dihedral} {tip} {twist}\n",
        cref = 0.5 * (root + tip),
        bref = 2.0 * span,
    );
    parse_avl(&src).unwrap()
}

fn point(
    xyz_ref: [f64; 3],
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    b: f64,
    c: f64,
) -> OperatingPoint {
    OperatingPoint {
        alpha: alpha.to_radians(),
        beta: beta.to_radians(),
        // pb/2V, qc/2V, rb/2V to rad per unit length (V = 1).
        wrot: Vec3::new(2.0 * rates[0] / b, 2.0 * rates[1] / c, 2.0 * rates[2] / b),
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref,
        cdref: 0.0,
    }
}

/// Moves every surface (and its mirror plane) by `d`.
fn moved(avl: &AvlFile, d: [f64; 3]) -> AvlFile {
    let mut out = avl.clone();
    for s in &mut out.surfaces {
        for (t, dk) in s.translate.iter_mut().zip(d) {
            *t += dk;
        }
        if let Some(y) = &mut s.y_duplicate {
            *y += d[1];
        }
    }
    out
}

/// Scales every length by `k`.
fn scaled(avl: &AvlFile, k: f64) -> AvlFile {
    let mut out = avl.clone();
    let h = &mut out.header;
    h.sref *= k * k;
    h.cref *= k;
    h.bref *= k;
    for s in &mut out.surfaces {
        for (sc, t) in s.scale.iter_mut().zip(&mut s.translate) {
            *sc *= k;
            *t *= k;
        }
        if let Some(y) = &mut s.y_duplicate {
            *y *= k;
        }
    }
    out
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The same deflections as the file has controls (all zero).
fn with_controls(mut p: OperatingPoint, avl: &AvlFile) -> OperatingPoint {
    let mesh = Mesh::from_avl(avl, &runs_dir(), false).unwrap();
    p.delcon = vec![0.0; mesh.n_controls];
    p
}

fn shape() -> impl Strategy<Value = AvlFile> {
    prop_oneof![
        Just(vanilla()),
        (
            1.0..6.0f64,
            0.3..1.5f64,
            0.1..1.0f64,
            -0.5..1.5f64,
            -0.5..0.5f64,
            -4.0..2.0f64,
            1usize..5,
            2usize..9,
        )
            .prop_map(|(s, r, t, sw, d, tw, nc, ns)| wing(s, r, t, sw, d, tw, nc, ns)),
    ]
}

fn state() -> impl Strategy<Value = (f64, f64, [f64; 3])> {
    (
        -6.0..10.0f64,
        -8.0..8.0f64,
        [-0.1..0.1f64, -0.05..0.05f64, -0.1..0.1f64],
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn moving_geometry_and_reference_point_changes_nothing(
        avl in shape(),
        (alpha, beta, rates) in state(),
        d in [-5.0..5.0f64, -3.0..3.0f64, -2.0..2.0f64],
    ) {
        let h = &avl.header;
        let (b, c) = (h.bref, h.cref);
        let r0 = h.xyz_ref;
        let p0 = with_controls(point(r0, alpha, beta, rates, b, c), &avl);
        let base = run(&avl, &p0);
        let there = moved(&avl, d);
        let p1 = OperatingPoint { xyz_ref: add(r0, d), ..p0.clone() };
        let err = rel(&run(&there, &p1), &base, [false; 13]);
        prop_assert!(err <= TOL, "{err:e}");
        // A wrong moment arm: the geometry moved, the reference point not.
        let p2 = OperatingPoint { xyz_ref: r0, ..p0.clone() };
        let wrong = rel(&run(&there, &p2), &base, [false; 13]);
        if d.iter().any(|x| x.abs() > 0.1) && base[6].abs() > 0.01 {
            prop_assert!(wrong > 1e6 * TOL, "{wrong:e}");
        }
    }

    #[test]
    fn scaling_every_length_changes_no_coefficient(
        avl in shape(),
        (alpha, beta, rates) in state(),
        k in 0.05..20.0f64,
    ) {
        let h = &avl.header;
        let p0 = with_controls(point(h.xyz_ref, alpha, beta, rates, h.bref, h.cref), &avl);
        let base = run(&avl, &p0);
        let big = scaled(&avl, k);
        let hk = &big.header;
        let r = [h.xyz_ref[0] * k, h.xyz_ref[1] * k, h.xyz_ref[2] * k];
        let p1 = with_controls(point(r, alpha, beta, rates, hk.bref, hk.cref), &big);
        let err = rel(&run(&big, &p1), &base, [false; 13]);
        prop_assert!(err <= TOL, "{err:e}");
    }

    #[test]
    fn mirroring_the_flow_flips_the_lateral_coefficients(
        avl in shape(),
        (alpha, beta, rates) in state(),
    ) {
        let h = &avl.header;
        // The mirror of a left-right symmetric case: the reference point
        // on the plane of symmetry.
        let r = [h.xyz_ref[0], 0.0, h.xyz_ref[2]];
        let p0 = with_controls(point(r, alpha, beta, rates, h.bref, h.cref), &avl);
        let base = run(&avl, &p0);
        let mirrored = [-rates[0], rates[1], -rates[2]];
        let p1 = with_controls(point(r, alpha, -beta, mirrored, h.bref, h.cref), &avl);
        let err = rel(&run(&avl, &p1), &base, MIRROR_FLIPS);
        prop_assert!(err <= TOL, "{err:e}");
        // Not flipping them fails, when the flow is not already symmetric.
        if beta.abs() > 0.5 {
            let same = rel(&run(&avl, &p1), &base, [false; 13]);
            prop_assert!(same > 1e6 * TOL, "{same:e}");
        }
    }
}
