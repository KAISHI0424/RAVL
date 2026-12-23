//! T447: roll due to yaw rate, `Cl_r` (per `r b/2V`, standard axes), of
//! untwisted rectangular and elliptic wings alone at AR 4, 8, 20, 50 and
//! α = 3° and 6°, against strip theory (`Cl_r/CL = 1/3` rectangular,
//! `1/4` elliptic) and the lifting-line form
//! [`lifting_line_roll_due_to_yaw_rate`] (the Kutta-Joukowski term of the
//! faster wing plus the circulation's response, damped by the downwash
//! like the roll damping).
//!
//! Findings:
//! - `Cl_r/CL`: rectangular 0.2237, 0.2498, 0.2830, 0.3064; elliptic
//!   0.2052, 0.2216, 0.2370, 0.2447. At AR 20 the rectangular wing is 15%
//!   below strip theory (the row's 10% fails: the downwash damps the
//!   circulation term as in `Clp`); the elliptic wing is 5% below.
//! - Against lifting line the lattice is 7.8%, 5.7%, 3.0%, 1.3% low
//!   (rectangular) and 6.2%, 3.3%, 1.1%, 0.3% low (elliptic), closing as
//!   the aspect ratio grows: the same excess of the lifting line as in the
//!   roll damping (T415).
//! - `Cl_r` is proportional to `CL` to 0.1% from α = 3° to 6° (not to
//!   1e-6 as the row asked: the stability axes turn with α).
//! - Mesh-converged: doubling the strips moves the ratio by 2e-4.

use std::path::Path;

use volar_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lifting_line_roll_due_to_yaw_rate;
use volar_theory::wings::EllipticWing;

/// `(CL, Cl_r)` at `deg` degrees.
fn roll_due_to_yaw_rate(text: &str, deg: f64) -> (f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let a = deg.to_radians();
    let op = OperatingPoint {
        alpha: a,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, a, -1.0);
    let refs = references(&f.header);
    let md = moment_derivatives(&s.totals, &vinfab(a, 0.0), &rates, a, -1.0, refs);
    (s.totals.loads.cl, md.cl.r)
}

/// Rectangular wing, chord 1, 24 strips per half (both halves solved).
fn rectangular(ar: f64) -> String {
    format!(
        "W\n0.0\n0 0 0.0\n{ar} 1.0 {ar}\n0.25 0.0 0.0\nSURFACE\nWing\n8 1.0 24 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 {} 0.0 1.0 0.0\n",
        ar / 2.0
    )
}

/// Elliptic wing, 48 strips per half, both halves solved (the generator
/// writes a symmetry plane, which drops the antisymmetric derivatives).
fn elliptic(ar: f64) -> String {
    let w = EllipticWing {
        aspect_ratio: ar,
        span: ar,
        intervals: 24,
        n_span: 2,
        ..EllipticWing::default()
    };
    let text = w.avl_text().unwrap();
    assert!(text.contains("\n1 0 0.0\n"));
    text.replacen("\n1 0 0.0\n", "\n0 0 0.0\n", 1).replacen(
        "SECTION",
        "YDUPLICATE\n0.0\nSECTION",
        1,
    )
}

#[test]
fn roll_due_to_yaw_rate_against_strip_and_lifting_line_theory() {
    let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
    // (AR, lattice / lifting line: rectangular, elliptic), measured.
    let cases = [
        (4.0, 0.9218, 0.9380),
        (8.0, 0.9426, 0.9668),
        (20.0, 0.9700, 0.9894),
        (50.0, 0.9866, 0.9972),
    ];
    let (mut last_r, mut last_e) = (0.0, 0.0);
    for (ar, want_r, want_e) in cases {
        let (cl3, clr3) = roll_due_to_yaw_rate(&rectangular(ar), 3.0);
        let (cl6, clr6) = roll_due_to_yaw_rate(&rectangular(ar), 6.0);
        let (ce, clre) = roll_due_to_yaw_rate(&elliptic(ar), 3.0);
        let (r3, r6, re) = (clr3 / cl3, clr6 / cl6, clre / ce);
        assert!(cl3 > 0.15 && ce > 0.15, "AR {ar}: no lift");
        assert!((r6 / r3 - 1.0).abs() < 1.5e-3, "AR {ar}: {r3} {r6}");
        // Below strip theory, closing on it with AR.
        assert!(r3 < 1.0 / 3.0 && r3 > last_r, "AR {ar}: {r3}");
        assert!(re < 0.25 && re > last_e, "AR {ar}: {re}");
        last_r = r3;
        last_e = re;
        if ar == 20.0 {
            // Against strip theory: rectangular 15% low, elliptic 5% low.
            assert!((r3 * 3.0 - 0.849).abs() < 3e-3, "{r3}");
            assert!((re * 4.0 - 0.948).abs() < 3e-3, "{re}");
        }
        let ll_r = lifting_line_roll_due_to_yaw_rate(|_| 1.0, ar, 60);
        let ll_e = lifting_line_roll_due_to_yaw_rate(ellipse, ar, 40);
        assert!((r3 / ll_r - want_r).abs() < 2e-3, "AR {ar}: {}", r3 / ll_r);
        assert!((re / ll_e - want_e).abs() < 2e-3, "AR {ar}: {}", re / ll_e);
    }
}
