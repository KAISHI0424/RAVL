//! T2053: a cambered plate's lift near the ground, to second order.
//!
//! The 2D plate of T463 (chord 1, 8 equally spaced chordwise vortices, a
//! wing from AVL's `IYsym = 1` plane to a wall at y = 1 and the far
//! wall's image pairs as one more surface) with NACA 0012, 2412 and
//! 4412 camber lines (`NACA` keyword) over AVL's ground plane at h/c 0.1,
//! 0.25 and 1, at α = 0 and ±1°. From these: the zero-α lift `cl(0)`,
//! the slope at α = 0 (odd part) and the second-order part `cl_αα`
//! (even part less `cl(0)`).
//!
//! Theory: `analytic::plate_normals_2d` (new), the lumped plate with
//! each panel's own normal tilt, taken from AVL's mesh
//! (`normal_control`, which carries the camber slope), with the ground
//! image, solved exactly at each α (turned-normal tangency and the
//! local-velocity force, T2044/T2047). In free air the same model gives
//! `cl(0)` of the camber line and `cl = 2π sin α` for the flat plate.
//!
//! Findings:
//! - AVL equals the model with 16 side pairs: `cl(0)` within 3e-5,
//!   slopes within 5e-5, `cl_αα` within 0.2% (h/c 1; 0.03% at 0.1); with
//!   64 pairs (theory-slow) within 1e-5, 1e-5 and 0.03%.
//! - The ground raises the camber's lift less than the α lift: 2412's
//!   `cl(0)` ×1.81 at h/c 0.1, ×1.25 at 0.25 and ×1.014 at 1, against
//!   the flat plate's slope ×2.57, ×1.52 and ×1.057.
//! - Camber and α interact near the ground (a cross term `cl_εα`): the
//!   slope at α = 0 is 17% (2412) and 32% (4412) below the flat plate's
//!   at h/c 0.1, 2.6% and 5.1% below at 1. The camber's circulation,
//!   through its image, slows the flow at the plate, as the α² term
//!   does for α's own circulation; in free air the model has no cross
//!   term (slopes equal to 1e-6).

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plate_normals_2d;

const NC: usize = 8;

/// The plate's cl at `alpha` degrees and its panels' normal tilts.
fn run(naca: &str, hc: f64, pairs: u32, alpha: f64) -> (f64, Vec<f64>) {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nNACA\n{naca}\n");
    let surf = |name: &str, y0: f64, y1: f64, m: u32| {
        format!(
            "SURFACE\n{name}\n{NC} 0.0\nCOMPONENT\n1\n{}{}",
            sec(y0, m),
            sec(y1, m)
        )
    };
    let text = format!(
        "G\n0.0\n1 1 {}\n1.0 1.0 2.0\n0.25 0.0 0.0\n{}{}",
        -hc,
        surf("Test", 0.0, 1.0, 1),
        surf("Images", 1.0, 1.0 + 2.0 * f64::from(pairs), 2 * pairs)
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    assert_eq!(f.surfaces[0].name, "Test");
    let delta = mesh.vortices[..NC]
        .iter()
        .map(|v| v.normal_control.x.atan2(v.normal_control.z))
        .collect();
    let op = OperatingPoint {
        alpha: alpha.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    (solve(&f, &mesh, &op, &[]).unwrap().surfaces[0].cl, delta)
}

/// (cl(0), slope, cl_αα) from cl at 0 and ±1°.
fn parts(at: impl Fn(f64) -> f64) -> [f64; 3] {
    let t = 1f64.to_radians();
    let (z, p, m) = (at(0.0), at(t), at(-t));
    [z, (p - m) / (2.0 * t), (p + m - 2.0 * z) / (2.0 * t * t)]
}

/// [AVL parts, model parts] for one case.
fn case(naca: &str, hc: f64, pairs: u32) -> [[f64; 3]; 2] {
    let (_, delta) = run(naca, hc, pairs, 0.0);
    let avl = parts(|a| run(naca, hc, pairs, a.to_degrees()).0);
    let model = parts(|a| plate_normals_2d(&delta, a, Some((-hc, -1.0))));
    println!(
        "NACA {naca} h/c {hc} N {pairs}: cl0 {:.5} ({:.5}), slope {:.4} ({:.4}), \
         cl_aa {:.4} ({:.4})",
        avl[0], model[0], avl[1], model[1], avl[2], model[2]
    );
    [avl, model]
}

fn check(pairs: u32, tol: [f64; 3]) -> Vec<(String, f64, [f64; 3])> {
    let mut out = Vec::new();
    for naca in ["0012", "2412", "4412"] {
        for hc in [0.1, 0.25, 1.0] {
            let [avl, model] = case(naca, hc, pairs);
            if naca == "0012" {
                assert!(
                    avl[0].abs() < 1e-12 && model[0].abs() < 1e-12,
                    "{naca} {hc}"
                );
            } else {
                assert!((avl[0] / model[0] - 1.0).abs() < tol[0], "{naca} {hc} cl0");
            }
            assert!(
                (avl[1] / model[1] - 1.0).abs() < tol[1],
                "{naca} {hc} slope"
            );
            assert!(
                (avl[2] / model[2] - 1.0).abs() < tol[2],
                "{naca} {hc} cl_aa"
            );
            out.push((naca.to_string(), hc, model));
        }
    }
    out
}

#[test]
fn cambered_plate_near_the_ground() {
    let rows = check(16, [1e-4, 1e-4, 3e-3]);
    let get = |naca: &str, hc: f64| {
        rows.iter()
            .find(|r| r.0 == naca && r.1 == hc)
            .map(|r| r.2)
            .unwrap()
    };
    // Free-air references from the same model (no image).
    let (_, d2412) = run("2412", 1.0, 16, 0.0);
    let (_, d4412) = run("4412", 1.0, 16, 0.0);
    let free = |d: &[f64]| parts(|a| plate_normals_2d(d, a, None));
    let (f2412, f4412) = (free(&d2412), free(&d4412));
    // The flat plate in free air: 2π sin α, so its odd part at ±1° is
    // 2π sin(1°)/1°.
    let flat = free(&[0.0; NC])[1];
    let t = 1f64.to_radians();
    assert!((flat / (2.0 * std::f64::consts::PI * t.sin() / t) - 1.0).abs() < 1e-12);
    for (f, d) in [(f2412, &d2412), (f4412, &d4412)] {
        println!(
            "free air: cl0 {:.5} slope over flat {:.7}",
            f[0],
            f[1] / flat
        );
        assert!((f[1] / flat - 1.0).abs() < 1e-6, "free slope {f:?}");
        assert!(f[0] > 0.0 && d.len() == NC, "{f:?}");
    }
    // Ground gains of the camber lift and of the flat slope, and the
    // camber-α cross term (slope drop against the flat plate).
    let want = [
        (0.1, 1.811, 2.571, 0.172, 0.315),
        (0.25, 1.252, 1.524, 0.084, 0.160),
        (1.0, 1.014, 1.057, 0.026, 0.051),
    ];
    for (hc, gain, flat_gain, drop2, drop4) in want {
        let g = get("2412", hc)[0] / f2412[0];
        let fg = get("0012", hc)[1] / flat;
        let d2 = 1.0 - get("2412", hc)[1] / get("0012", hc)[1];
        let d4 = 1.0 - get("4412", hc)[1] / get("0012", hc)[1];
        println!(
            "h/c {hc}: 2412 cl0 gain {g:.4}, flat slope gain {fg:.4}, \
             slope drop 2412 {d2:.4} 4412 {d4:.4}"
        );
        assert!((g - gain).abs() < 2e-3 && g < fg, "h/c {hc}: {g} {fg}");
        assert!((fg - flat_gain).abs() < 2e-3, "h/c {hc}: {fg}");
        assert!(
            (d2 - drop2).abs() < 3e-3 && (d4 - drop4).abs() < 3e-3,
            "h/c {hc}: {d2} {d4}"
        );
    }
}

#[cfg(feature = "theory-slow")]
#[test]
fn cambered_plate_near_the_ground_64_pairs() {
    check(64, [2e-5, 2e-5, 5e-4]);
}
