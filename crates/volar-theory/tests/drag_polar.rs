//! T428: the induced-drag polar of flat and linearly washed-out
//! rectangular wings (AR 8), Trefftz-plane `CDff` and near-field `CDi`,
//! against `CL² / (π AR e)`.
//!
//! Findings (8 chordwise vortices, 20 strips per half wing):
//! - `CL` is exactly odd and `CDff / CL²` exactly even in α (bit for bit
//!   at ±5° and ±8°), but `CDff` is not exactly quadratic in `CL`: AVL
//!   keeps the wake along the body x axis, so `CDff / CL²` grows as
//!   `k0 (1 + 0.37 α²)`, about 0.0409 at 1° to 0.0414 at 10°. The row's
//!   "quadratic to 1e-12" does not hold; the α² law does.
//! - The near-field drag falls below the far-field one as α grows (equal
//!   to 4e-4 at 1°, the sign depending on the strip layout: 0.99995 with
//!   one section, 1.0004 with eleven; about 0.985 at 10°): the near field
//!   sees the body-fixed wake too.
//! - With 4° of linear washout the lattice's best span efficiency (0.994)
//!   comes at `CL` = 0.527, 4.1% above lifting-line theory's 0.506 (e 0.991).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lifting_line_load;

const AR: f64 = 8.0;

/// Rectangular wing of span 2, chord 2/AR, y-duplicated, with `wash`
/// degrees of linear washout (11 sections; tip at −wash).
fn wing(wash: f64) -> String {
    let c = 2.0 / AR;
    let s = 4.0 / AR;
    let mut t = format!(
        "T\n0.0\n0 0 0.0\n{s} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 20 -2.0\nYDUPLICATE\n0.0\n"
    );
    for k in 0..=10 {
        let eta = f64::from(k) / 10.0;
        t += &format!("SECTION\n0.0 {eta} 0.0 {c} {}\n", -wash * eta);
    }
    t
}

/// `(CL, CDff, near-field CDi)` at `deg` degrees.
fn run(text: &str, deg: f64) -> (f64, f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: deg.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.totals.loads.cl, s.far_field.value.cd, s.totals.loads.cd)
}

/// Golden-section search for the maximum of `f` on `[a, b]`.
fn argmax(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64, iters: usize) -> f64 {
    let g = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..iters {
        let (c, d) = (b - g * (b - a), a + g * (b - a));
        if f(c) > f(d) {
            b = d;
        } else {
            a = c;
        }
    }
    0.5 * (a + b)
}

#[test]
fn flat_wing_polar_is_even_and_grows_as_alpha_squared() {
    let flat = wing(0.0);
    for deg in [5.0, 8.0] {
        let (cp, dp, _) = run(&flat, deg);
        let (cm, dm, _) = run(&flat, -deg);
        assert_eq!(cp, -cm, "{deg}");
        assert_eq!(dp / (cp * cp), dm / (cm * cm), "{deg}");
    }
    let k = |deg: f64| {
        let (cl, cd, _) = run(&flat, deg);
        cd / (cl * cl)
    };
    let (k1, k4, k7, k10) = (k(1.0), k(4.0), k(7.0), k(10.0));
    // k = k0 (1 + c alpha²): the rises from 1 degree go as alpha² - 1.
    let shape = (k4 - k1) / (k10 - k1);
    assert!((shape / (15.0 / 99.0) - 1.0).abs() < 0.02, "{shape}");
    let shape7 = (k7 - k1) / (k10 - k1);
    assert!((shape7 / (48.0 / 99.0) - 1.0).abs() < 0.02, "{shape7}");
    let c = (k10 / k1 - 1.0) / (10f64.to_radians().powi(2) - 1f64.to_radians().powi(2));
    assert!((0.3..0.45).contains(&c), "{c}");
}

#[test]
fn near_field_drag_falls_below_far_field_with_alpha() {
    let flat = wing(0.0);
    let mut last = f64::INFINITY;
    for deg in [1.0, 4.0, 7.0, 10.0] {
        let (_, ff, near) = run(&flat, deg);
        let r = near / ff;
        assert!(r < last, "{deg}: {r}");
        if deg == 1.0 {
            assert!((r - 1.0).abs() < 1e-3, "{r}");
        }
        last = r;
    }
    assert!((0.98..0.99).contains(&last), "{last}");
}

#[test]
fn best_efficiency_of_a_washed_out_wing_against_lifting_line() {
    let wash = 4.0;
    let text = wing(wash);
    let e = |deg: f64| {
        let (cl, cd, _) = run(&text, deg);
        cl * cl / (PI * AR * cd)
    };
    let best_deg = argmax(e, 2.0, 14.0, 40);
    let (cl, _, _) = run(&text, best_deg);
    assert!(e(best_deg) > e(best_deg - 2.0) && e(best_deg) > e(best_deg + 2.0));
    // Lifting line: section angle alpha - wash |eta| (radians).
    let theta = wash.to_radians();
    let ll_e =
        |root: f64| lifting_line_load(|_| 1.0, AR, |eta: f64| root - theta * eta.abs(), 40).1;
    let root = argmax(ll_e, 0.0, 5.0 * theta, 100);
    let (ll_cl, ll_eff) = lifting_line_load(|_| 1.0, AR, |eta: f64| root - theta * eta.abs(), 40);
    assert!(
        (cl / ll_cl - 1.0).abs() < 0.05,
        "lattice CL {cl} vs lifting line {ll_cl}"
    );
    assert!(
        ll_eff > 0.99 && e(best_deg) > ll_eff,
        "{} vs {ll_eff}",
        e(best_deg)
    );
}
