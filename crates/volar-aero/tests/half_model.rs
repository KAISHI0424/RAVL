//! T365: a half model. A wing given as its right half with `IYSYM = 1`
//! (the y = 0 plane a symmetry plane) and the same half with `YDUPLICATE
//! 0.0` (its mirror built as a second surface, `IYSYM = 0`) are the same
//! airplane in symmetric flight: CL, CD, Cm, the body-axis forces and the
//! Trefftz-plane numbers agree to `TOL` of the largest, and the half
//! model's CY, Cl and Cn are zero.
//!
//! Checked on the samples AVL itself runs with `IYSYM = 1` and a load
//! (circle and square at alpha 5.7 deg: their FT outputs pin the half
//! model with AVL's own numbers; ellip, ellip2, ellipg and gap run at zero
//! incidence and carry none) and on generated wings.

mod common;

use common::{N_STATE, ft_values, load_case, printed};
use proptest::prelude::*;
use volar_aero::{AxisOptions, OperatingPoint, Solution, operating_point, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::{reference_case, runs_dir};

const TOL: f64 = 1e-12;

/// The symmetric numbers: CX, CZ, Cm (body), CL, CD (stability), CLff,
/// CDff, e; and the antisymmetric ones: CY, Cl, Cn, CYff.
fn split(s: &Solution) -> ([f64; 8], [f64; 4]) {
    let l = &s.totals.loads;
    let ff = s.far_field.value;
    (
        [l.cf.x, l.cf.z, l.cm.y, l.cl, l.cd, ff.cl, ff.cd, ff.spanef],
        [l.cf.y, l.cm.x, l.cm.z, ff.cy],
    )
}

fn solve_on(avl: &AvlFile, p: &OperatingPoint) -> Solution {
    let mesh = Mesh::from_avl(avl, &runs_dir(), false).unwrap();
    let mut p = p.clone();
    p.delcon = vec![0.0; mesh.n_controls];
    solve(avl, &mesh, &p, &vec![0.0; mesh.n_designs]).unwrap()
}

/// The full model of a half model: `IYSYM` 0 and every surface mirrored
/// about y = 0.
fn full(half: &AvlFile) -> AvlFile {
    let mut out = half.clone();
    assert_eq!(out.header.iysym, 1);
    assert!(out.bodies.is_empty());
    out.header.iysym = 0;
    for s in &mut out.surfaces {
        assert_eq!(s.y_duplicate, None, "{}", s.name);
        s.y_duplicate = Some(0.0);
    }
    out
}

/// (symmetric error over the largest, largest antisymmetric number of the
/// half model over the largest symmetric one).
fn compare(half: &AvlFile, p: &OperatingPoint) -> (f64, f64) {
    let (hs, ha) = split(&solve_on(half, p));
    let (fs, _) = split(&solve_on(&full(half), p));
    let peak = fs[..7].iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mut err = 0.0f64;
    for (k, (h, f)) in hs.iter().zip(&fs).enumerate() {
        let scale = if k == 7 { f.abs().max(1.0) } else { peak };
        err = err.max((h - f).abs() / scale);
    }
    let anti = ha.iter().fold(0.0f64, |m, v| m.max(v.abs())) / peak;
    (err, anti)
}

#[test]
fn avls_half_model_samples_equal_their_full_models() {
    for name in ["circle", "square"] {
        let (case, mesh) = load_case(name);
        let p = operating_point(
            &case.run,
            &case.avl.header,
            mesh.n_controls,
            0,
            AxisOptions::default(),
        )
        .unwrap();
        // The half model is AVL's: its FT output to 1e-12.
        let sol = solve(&case.avl, &mesh, &p, &vec![0.0; mesh.n_designs]).unwrap();
        let want = printed(&reference_case(name).unwrap().forces[0], name);
        let got = ft_values(&case, &p, &sol);
        let peak = want[N_STATE..].iter().fold(0.0f64, |m, v| m.max(v.abs()));
        for (g, w) in got[N_STATE..].iter().zip(&want[N_STATE..]) {
            assert!(
                (g - w).abs() <= TOL * peak.max(1.0),
                "{name}: {g:e} vs {w:e}"
            );
        }
        let (err, anti) = compare(&case.avl, &p);
        eprintln!("{name}: {err:e}, antisymmetric {anti:e}");
        assert!(err <= TOL, "{name}: {err:e}");
        assert!(anti <= TOL, "{name}: {anti:e}");
        // Leaving the image out (IYSYM 0, no mirror) is not the same.
        let mut lone = case.avl.clone();
        lone.header.iysym = 0;
        let (ls, _) = split(&solve_on(&lone, &p));
        let (fs, _) = split(&solve_on(&full(&case.avl), &p));
        if fs[3].abs() > 1e-3 {
            assert!((ls[3] - fs[3]).abs() > 1e-6 * fs[3].abs(), "{name}");
        }
    }
}

/// A tapered, swept, twisted right half-wing with `IYSYM = 1`.
fn half_wing(
    span: f64,
    root: f64,
    tip: f64,
    sweep: f64,
    dihedral: f64,
    twist: f64,
    ns: usize,
) -> AvlFile {
    let src = format!(
        "Half wing\n0.0\n1 0 0.0\n{sref} {cref} {bref}\n0.2 0.0 0.0\n0.0\n\
         SURFACE\nWing\n4 1.0 {ns} 1.0\nANGLE\n3.0\n\
         SECTION\n0 0 0 {root} 0\nSECTION\n{sweep} {span} {dihedral} {tip} {twist}\n",
        sref = span * (root + tip),
        cref = 0.5 * (root + tip),
        bref = 2.0 * span,
    );
    parse_avl(&src).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn a_generated_half_wing_equals_its_full_wing(
        span in 1.0..6.0f64,
        root in 0.3..1.5f64,
        tip in 0.1..1.0f64,
        sweep in -0.5..1.5f64,
        dihedral in -0.5..0.5f64,
        twist in -4.0..2.0f64,
        ns in 2usize..10,
        alpha in -6.0..10.0f64,
        q in -0.05..0.05f64,
    ) {
        let half = half_wing(span, root, tip, sweep, dihedral, twist, ns);
        let p = OperatingPoint {
            alpha: alpha.to_radians(),
            beta: 0.0,
            wrot: Vec3::new(0.0, 2.0 * q / half.header.cref, 0.0),
            delcon: Vec::new(),
            mach: 0.0,
            xyz_ref: half.header.xyz_ref,
            cdref: 0.0,
        };
        let (err, anti) = compare(&half, &p);
        prop_assert!(err <= TOL, "{err:e}");
        prop_assert!(anti <= TOL, "{anti:e}");
    }
}
