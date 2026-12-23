//! T2117: the horizontal tail's pitch damping under a free surface.
//!
//! The tail of T2115 (flat, chord 0.2, aspect ratio 4, 8 chordwise
//! vortices, 12 strips per half, quarter chord 4 tail chords behind the
//! reference point) at α = 0, in free air and `h/c` 1 and 0.25 tail
//! chords below a free surface (`iZsym -1`, the linearised high-Froude
//! surface). AVL's `CL_q` and `Cm_q` gains against the tail's own `CL_α`
//! gain.
//!
//! Findings (printed by this test): free air as in T2115.
//!
//! | `h/c` | `CL_α` gain | `CL_q` gain | `Cm_q` gain |
//! |---|---|---|---|
//! | 1 | 0.9101 | 0.9114 | 0.9105 |
//! | 0.25 | 0.7036 | 0.7081 | 0.7041 |
//!
//! The `Cm_q` gain follows the slope gain to 0.07% at both depths (the
//! row's 2% holds); `CL_q` loses a little less, by 0.1% and 0.6%, the
//! mirror of its lag near the ground (T2115).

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
/// chords behind the reference point, `h_over_c` tail chords below a
/// free surface (`None`: free air).
fn derivatives(arm: f64, h_over_c: Option<f64>) -> (f64, f64, f64) {
    let x_t = 0.25 * C_W + arm * C_T - C_T / 4.0;
    let sym = match h_over_c {
        Some(h) => format!("0 -1 {}", h * C_T),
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
fn tail_damping_surface() {
    let (a0, l0, m0) = derivatives(4.0, None);
    println!("free: CL_a {a0:.5}, CL_q {l0:.5}, Cm_q {m0:.5}");
    assert!((a0 - 1.15560).abs() < 1e-4, "CL_a {a0}");
    assert!((l0 - 8.35314).abs() < 1e-4, "CL_q {l0}");
    assert!((m0 + 26.76023).abs() < 1e-3, "Cm_q {m0}");
    // (h/c, CL_a gain, CL_q gain, Cm_q gain) measured with AVL's numbers.
    let want = [
        (1.0, 0.9101, 0.9114, 0.9105),
        (0.25, 0.7036, 0.7081, 0.7041),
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
        // The free surface lowers all three.
        assert!(m / m0 < 0.95 && l / l0 < 0.95);
    }
}
