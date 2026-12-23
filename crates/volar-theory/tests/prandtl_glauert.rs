//! T149: compressibility in the lift slope (theory plan S-checks, wave 2).
//!
//! AVL corrects for Mach number with the Prandtl-Glauert rule: it computes
//! the incompressible flow about the wing stretched by 1/β in x
//! (β = sqrt(1 − M²)). Three checks, from exact to approximate:
//!
//! 1. **Göthert identity (exact).** The lift slope at Mach M equals the
//!    incompressible lift slope of the same wing with every x stretched by
//!    1/β (same Sref). This is exactly what AVL's Prandtl-Glauert
//!    transformation says, so it holds to round-off for any planform:
//!    rectangular, tapered and swept, elliptic.
//! 2. **Rectangular wing (task's check).** `CLα(M) / CLα(0)` against
//!    Helmbold's lift slope with β ([`helmbold_lift_slope`]): within 1% at
//!    Mach 0.2, 0.4, 0.6 and 0.7 for aspect ratios 10 and 20.
//! 3. **Elliptic wing.** Against lifting-line theory
//!    ([`elliptic_lift_slope`]), which is a high-aspect-ratio limit: within
//!    1% at AR 20 and 40, and the gap shrinks as AR grows (at AR 6 and
//!    M 0.7 it is 3.4%: lifting-line theory ignores the chordwise loading
//!    that a vortex lattice resolves).
//!
//! `CLα` is the central difference of CL at α = ±0.5°. CL from AVL's
//! lattice is odd in α for a flat, symmetric wing, so the difference has
//! no even-order error, and its odd error (from the sin/cos of α in the
//! freestream and force axes) is below 1e-5 at 0.5°.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_theory::analytic::{elliptic_lift_slope, helmbold_lift_slope};
use volar_theory::wings::EllipticWing;

/// A flat trapezoidal half wing (y symmetry) of span b = 2: root chord
/// `cr`, tip chord `ct`, tip leading edge moved aft by `sweep`, and every x
/// (leading edges and chords) multiplied by `xs`. The header keeps the
/// unstretched reference values.
fn trapezoid(cr: f64, ct: f64, sweep: f64, xs: f64, n_span: u32) -> String {
    let b = 2.0;
    let s = 0.5 * b * (cr + ct);
    format!(
        "Trapezoid\n0.0\n1 0 0.0\n{s} {} {b}\n0.0 0.0 0.0\nSURFACE\nWing\n\
         8 1.0 {n_span} 1.0\nSECTION\n0.0 0.0 0.0 {} 0.0\nSECTION\n{} 1.0 0.0 {} 0.0\n",
        s / b,
        cr * xs,
        sweep * xs,
        ct * xs,
    )
}

/// A rectangular wing of aspect ratio `ar` (b = 2), stretched by `xs`.
fn rectangle(ar: f64, xs: f64) -> String {
    let c = 2.0 / ar;
    trapezoid(c, c, 0.0, xs, 30)
}

fn file(text: &str) -> AvlFile {
    parse_avl(text).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

fn cl(file: &AvlFile, alpha: f64, mach: f64) -> f64 {
    let mesh = Mesh::from_avl(file, Path::new("."), false).unwrap();
    let p = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach,
        xyz_ref: file.header.xyz_ref,
        cdref: 0.0,
    };
    solve(file, &mesh, &p, &vec![0.0; mesh.n_designs])
        .unwrap()
        .totals
        .loads
        .cl
}

/// Lift slope per radian, central difference at ±0.5°.
fn cla(file: &AvlFile, mach: f64) -> f64 {
    let a = 0.5f64.to_radians();
    let (up, down) = (cl(file, a, mach), cl(file, -a, mach));
    // Flat symmetric wing: CL is odd in alpha.
    assert!(
        (up + down).abs() <= 1e-14 * up.abs(),
        "CL not odd: {up} {down}"
    );
    (up - down) / (2.0 * a)
}

const MACHS: [f64; 4] = [0.2, 0.4, 0.6, 0.7];

fn beta(m: f64) -> f64 {
    (1.0 - m * m).sqrt()
}

/// Check 1: the Prandtl-Glauert transformation, exactly.
#[test]
fn lift_slope_at_mach_equals_the_stretched_wing_at_mach_zero() {
    let wings: Vec<Box<dyn Fn(f64) -> String>> = vec![
        Box::new(|xs| rectangle(4.0, xs)),
        Box::new(|xs| rectangle(20.0, xs)),
        Box::new(|xs| trapezoid(0.6, 0.2, 0.7, xs, 20)),
        Box::new(|xs| trapezoid(0.3, 0.45, -0.4, xs, 12)),
        Box::new(|xs| {
            // The elliptic wing with every x stretched.
            let w = EllipticWing {
                aspect_ratio: 8.0,
                intervals: 12,
                n_span: 2,
                ..Default::default()
            };
            let mut f = file(&w.avl_text().unwrap());
            for sec in &mut f.surfaces[0].sections {
                sec.xle[0] *= xs;
                sec.chord *= xs;
            }
            volar_io::avl::write_avl(&f).unwrap()
        }),
    ];
    for (i, w) in wings.iter().enumerate() {
        let plain = file(&w(1.0));
        for m in [0.2, 0.5, 0.7, 0.85] {
            let at_mach = cla(&plain, m);
            let stretched = cla(&file(&w(1.0 / beta(m))), 0.0);
            let rel = (at_mach / stretched - 1.0).abs();
            assert!(
                rel <= 1e-12,
                "wing {i}, M {m}: {at_mach} vs {stretched} ({rel:e})"
            );
            // And compressibility raises the slope.
            assert!(at_mach > cla(&plain, 0.0));
        }
    }
}

/// Check 2, the task's acceptance: a rectangular wing's slope ratio
/// against Helmbold's with β, within 1%.
#[test]
fn rectangular_wing_slope_ratio_follows_prandtl_glauert_within_one_percent() {
    for ar in [10.0, 20.0] {
        let f = file(&rectangle(ar, 1.0));
        let c0 = cla(&f, 0.0);
        for m in MACHS {
            let got = cla(&f, m) / c0;
            let theory = helmbold_lift_slope(ar, beta(m)) / helmbold_lift_slope(ar, 1.0);
            let err = (got / theory - 1.0).abs();
            assert!(
                err < 0.01,
                "AR {ar}, M {m}: {got} vs {theory} ({:.2}%)",
                100.0 * err
            );
            // The 2-D rule 1/β overstates a finite wing's growth.
            assert!(got < 1.0 / beta(m));
        }
    }
}

/// Check 3: the elliptic wing against lifting-line theory, which it
/// approaches as the aspect ratio grows.
#[test]
fn elliptic_wing_approaches_lifting_line_theory_with_aspect_ratio() {
    let gap = |ar: f64, m: f64| {
        let w = EllipticWing {
            aspect_ratio: ar,
            intervals: 24,
            n_span: 2,
            ..Default::default()
        };
        let f = file(&w.avl_text().unwrap());
        let got = cla(&f, m) / cla(&f, 0.0);
        let theory = elliptic_lift_slope(ar, beta(m)) / elliptic_lift_slope(ar, 1.0);
        (got / theory - 1.0).abs()
    };
    let mut at_07 = Vec::new();
    for ar in [20.0, 40.0] {
        for m in MACHS {
            let g = gap(ar, m);
            assert!(g < 0.01, "AR {ar}, M {m}: {:.2}%", 100.0 * g);
            if m == 0.7 {
                at_07.push(g);
            }
        }
    }
    let (g6, g10, g20, g40) = (gap(6.0, 0.7), gap(10.0, 0.7), at_07[0], at_07[1]);
    assert!(g6 > g10 && g10 > g20 && g20 > g40, "{g6} {g10} {g20} {g40}");
    assert!(g6 > 0.02, "low AR should show the lifting-line error: {g6}");
}

/// The incompressible elliptic slope itself is near lifting-line theory at
/// high AR (a sanity check of the wing and the force chain): within 3% at
/// AR 20, below it, and closer than at AR 6.
#[test]
fn elliptic_wing_incompressible_slope_is_near_lifting_line() {
    let rel = |ar: f64| {
        let w = EllipticWing {
            aspect_ratio: ar,
            intervals: 24,
            n_span: 2,
            ..Default::default()
        };
        let got = cla(&file(&w.avl_text().unwrap()), 0.0);
        let ll = elliptic_lift_slope(ar, 1.0);
        assert!(got < ll, "AR {ar}: {got} >= {ll}");
        1.0 - got / ll
    };
    let (r6, r20) = (rel(6.0), rel(20.0));
    assert!(r20 < 0.03, "AR 20: {:.2}%", 100.0 * r20);
    assert!(r6 > r20);
    // 2π sanity on the formula used.
    assert!((elliptic_lift_slope(20.0, 1.0) - 2.0 * PI * 20.0 / 22.0).abs() < 1e-15);
}
