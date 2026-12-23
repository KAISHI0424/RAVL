//! T2119: the horizontal tail's rate derivatives at Mach.
//!
//! The tail of T2113 (flat, chord 0.2, aspect ratio 4, 8 chordwise
//! vortices, 12 strips per half) with its quarter chord 4 tail chords
//! behind the reference point, at α = 0 and Mach 0, 0.3, 0.5 and 0.7.
//! AVL applies Prandtl-Glauert as Göthert's rule (the wing stretched by
//! 1/β along x, T149), and the rotation rates' velocities are stretched
//! the same way; this checks that AVL's `CL_q` and `Cm_q` gains with
//! Mach follow the tail's `CL_α` gain, as the rate estimates (T2113)
//! scale with `CL_α`.
//!
//! Findings (printed by this test):
//!
//! | Mach | `CL_α` gain | `CL_q` gain | `Cm_q` gain |
//! |---|---|---|---|
//! | 0.3 | 1.02654 | 1.02677 | 1.02661 |
//! | 0.5 | 1.08091 | 1.08170 | 1.08115 |
//! | 0.7 | 1.18772 | 1.19000 | 1.18839 |
//!
//! The `Cm_q` gain follows the slope gain to 0.06% up to Mach 0.7 (the
//! row's 2% holds); `CL_q` grows slightly faster, by 0.2% at Mach 0.7.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const NC: usize = 8;

/// `(CL_α, CL_q, Cm_q)` of the tail alone, its quarter chord 4 tail
/// chords behind the reference point, at Mach `mach`.
fn derivatives(mach: f64) -> (f64, f64, f64) {
    let x_t = 0.25 * C_W + 4.0 * C_T - C_T / 4.0;
    let text = format!(
        "T\n0.0\n0 0 0.0\n{} {C_W} 2.0\n{} 0.0 0.0\n\
         SURFACE\nTail\n{NC} 0.0 12 -2.0\nYDUPLICATE\n0.0\nSECTION\n{x_t} 0.0 0.0 {C_T} 0.0\nSECTION\n{x_t} {} 0.0 {C_T} 0.0\n",
        2.0 * C_W,
        0.25 * C_W,
        B_T / 2.0
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let refs = references(&f.header);
    let v = vinfab(0.0, 0.0);
    let fd = force_derivatives(&s.totals, &v, &rates, refs);
    let md = moment_derivatives(&s.totals, &v, &rates, 0.0, -1.0, refs);
    (fd.cl.alpha, fd.cl.q, md.cm.q)
}

#[test]
fn tail_rates_mach() {
    let (a0, l0, m0) = derivatives(0.0);
    assert!((a0 - 1.15560).abs() < 1e-4, "CL_a {a0}");
    assert!((l0 - 8.35314).abs() < 1e-4, "CL_q {l0}");
    assert!((m0 + 26.76023).abs() < 1e-3, "Cm_q {m0}");
    // (Mach, CL_a gain, CL_q gain, Cm_q gain) measured with AVL's numbers.
    let want = [
        (0.3, 1.02654, 1.02677, 1.02661),
        (0.5, 1.08091, 1.08170, 1.08115),
        (0.7, 1.18772, 1.19000, 1.18839),
    ];
    for (mach, want_a, want_l, want_m) in want {
        let (a, l, m) = derivatives(mach);
        println!(
            "M {mach}: CL_a x{:.5}, CL_q x{:.5}, Cm_q x{:.5}",
            a / a0,
            l / l0,
            m / m0
        );
        assert!((a / a0 - want_a).abs() < 1e-5, "CL_a gain at {mach}");
        assert!((l / l0 - want_l).abs() < 1e-5, "CL_q gain at {mach}");
        assert!((m / m0 - want_m).abs() < 1e-5, "Cm_q gain at {mach}");
        // The row's band: the Cm_q gain within 2% of the slope gain.
        assert!(
            ((m / m0) / (a / a0) - 1.0).abs() < 0.02,
            "Cm_q vs CL_a at {mach}"
        );
        assert!(
            ((l / l0) / (a / a0) - 1.0).abs() < 0.02,
            "CL_q vs CL_a at {mach}"
        );
        // Compressibility raises all three, and by less than 1/beta.
        let inv_beta = 1.0 / (1.0 - mach * mach).sqrt();
        assert!(
            m / m0 > 1.0 && m / m0 < inv_beta,
            "Cm_q gain {} vs 1/beta {inv_beta}",
            m / m0
        );
    }
}
