//! T448: yaw due to roll rate, `Cn_p` (per `p b/2V`, standard axes), of
//! the untwisted rectangular and elliptic wings of T447 (AR 4, 8, 20, 50,
//! α = 3° and 6°) against strip theory (`Cn_p = −CL/8` elliptic) and the
//! lifting-line form [`lifting_line_yaw_due_to_roll_rate`]: the tilt of
//! the symmetric load by the rotation's upwash, less the induced drag of
//! the rolling wing's antisymmetric load (elliptic:
//! `−1/8 + 3/(4 (AR + 4))`, i.e. `−1/8 − 3 Clp/(π AR)` with the
//! lifting-line `Clp`).
//!
//! Findings:
//! - `Cn_p/CL` at α = 3°: rectangular −0.0429, −0.0639, −0.0980,
//!   −0.1270; elliptic −0.0488, −0.0688, −0.0950, −0.1114. Strip theory's
//!   −1/8 holds only as AR grows (elliptic AR 20: 24% smaller).
//! - Against lifting line: rectangular 2.63, 1.26, 1.046, 1.010; elliptic
//!   1.56, 1.10, 1.013, 1.003. At low AR the two terms nearly cancel, so
//!   the lifting line's `Clp` excess (about 0.8/AR, T415) is magnified.
//! - With the lattice's own `Clp` in the elliptic form,
//!   `−1/8 − 3 Clp/(π AR)` is within 0.7% of the lattice at every AR
//!   (α = 3°, and 6° at AR 20): the whole gap is the roll damping's.
//! - The row's 10% at AR 20 holds (rectangular 4.6%, elliptic 1.3%).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lifting_line_yaw_due_to_roll_rate;
use volar_theory::wings::EllipticWing;

/// `(CL, Cn_p, Cl_p)` at `deg` degrees.
fn yaw_due_to_roll_rate(text: &str, deg: f64) -> (f64, f64, f64) {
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
    (s.totals.loads.cl, md.cn.p, md.cl.p)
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
fn yaw_due_to_roll_rate_against_strip_and_lifting_line_theory() {
    let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
    // (AR, lattice / lifting line at 3°: rectangular, elliptic), measured.
    let cases = [
        (4.0, 2.6271, 1.5607),
        (8.0, 1.2626, 1.1009),
        (20.0, 1.0458, 1.0129),
        (50.0, 1.0101, 1.0027),
    ];
    for (ar, want_r, want_e) in cases {
        let ll_r = lifting_line_yaw_due_to_roll_rate(|_| 1.0, ar, 60);
        let ll_e = lifting_line_yaw_due_to_roll_rate(ellipse, ar, 40);
        let (cl, cnp, _) = yaw_due_to_roll_rate(&rectangular(ar), 3.0);
        assert!(cl > 0.15, "AR {ar}: no lift");
        let r = cnp / cl / ll_r;
        assert!(
            (r - want_r).abs() < 2e-3 * want_r,
            "AR {ar}: rectangular {r}"
        );
        let angles: &[f64] = if ar == 20.0 { &[3.0, 6.0] } else { &[3.0] };
        for &deg in angles {
            let (ce, cnpe, clpe) = yaw_due_to_roll_rate(&elliptic(ar), deg);
            let re = cnpe / ce / ll_e;
            if deg == 3.0 {
                assert!(
                    (re - want_e).abs() < 2e-3 * want_e,
                    "AR {ar}: elliptic {re}"
                );
                // Strip theory −1/8 is approached from above.
                assert!(cnpe / ce > -0.125, "AR {ar}: {}", cnpe / ce);
            }
            // The elliptic form with the lattice's own roll damping.
            let hybrid = -0.125 - 3.0 * clpe / (PI * ar);
            assert!(
                (cnpe / ce / hybrid - 1.0).abs() < 7e-3,
                "AR {ar} {deg}: {} against {hybrid}",
                cnpe / ce
            );
        }
    }
}
