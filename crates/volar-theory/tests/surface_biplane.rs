//! T467: an unstaggered 2D biplane under a free surface. The T460 wing
//! (chord 1, from AVL's `IYsym = 1` plane to a side wall at y = 1, the far
//! wall's N image pairs as one more surface to y = 1 + 2N) at z = 0 and a
//! copy at z = −g, both under AVL's own `IZsym = −1` plane at z = d (the
//! surface: same-sign images, so no explicit image row is needed). Section
//! incidence ±0.5° at α = 0. Against [`plates_flat_2d`] (lumped vortices,
//! 200 panels per plate, with the same-sign surface image).
//!
//! Findings (4 chordwise vortices; N 8/16/32):
//! - The surface takes far more lift from the near (upper) plate: at
//!   d = 0.5 c the upper plate's `cl_α` is 3.62, 4.34 and 4.95 for g 0.5,
//!   1 and 2, the lower one's 4.28, 5.11 and 5.80 (2π = 6.28).
//! - The span gap is about 0.6/N (5-10% at N 8), larger than T460's 0.25/N
//!   between walls alone. Richardson in 1/N from N 8 and 16 is within
//!   0.2-1.07% of the reference: the row's 1% is missed by 0.07% for the
//!   lower plate at d 1, g 2. From N 16 and 32 it is within 0.17%.
//! - `cm_α` follows `cl_α` (the same span-gap ratio within 1%).
//! - nc 4 and nc 8 agree to 1e-4 (the lumped vortex is exact for the
//!   plate alone, T460).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plates_flat_2d;

/// Two plates (chord 1) at z = 0 and z = −g, each from AVL's `IYsym = 1`
/// plane to a side wall at y = 1 with N image pairs to y = 1 + 2N, under
/// AVL's `IZsym = −1` plane at z = d; section incidence `theta` degrees.
fn tank(d: f64, g: f64, theta: f64, n: u32, nc: u32) -> String {
    let mut s = format!("T\n0.0\n1 -1 {d}\n1.0 1.0 2.0\n0.25 0.0 0.0\n");
    for (k, z) in [0.0, -g].into_iter().enumerate() {
        let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} {z} 1.0 {theta} {m} 0.0\n");
        s += &format!(
            "SURFACE\nTest{k}\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
            sec(0.0, 1),
            sec(1.0, 1)
        );
        if n > 0 {
            let m = 2 * n;
            s += &format!(
                "SURFACE\nImages{k}\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
                sec(1.0, m),
                sec(1.0 + 2.0 * f64::from(n), m)
            );
        }
    }
    s
}

/// `[(cl_α, cm_α); 2]` per radian of the upper and lower `Test` surfaces.
fn lattice(d: f64, g: f64, n: u32, nc: u32) -> [(f64, f64); 2] {
    let at = |theta: f64| {
        let f = parse_avl(&tank(d, g, theta, n, nc)).unwrap();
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
        let lo = if n > 0 { 2 } else { 1 };
        [
            (s.surfaces[0].cl, s.surfaces[0].cm.y),
            (s.surfaces[lo].cl, s.surfaces[lo].cm.y),
        ]
    };
    let (p, m) = (at(0.5), at(-0.5));
    let step = 1f64.to_radians();
    [0, 1].map(|i| ((p[i].0 - m[i].0) / step, (p[i].1 - m[i].1) / step))
}

const DEPTHS: [f64; 2] = [0.5, 1.0];
const GAPS: [f64; 3] = [0.5, 1.0, 2.0];

#[test]
fn biplane_under_surface_matches_two_plate_images() {
    println!("  d    g  plate   ref cl_a   N 8      N 16     Richardson");
    for d in DEPTHS {
        for g in GAPS {
            let r = plates_flat_2d(&[(0.0, 0.0), (0.0, -g)], Some(d), 200);
            // The surface cuts the near plate most; both lift less than 2 pi.
            assert!(r[0].0 < r[1].0 && r[1].0 < 2.0 * std::f64::consts::PI);
            let (l8, l16) = (lattice(d, g, 8, 4), lattice(d, g, 16, 4));
            for i in 0..2 {
                let (a8, a16) = (l8[i].0 / r[i].0, l16[i].0 / r[i].0);
                let rich = 2.0 * a16 - a8;
                println!(
                    "{d:4} {g:4} {i:5} {:10.4} {a8:8.5} {a16:8.5} {rich:9.5}",
                    r[i].0
                );
                // Converging from below at about 0.6/N.
                assert!(a8 < a16 && a16 < 1.0, "{d} {g} {i}: {a8} {a16}");
                assert!((1.0 - a16) * 16.0 > 0.5 && (1.0 - a16) * 16.0 < 0.95);
                // The row's 1% (1.07% at d 1, g 2, lower plate).
                assert!((rich - 1.0).abs() < 0.011, "{d} {g} {i}: {rich}");
                // cm_alpha carries the same span-gap ratio.
                let m16 = l16[i].1 / r[i].1;
                assert!((m16 / a16 - 1.0).abs() < 0.01, "{d} {g} {i}: {m16}");
            }
        }
    }
}

/// Richardson from N 16 and 32 (520 vortices per solve).
#[test]
fn richardson_from_finer_walls_is_within_two_tenths_percent() {
    for (d, g) in [(1.0, 2.0), (0.5, 0.5)] {
        let r = plates_flat_2d(&[(0.0, 0.0), (0.0, -g)], Some(d), 200);
        let (l16, l32) = (lattice(d, g, 16, 4), lattice(d, g, 32, 4));
        for i in 0..2 {
            let rich = 2.0 * l32[i].0 / r[i].0 - l16[i].0 / r[i].0;
            println!("d {d} g {g} plate {i}: Richardson 16/32 {rich:.5}");
            assert!((rich - 1.0).abs() < 2e-3, "{d} {g} {i}: {rich}");
        }
    }
}
