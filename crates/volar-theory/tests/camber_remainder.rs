//! T493: the near-field lift remainder on a cambered AR 6 rectangle
//! (span 2, chord 1/3, NACA 2412 sections, 8 cosine chordwise vortices,
//! 24 half-span strips), α from −0.1 to 0.3 rad.
//!
//! Findings:
//! - The circulation is `A sin α + B cos α` exactly: with A and B fitted
//!   from the Trefftz CL at α = 0 and 0.2 (A = 4.2143, slightly above the
//!   flat wing's 4.2139 of T491; B = 0.1588), the Trefftz CL matches at
//!   every other α to 1e-15.
//! - The near-field remainder `CL − (A sin α + B cos α)` equals
//!   `−CD_near tan α` to 1e-11 at every α, as on the flat and swept wings
//!   (T491, T492): the induced force points along body x. At α = 0 the
//!   near-field CL equals B exactly although CD_near is 1.4e-3, because
//!   that force is then pure drag. Below the zero-lift angle (about
//!   −0.038 rad) the remainder turns positive.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const WING: &str = "W\n0.0\n1 0 0.0\n0.6667 0.3333 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
8 1.0 24 1.0\nSECTION\n0.0 0.0 0.0 0.3333333333333333 0.0\nNACA\n2412\n\
SECTION\n0.0 1.0 0.0 0.3333333333333333 0.0\nNACA\n2412\n";

/// `(CL_near, CD_near, CL_ff)` at `alpha` (radians).
fn loads(alpha: f64) -> (f64, f64, f64) {
    let f = parse_avl(WING).unwrap();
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
    (s.totals.loads.cl, s.totals.loads.cd, s.far_field.value.cl)
}

const ALPHAS: [f64; 7] = [-0.1, -0.05, 0.05, 0.1, 0.15, 0.25, 0.3];

/// `(A, B)` from the Trefftz CL at α = 0 and 0.2.
fn fit() -> (f64, f64) {
    let (_, _, b) = loads(0.0);
    let (_, _, c2) = loads(0.2);
    ((c2 - b * 0.2f64.cos()) / 0.2f64.sin(), b)
}

#[test]
fn trefftz_lift_has_the_two_term_form() {
    let (a, b) = fit();
    println!("A {a} B {b}");
    assert!(
        (4.2..4.23).contains(&a) && (0.15..0.17).contains(&b),
        "{a} {b}"
    );
    for alpha in ALPHAS {
        let (_, _, clff) = loads(alpha);
        let rel = clff / (a * alpha.sin() + b * alpha.cos()) - 1.0;
        assert!(rel.abs() < 1e-12, "alpha {alpha}: {rel}");
    }
}

#[test]
fn remainder_is_the_near_field_drag_tilted_by_alpha() {
    let (a, b) = fit();
    let (cl0, cd0, _) = loads(0.0);
    assert!((cl0 - b).abs() < 1e-14 && cd0 > 1e-3, "{cl0} {b} {cd0}");
    for alpha in ALPHAS {
        let (cl, cd, _) = loads(alpha);
        let r = cl - (a * alpha.sin() + b * alpha.cos());
        let rel = r / (-cd * alpha.tan()) - 1.0;
        println!("alpha {alpha}: remainder {r:.4e} vs -CD tan: {rel:.2e}");
        assert!(rel.abs() < 1e-10, "alpha {alpha}: {rel}");
        assert_eq!(r < 0.0, alpha > 0.0, "alpha {alpha}: sign of {r}");
    }
}
