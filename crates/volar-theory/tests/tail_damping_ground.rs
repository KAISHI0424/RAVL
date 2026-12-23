//! T2115: the horizontal tail's pitch damping near the ground.
//!
//! The tail of T2113 alone (flat, chord 0.2, aspect ratio 4, 8 chordwise
//! vortices, 12 strips per half) with its quarter chord 4 tail chords
//! behind the reference point, at α = 0, in free air and `h/c` 1 and 0.25
//! tail chords above the ground (`iZsym 1`). AVL's `CL_q` and `Cm_q`
//! gains against the tail's own `CL_α` gain: in the rate estimates
//! (T2113) both scale with `CL_α`, as the fin's `Cn_r` followed its slope
//! (T2110).
//!
//! Findings (printed by this test): free air `CL_α` 1.15560, `CL_q`
//! 8.35314, `Cm_q` −26.76023 (on the wing's reference area and chord).
//!
//! | `h/c` | `CL_α` gain | `CL_q` gain | `Cm_q` gain |
//! |---|---|---|---|
//! | 1 | 1.1093 | 1.1078 | 1.1089 |
//! | 0.25 | 1.7044 | 1.6901 | 1.7029 |
//!
//! The `Cm_q` gain follows the slope gain to 0.1% at both heights (the
//! row's 2% holds); the `CL_q` gain trails it by 0.1% and 0.8%.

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

/// `(CL_α, CL_q, Cm_q)` of the tail alone, its quarter chord `arm` tail
/// chords behind the reference point, `h_over_c` tail chords above the
/// ground (`None`: free air).
fn derivatives(arm: f64, h_over_c: Option<f64>) -> (f64, f64, f64) {
    let x_t = 0.25 * C_W + arm * C_T - C_T / 4.0;
    let sym = match h_over_c {
        Some(h) => format!("0 1 {}", -h * C_T),
        None => "0 0 0.0".to_string(),
    };
    let text = format!(
        "T\n0.0\n{sym}\n{} {C_W} 2.0\n{} 0.0 0.0\n\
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
        mach: 0.0,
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
fn tail_damping_ground() {
    let (a0, l0, m0) = derivatives(4.0, None);
    println!("free: CL_a {a0:.5}, CL_q {l0:.5}, Cm_q {m0:.5}");
    assert!((a0 - 1.15560).abs() < 1e-4, "CL_a {a0}");
    assert!((l0 - 8.35314).abs() < 1e-4, "CL_q {l0}");
    assert!((m0 + 26.76023).abs() < 1e-3, "Cm_q {m0}");
    // (h/c, CL_a gain, CL_q gain, Cm_q gain) measured with AVL's numbers.
    let want = [
        (1.0, 1.1093, 1.1078, 1.1089),
        (0.25, 1.7044, 1.6901, 1.7029),
    ];
    for (h, want_a, want_l, want_m) in want {
        let (a, l, m) = derivatives(4.0, Some(h));
        println!(
            "h/c {h}: CL_a x{:.4}, CL_q x{:.4}, Cm_q x{:.4}",
            a / a0,
            l / l0,
            m / m0
        );
        assert!((a / a0 - want_a).abs() < 1e-4, "CL_a gain at {h}");
        assert!((l / l0 - want_l).abs() < 1e-4, "CL_q gain at {h}");
        assert!((m / m0 - want_m).abs() < 1e-4, "Cm_q gain at {h}");
        // The row's band: the Cm_q gain within 2% of the slope gain.
        assert!(
            ((m / m0) / (a / a0) - 1.0).abs() < 0.02,
            "Cm_q vs CL_a at {h}"
        );
        assert!(
            ((l / l0) / (a / a0) - 1.0).abs() < 0.02,
            "CL_q vs CL_a at {h}"
        );
        // Ground effect raises all three.
        assert!(m / m0 > 1.05 && l / l0 > 1.05);
    }
}
