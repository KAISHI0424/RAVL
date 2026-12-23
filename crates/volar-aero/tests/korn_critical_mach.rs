//! T1044 (plan C2): Korn's critical Mach number with simple sweep theory
//! (`volar_aero::compress`).
//!
//! - The formula by hand at several cl, t/c, sweep and kappa to 1e-12
//!   relative; sweep 0 is the unswept formula `kappa - t/c - cl/10`.
//! - Mason's worked example (t/c 0.12, cl 0.5, kappa 0.95): M_dd 0.7800
//!   and M_cr 0.6723 unswept, M_dd 0.8600 at 30 degrees (4 digits).
//! - The drag-rise offset is Lock's: `cd = 20 (M - M_cr)^4` has slope 0.1
//!   at M_dd.
//! - Strip sweeps: a wing with an unswept inner and a 20-degree outer
//!   panel gives 0 and 20 degrees on its strips and its image's; b737's
//!   swept wing the angle of its quarter-chord line from the .avl file's
//!   sections, an image strip the sweep of its original; strip Mach
//!   numbers fall with cl and t/c.

mod common;

use volar_aero::compress::{
    KAPPA_CONVENTIONAL, KAPPA_SUPERCRITICAL, critical_mach, drag_divergence_mach, drag_rise_offset,
    quarter_chord_sweep, strip_critical_machs,
};

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs().max(1e-300)
}

#[test]
fn the_formula_by_hand() {
    for &cl in &[0.0, 0.3, 0.5, 0.8] {
        for &t in &[0.06, 0.10, 0.12, 0.15] {
            for &deg in &[0.0, 10.0, 25.0, 35.0, 45.0] {
                for &k in &[KAPPA_CONVENTIONAL, KAPPA_SUPERCRITICAL] {
                    let l: f64 = f64::to_radians(deg);
                    let c = l.cos();
                    let mdd = k / c - t / c.powi(2) - cl / (10.0 * c.powi(3));
                    let got = drag_divergence_mach(cl, t, l, k);
                    assert!(close(got, mdd, 1e-12), "{cl} {t} {deg} {k}");
                    let mcr = mdd - (0.1f64 / 80.0).cbrt();
                    assert!(close(critical_mach(cl, t, l, k), mcr, 1e-12));
                    if deg == 0.0 {
                        assert!(close(got, k - t - cl / 10.0, 1e-15));
                    }
                }
            }
        }
    }
}

#[test]
fn masons_example() {
    let four = |x: f64| format!("{x:.4}");
    assert_eq!(four(drag_divergence_mach(0.5, 0.12, 0.0, 0.95)), "0.7800");
    assert_eq!(four(critical_mach(0.5, 0.12, 0.0, 0.95)), "0.6723");
    let l = f64::to_radians(30.0);
    assert_eq!(four(drag_divergence_mach(0.5, 0.12, l, 0.95)), "0.8600");
    // Sweep raises it, lift and thickness lower it.
    let base = critical_mach(0.5, 0.12, 0.0, 0.95);
    assert!(critical_mach(0.5, 0.12, l, 0.95) > base);
    assert!(critical_mach(0.6, 0.12, 0.0, 0.95) < base);
    assert!(critical_mach(0.5, 0.14, 0.0, 0.95) < base);
    assert!(critical_mach(0.5, 0.12, 0.0, 0.87) < base);
}

#[test]
fn lock_drag_rise_slope() {
    let d = drag_rise_offset();
    // d/dM of 20 (M - Mcr)^4 at M - Mcr = d.
    let slope = 80.0 * d.powi(3);
    assert!(close(slope, 0.1, 1e-14), "{slope}");
}

#[test]
fn strip_sweeps() {
    // A straight wing with a 20-degree swept outer panel, and its image.
    let src = "Straight\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0 0 0\n0.0\n\
               SURFACE\nWing\n4 1.0 6 1.0\nYDUPLICATE\n0.0\n\
               SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\nSECTION\n0.36397023426620234 2 0 1 0\n";
    let avl = volar_io::avl::parse_avl(src).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&avl, &volar_testdata::runs_dir(), false).unwrap();
    let swept = f64::to_radians(20.0);
    let (mut inner, mut outer) = (0, 0);
    for s in &mesh.strips {
        let l = quarter_chord_sweep(s);
        if s.le.y.abs() < 1.0 {
            assert!(l.abs() < 1e-14, "{l}");
            inner += 1;
        } else {
            assert!((l - swept).abs() < 1e-12, "{l}");
            outer += 1;
        }
    }
    assert_eq!((inner, outer), (6, 6), "both halves, both panels");
    // b737's wing: each strip's quarter-chord sweep from its edges, the
    // same on the image strips (Wing and its YDUPLICATE image).
    let (_, mesh) = common::load_case("b737");
    let wing: Vec<usize> = volar_aero::lag::surfaces_named(&mesh, "Wing");
    assert_eq!(wing.len(), 2);
    let sweeps = |k: usize| -> Vec<f64> {
        mesh.strips
            .iter()
            .filter(|s| s.surface == wing[k])
            .map(quarter_chord_sweep)
            .collect()
    };
    let (right, left) = (sweeps(0), sweeps(1));
    assert_eq!(right.len(), left.len());
    assert!(!right.is_empty());
    // The image lists its strips in the same order.
    for (a, b) in right.iter().zip(&left) {
        assert!((a - b).abs() < 1e-12, "{a} {b}");
    }
    // The panel Yle 18 -> 34 with Xle 7.5 -> 16, chords 13 -> 9 and Zle
    // 12 -> 28 scaled by the wing's SCALE z 0.07: the quarter chord moves
    // 18.25 - 10.75 = 7.5 aft over a span of hypot(16, 16 * 0.07).
    let want = 7.5f64.atan2(16f64.hypot(16.0 * 0.07));
    let n = right.iter().filter(|s| (*s - want).abs() < 1e-10).count();
    assert!(n > 0, "{right:?} lacks {want}");
    assert!(right.iter().all(|s| *s >= 0.0 && *s < 1.0));

    // Strip critical Mach numbers: as critical_mach of each strip.
    let ns = mesh.strips.len();
    let cl: Vec<f64> = (0..ns).map(|j| 0.3 + 0.2 * (j % 3) as f64).collect();
    let tc = vec![0.12; ns];
    let m = strip_critical_machs(&mesh, &cl, &tc, KAPPA_SUPERCRITICAL);
    for (j, s) in mesh.strips.iter().enumerate() {
        let want = critical_mach(cl[j], 0.12, quarter_chord_sweep(s), KAPPA_SUPERCRITICAL);
        assert_eq!(m[j].to_bits(), want.to_bits());
    }
}

#[test]
#[should_panic(expected = "one cl per strip")]
fn strip_critical_machs_wants_one_cl_per_strip() {
    let (_, mesh) = common::load_case("vanilla");
    let _ = strip_critical_machs(&mesh, &[0.5], &[0.12], KAPPA_CONVENTIONAL);
}
