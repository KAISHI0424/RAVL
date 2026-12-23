//! T449: yaw damping, `Cn_r` (per `r b/2V`, standard axes), of the
//! untwisted rectangular and elliptic wings of T447 (AR 4, 8, 20, 50,
//! no profile drag) against the lifting-line form
//! [`lifting_line_yaw_damping`]: the yaw rate speeds up one wing, the
//! circulation follows as an antisymmetric twist `−α r̂ η`, and its
//! induced drag against the symmetric load yaws the wing; quadratic in
//! `CL` (elliptic: `−3 (AR + 2)/(8 π AR (AR + 4)) CL²`).
//!
//! Findings:
//! - `Cn_r/CL²` at α = 3°: rectangular −0.02439, −0.01601, −0.00909,
//!   −0.00489; elliptic −0.01897, −0.01125, −0.00522, −0.00224.
//! - Lattice over lifting line: rectangular 0.815, 0.841, 0.880, 0.909;
//!   elliptic 0.847, 0.905, 0.954, 0.972. The lattice damps less, and the
//!   gap closes slowly (slower than `1/AR`): the induced-drag cross term
//!   weighs the tip loads, where the lifting line is weakest. Converged
//!   in the mesh (0.1% from 24 to 96 strips) and in the lifting line's
//!   terms (60 to 240).
//! - The row's 10% at AR 20 holds for the elliptic wing (4.6%), not for
//!   the rectangular one (12%).
//! - `Cn_r/CL²` is the same at α = 3° and 6° to 0.3%.

use std::path::Path;

use volar_aero::{OperatingPoint, moment_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lifting_line_yaw_damping;
use volar_theory::wings::EllipticWing;

/// `(CL, Cn_r)` at `deg` degrees (no profile drag).
fn yaw_damping(text: &str, deg: f64) -> (f64, f64) {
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
    (s.totals.loads.cl, md.cn.r)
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
fn yaw_damping_against_lifting_line_theory() {
    let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
    // (AR, lattice / lifting line at 3°: rectangular, elliptic), measured.
    let cases = [
        (4.0, 0.8153, 0.8474),
        (8.0, 0.8405, 0.9045),
        (20.0, 0.8799, 0.9540),
        (50.0, 0.9093, 0.9720),
    ];
    let (mut last_r, mut last_e) = (0.0, 0.0);
    for (ar, want_r, want_e) in cases {
        let ll_r = lifting_line_yaw_damping(|_| 1.0, ar, 60);
        let ll_e = lifting_line_yaw_damping(ellipse, ar, 40);
        let (cl, cnr) = yaw_damping(&rectangular(ar), 3.0);
        let (ce, cnre) = yaw_damping(&elliptic(ar), 3.0);
        assert!(cl > 0.15 && ce > 0.15, "AR {ar}: no lift");
        let r = cnr / (cl * cl) / ll_r;
        let re = cnre / (ce * ce) / ll_e;
        assert!(
            (r - want_r).abs() < 3e-3 * want_r,
            "AR {ar}: rectangular {r}"
        );
        assert!(
            (re - want_e).abs() < 3e-3 * want_e,
            "AR {ar}: elliptic {re}"
        );
        // Damped less than the lifting line says, closing with AR.
        assert!(r < 1.0 && r > last_r && re < 1.0 && re > last_e, "AR {ar}");
        last_r = r;
        last_e = re;
        if ar == 20.0 {
            // Quadratic in CL: the same ratio at 6°.
            for (text, k) in [
                (rectangular(ar), cnr / (cl * cl)),
                (elliptic(ar), cnre / (ce * ce)),
            ] {
                let (c6, n6) = yaw_damping(&text, 6.0);
                assert!(
                    (n6 / (c6 * c6) / k - 1.0).abs() < 3e-3,
                    "AR {ar}: {k} {}",
                    n6 / (c6 * c6)
                );
            }
        }
    }
}
