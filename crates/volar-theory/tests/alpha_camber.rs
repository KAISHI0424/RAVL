//! T490: angle of attack and camber together. The T489 NACA 2412 and
//! 4412 sections (side-wall tunnel, 4 cosine chordwise vortices). With
//! tilted normals the tangency is linear in the free stream, so the
//! circulation is exactly `(A sin α + B cos α)/2` and the free-stream part
//! of the Kutta-Joukowski force gives `cl = A sin α + B cos α`. AVL's force
//! also uses the induced velocity at each bound vortex; that part is
//! quadratic in the circulation.
//!
//! Findings (A, B from α = 0 and 0.1 rad at each N; residuals at α
//! −0.2, −0.1 and 0.2):
//! - The residual of `A sin α + B cos α` is the force's induced part and
//!   falls as `1/N` (1.4e-3, 7.0e-4, 3.5e-4, 1.8e-4 at α 0.2, N 8 to 64,
//!   for 2412): in the 2D limit the bound vortices of a flat lattice
//!   induce no streamwise velocity on each other. [`tunnel_limit`] over
//!   N 4 to 64 puts it at zero within 1e-7 for every angle and camber.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::tunnel_limit;

/// The T460 plate (chord 1, `IYsym = 1` plane to a wall at y = 1, `n`
/// image pairs to y = 1 + 2n, 1 strip per unit span, `nc` cosine chordwise
/// vortices) with `naca` camber ("" for flat); the `Test` cl at `alpha`.
fn loads(naca: &str, n: u32, nc: u32, alpha: f64) -> (f64, f64) {
    let camber = if naca.is_empty() {
        String::new()
    } else {
        format!("NACA\n{naca}\n")
    };
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\n{camber}");
    let s = format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}SURFACE\nImages\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
        sec(0.0, 1),
        sec(1.0, 1),
        sec(1.0, 2 * n),
        sec(1.0 + 2.0 * f64::from(n), 2 * n)
    );
    let f = parse_avl(&s).unwrap();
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
    (s.surfaces[0].cl, s.surfaces[0].cm.y)
}

const ANGLES: [f64; 3] = [-0.2, -0.1, 0.2];

/// `cl(α) − (A sin α + B cos α)` at [`ANGLES`], with A and B from α = 0
/// and 0.1 rad at the same N.
fn residuals(naca: &str, n: u32) -> [f64; 3] {
    let c = |a: f64| loads(naca, n, 4, a).0;
    let b = c(0.0);
    let a = (c(0.1) - b * 0.1f64.cos()) / 0.1f64.sin();
    ANGLES.map(|alpha| c(alpha) - (a * alpha.sin() + b * alpha.cos()))
}

#[test]
fn naca_2412_combines_as_sine_and_cosine() {
    check("2412");
}

#[test]
fn naca_4412_combines_as_sine_and_cosine() {
    check("4412");
}

/// The residuals fall as 1/N and their N limit is zero.
fn check(naca: &str) {
    let rows: Vec<(u32, [f64; 3])> = [4u32, 8, 16, 32, 64]
        .iter()
        .map(|&n| (n, residuals(naca, n)))
        .collect();
    for (k, alpha) in ANGLES.iter().enumerate() {
        let pts: Vec<(u32, f64)> = rows.iter().map(|(n, r)| (*n, r[k])).collect();
        let (l, r) = tunnel_limit(&pts);
        println!("{naca} alpha {alpha}: residuals {pts:?}, limit {l:.1e} (fit residual {r:.1e})");
        for w in pts[1..].windows(2) {
            let q = w[0].1 / w[1].1;
            assert!(q > 1.8 && q < 2.2, "{naca} {alpha}: {q}");
        }
        assert!(l.abs() < 1e-7, "{naca} {alpha}: {l}");
    }
}
