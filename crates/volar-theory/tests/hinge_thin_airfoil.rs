//! T2061: 2D hinge moments in free air against thin-airfoil theory.
//!
//! T451 checked AVL's hinge moments on finite wings, where the 3D lift
//! loss and AVL's cosine spacing blur the comparison. Here the plate is
//! 2D: T2059's flap plate (chord 1, equal chordwise panels, the plate's
//! and the side-wall image strips' flaps as separate controls) without
//! the ground, hinged at 0.6 and 0.75 chord. The side-wall gap (about
//! 1/N) is extrapolated from 16 and 32 image pairs.
//!
//! Theory:
//! - `analytic::plate_flap_2d_loads` (T2059), the same lumped plate.
//! - Glauert's thin-airfoil hinge moments
//!   (`analytic::thin_airfoil_hinge_moments`, T451; AVL's `CHINGE` has the
//!   opposite sign), the limit of the lumped plate as its panels shrink.
//!
//! Findings:
//! - AVL (8 panels; 16 under theory-slow) equals the lumped plate within
//!   2e-4 once the side-wall gap is extrapolated.
//! - The lumped plate converges on Glauert: `ch_α` within 0.3% from 64
//!   panels at hinges 0.6 to 0.8 (0.1% at 256 for 0.9); `ch_δ` closes as
//!   1/n from above (+0.65%, +0.36%, +0.18% at 64, 128, 256 for hinge
//!   0.6), and its Richardson value from 128 and 256 panels is within
//!   0.15% at every hinge. Coarse meshes are far off near the trailing
//!   edge: at hinge 0.9, 8 panels give 24% of Glauert's moments.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{plate_flap_2d_loads, thin_airfoil_hinge_moments};

/// AVL's hinge moment of the plate with `nc` panels and `pairs` image
/// pairs at `alpha` and flap `d` (degrees).
fn avl(xh: f64, nc: usize, pairs: u32, alpha: f64, d: f64) -> f64 {
    let sec = |y: f64, m: u32, name: &str| {
        format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nCONTROL\n{name} 1.0 {xh} 0.0 0.0 0.0 1.0\n")
    };
    let surf = |surface: &str, y0: f64, y1: f64, m: u32, control: &str| {
        format!(
            "SURFACE\n{surface}\n{nc} 0.0\nCOMPONENT\n1\n{}{}",
            sec(y0, m, control),
            sec(y1, m, control)
        )
    };
    let text = format!(
        "G\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\n{}{}",
        surf("Test", 0.0, 1.0, 1, "flap"),
        surf(
            "Images",
            1.0,
            1.0 + 2.0 * f64::from(pairs),
            2 * pairs,
            "flapi"
        )
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    assert_eq!(f.surfaces[0].name, "Test");
    let op = OperatingPoint {
        alpha: alpha.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![d, d],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    solve(&f, &mesh, &op, &[]).unwrap().hinges[0].value
}

/// The lumped plate's gains (part of each panel behind the hinge).
fn gains(n: usize, xh: f64) -> Vec<f64> {
    let dx = 1.0 / n as f64;
    (0..n)
        .map(|i| {
            let (l, r) = (i as f64 * dx, (i + 1) as f64 * dx);
            ((r - xh.max(l)).max(0.0) / dx).min(1.0)
        })
        .collect()
}

/// The lumped plate's (ch_α, ch_δ) per radian.
fn model(n: usize, xh: f64) -> (f64, f64) {
    let g = gains(n, xh);
    let hm = |a: f64, d: f64| -> f64 {
        plate_flap_2d_loads(&g, d, a, None)
            .iter()
            .zip(&g)
            .map(|(&(x, _, fz), gi)| -gi * (x - xh) * fz)
            .sum()
    };
    let e = 1e-6;
    (
        (hm(e, 0.0) - hm(-e, 0.0)) / (2.0 * e),
        (hm(0.0, e) - hm(0.0, -e)) / (2.0 * e),
    )
}

fn avl_against_model(nc: usize) {
    for xh in [0.6, 0.75] {
        let one = 1f64.to_radians();
        let ch = |p: u32| {
            (
                (avl(xh, nc, p, 1.0, 0.0) - avl(xh, nc, p, -1.0, 0.0)) / (2.0 * one),
                (avl(xh, nc, p, 0.0, 1.0) - avl(xh, nc, p, 0.0, -1.0)) / (2.0 * one),
            )
        };
        let ((a16, d16), (a32, d32)) = (ch(16), ch(32));
        let (ra, rd) = (2.0 * a32 - a16, 2.0 * d32 - d16);
        let (ma, md) = model(nc, xh);
        // AVL's own control gains are the model's (part of each panel
        // behind the hinge).
        let text = format!(
            "G\n0.0\n0 0 0.0\n1.0 1.0 2.0\n0.0 0.0 0.0\nSURFACE\nT\n{nc} 0.0\n\
             SECTION\n0.0 0.0 0.0 1.0 0.0 1 0.0\nCONTROL\nf 1.0 {xh} 0.0 0.0 0.0 1.0\n\
             SECTION\n0.0 1.0 0.0 1.0 0.0 1 0.0\nCONTROL\nf 1.0 {xh} 0.0 0.0 0.0 1.0\n"
        );
        let mesh = Mesh::from_avl(&parse_avl(&text).unwrap(), Path::new("."), false).unwrap();
        for (v, g) in mesh.vortices.iter().zip(gains(nc, xh)) {
            assert!(
                (v.control_gain[0] - g).abs() < 1e-12,
                "xh {xh}: {} {g}",
                v.control_gain[0]
            );
        }
        println!(
            "xh {xh} nc {nc}: ch_a 16/32/R {:.5} {:.5} {:.5}, ch_d {:.5} {:.5} {:.5} (of the model)",
            a16 / ma,
            a32 / ma,
            ra / ma,
            d16 / md,
            d32 / md,
            rd / md
        );
        assert!(
            (ra / ma - 1.0).abs() < 2e-4 && (rd / md - 1.0).abs() < 2e-4,
            "xh {xh} nc {nc}"
        );
    }
}

#[test]
fn avl_equals_the_lumped_plate_in_free_air() {
    avl_against_model(8);
}

#[cfg(feature = "theory-slow")]
#[test]
fn avl_equals_the_lumped_plate_in_free_air_16_panels() {
    avl_against_model(16);
}

#[test]
fn lumped_plate_converges_on_glauert() {
    for xh in [0.6, 0.7, 0.75, 0.8, 0.9] {
        let (ha, hd) = thin_airfoil_hinge_moments(xh, 200_000);
        let (ta, td) = (-ha, -hd);
        let r: Vec<(f64, f64)> = [8, 16, 32, 64, 128, 256]
            .iter()
            .map(|&n| {
                let (a, d) = model(n, xh);
                (a / ta, d / td)
            })
            .collect();
        println!("xh {xh}: Glauert {ta:.5} {td:.5}; n 8..256 {r:.4?}");
        if xh <= 0.8 {
            assert!(
                (r[3].0 - 1.0).abs() < 3.5e-3,
                "xh {xh}: ch_a at 64 {}",
                r[3].0
            );
        }
        assert!(
            (r[5].0 - 1.0).abs() < 1.5e-3,
            "xh {xh}: ch_a at 256 {}",
            r[5].0
        );
        // ch_δ from above as 1/n from 32 panels on.
        for w in r[2..].windows(2) {
            let (e0, e1) = (w[0].1 - 1.0, w[1].1 - 1.0);
            assert!(
                e1 > 0.0 && e1 / e0 > 0.45 && e1 / e0 < 0.65,
                "xh {xh}: {e0} {e1}"
            );
        }
        let rich = 2.0 * r[5].1 - r[4].1;
        assert!((rich - 1.0).abs() < 1.5e-3, "xh {xh}: Richardson {rich}");
    }
    let (a8, d8) = model(8, 0.9);
    let (ha, hd) = thin_airfoil_hinge_moments(0.9, 200_000);
    assert!((a8 / -ha - 0.2385).abs() < 1e-3 && (d8 / -hd - 0.2338).abs() < 1e-3);
}
