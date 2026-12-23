//! T427: washout for minimum induced drag. Lifting-line theory gives the
//! twist that makes any planform's lift elliptic at a design `CL`
//! ([`elliptic_load_twist`]); the lattice is run with that twist (section
//! `AINC`) and its Trefftz-plane span efficiency compared with the
//! untwisted wing's and with 1. The optimal `CL` of linear washout is also
//! checked to be linear in the washout.
//!
//! Findings (8 chordwise vortices, 20 to 80 strips per half wing):
//! - With the lifting-line twist for `CL` = 0.4 the lattice's e rises from
//!   0.984 to 0.997 (AR 6 rectangle), 0.960 to 0.998 (AR 10 rectangle) and
//!   0.996 to 0.999 (AR 8, taper 0.4), and stays there as sections and
//!   strips double. Its `CL` is 0.375 to 0.387, below the design 0.4 by
//!   the lattice's lower lift slope (T426).
//! - The Trefftz e is sensitive to the strip layout: the same untwisted AR 6
//!   rectangle cut into uniform strips between sections bunched at the tip
//!   gives e = 1.010 instead of 0.984. Compare e only on like meshes.
//! - For linear washout `α = α_root − θ |η|`, e depends only on
//!   `α_root / θ`, so the best `CL` is exactly proportional to `θ`.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{elliptic_load_twist, lifting_line_load};

/// Trapezoidal wing of span 2 (straight quarter-chord line, y-duplicated)
/// with `nsec + 1` sections at `η = sin(kπ/2 nsec)` carrying the
/// lifting-line elliptic-load twist for `cl` (or none), with strips laid
/// out as `layout` says.
fn wing(ar: f64, taper: f64, cl: Option<f64>, nsec: usize, layout: Layout) -> String {
    let s = 4.0 / ar;
    let cr = s / (1.0 + taper);
    let ch = |e: f64| 1.0 - (1.0 - taper) * e;
    let surface = match layout {
        Layout::Surface(ns) => format!("8 1.0 {ns} -2.0"),
        Layout::PerInterval(_) => "8 1.0".to_string(),
    };
    let mut t = format!(
        "T\n0.0\n0 0 0.0\n{s} {} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n{surface}\nYDUPLICATE\n0.0\n",
        s / 2.0
    );
    for k in 0..=nsec {
        let eta = (k as f64 * PI / (2.0 * nsec as f64)).sin();
        let c = cr * ch(eta);
        let x = (cr - c) / 4.0;
        let ainc = cl.map_or(0.0, |cl| elliptic_load_twist(ch, ar, cl, eta).to_degrees());
        t += &match layout {
            Layout::Surface(_) => format!("SECTION\n{x} {eta} 0.0 {c} {ainc}\n"),
            Layout::PerInterval(n) => format!("SECTION\n{x} {eta} 0.0 {c} {ainc} {n} 0.0\n"),
        };
    }
    t
}

#[derive(Clone, Copy)]
enum Layout {
    /// The surface's `Nspan` strips, minus-sine spacing.
    Surface(u32),
    /// `n` uniform strips in each section interval.
    PerInterval(u32),
}

/// `(CL, e)` at angle of attack `alpha`.
fn run(text: &str, alpha: f64) -> (f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.totals.loads.cl, s.far_field.value.spanef)
}

#[test]
fn lifting_line_washout_makes_the_lattice_nearly_elliptic() {
    for (ar, taper, plain) in [(6.0, 1.0, 0.984), (10.0, 1.0, 0.960), (8.0, 0.4, 0.996)] {
        let (_, e0) = run(&wing(ar, taper, None, 1, Layout::Surface(20)), 0.05);
        assert!(
            (e0 - plain).abs() < 1e-3,
            "AR {ar} taper {taper}: untwisted {e0}"
        );
        let mut es = vec![];
        for (nsec, ns) in [(10, 20), (20, 40), (20, 80)] {
            let (cl, e) = run(&wing(ar, taper, Some(0.4), nsec, Layout::Surface(ns)), 0.0);
            assert!(e > e0 && (e - 1.0).abs() < 0.004, "AR {ar}: {e} vs {e0}");
            assert!((0.37..0.4).contains(&cl), "AR {ar}: CL {cl}");
            es.push(e);
        }
        assert!((es[2] - es[1]).abs() < 2e-4, "AR {ar}: {es:?}");
    }
}

#[test]
fn trefftz_efficiency_depends_on_the_strip_layout() {
    let (_, plain) = run(&wing(6.0, 1.0, None, 1, Layout::Surface(20)), 0.05);
    let (_, bunched) = run(&wing(6.0, 1.0, None, 10, Layout::PerInterval(2)), 0.05);
    assert!(bunched - plain > 0.02, "{bunched} vs {plain}");
    assert!(bunched > 1.0, "{bunched}");
}

#[test]
fn best_lift_of_linear_washout_is_proportional_to_washout() {
    let ar = 8.0;
    let rect = |_: f64| 1.0;
    // e as a function of root angle for washout theta (radians).
    let e_at = |root: f64, theta: f64| {
        lifting_line_load(rect, ar, |eta: f64| root - theta * eta.abs(), 40).1
    };
    // Golden-section search for the root angle that maximises e.
    let best = |theta: f64| -> (f64, f64) {
        let (mut a, mut b) = (0.0, 3.0 * theta);
        let g = (5f64.sqrt() - 1.0) / 2.0;
        for _ in 0..200 {
            let (c, d) = (b - g * (b - a), a + g * (b - a));
            if e_at(c, theta) > e_at(d, theta) {
                b = d;
            } else {
                a = c;
            }
        }
        let root = 0.5 * (a + b);
        let (cl, e) = lifting_line_load(rect, ar, |eta: f64| root - theta * eta.abs(), 40);
        assert!(e > lifting_line_load(rect, ar, |_| root, 40).1);
        (cl, root / theta)
    };
    let (cl1, r1) = best(0.02);
    let (cl2, r2) = best(0.04);
    assert!((r2 / r1 - 1.0).abs() < 1e-6, "{r1} vs {r2}");
    assert!((cl2 / cl1 - 2.0).abs() < 2e-6, "{cl1} vs {cl2}");
}
