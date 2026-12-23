//! T474: a staggered 2D biplane in free air, between side walls only (the
//! T467 setup without the surface). Upper plate at the origin, lower plate
//! at gap g below with its leading edge `stagger` behind (positive: upper
//! plate ahead). Against [`plates_flat_2d`] without a surface.
//!
//! Findings (4 chordwise vortices; N 8/16/32):
//! - The leading plate carries more: its share of the pair's `cl_α` is
//!   0.50, 0.56 and 0.61 for stagger 0, 0.25 and 0.5 at gap 0.5 (0.50,
//!   0.53, 0.56 at gap 1); the trailing plate sits in the leader's
//!   downwash, the leader in the trailer's upwash. Reversing the stagger
//!   swaps the plates exactly (a z flip of the pair), in the lattice too.
//! - The span gap is about 0.4/N here; Richardson from N 16 and 32 is
//!   within 0.03% of the reference for every plate (the row's 0.2%).
//! - The upper plate's `cm_α` about its own quarter chord follows its
//!   `cl_α` within 1.3% at N 32.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plates_flat_2d;

/// Two plates (chord 1), leading edges at (0, 0) and (stagger, −g), each
/// from AVL's `IYsym = 1` plane to a side wall at y = 1 with N image pairs
/// to y = 1 + 2N, in free air; section incidence `theta` degrees.
fn tank(st: f64, g: f64, theta: f64, n: u32, nc: u32) -> String {
    let mut s = "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\n".to_string();
    for (k, (x, z)) in [(0.0, 0.0), (st, -g)].into_iter().enumerate() {
        let sec = |y: f64, m: u32| format!("SECTION\n{x} {y} {z} 1.0 {theta} {m} 0.0\n");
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
fn lattice(st: f64, g: f64, n: u32, nc: u32) -> [(f64, f64); 2] {
    let at = |theta: f64| {
        let f = parse_avl(&tank(st, g, theta, n, nc)).unwrap();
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

const STAGGERS: [f64; 4] = [-0.5, 0.0, 0.25, 0.5];

#[test]
fn staggered_biplane_at_half_chord_gap() {
    check_gap(0.5);
}

#[test]
fn staggered_biplane_at_one_chord_gap() {
    check_gap(1.0);
}

/// Each plate against [`plates_flat_2d`] at the four staggers.
fn check_gap(g: f64) {
    println!("  g   stagger plate  ref cl_a  share   N 16     N 32    Richardson");
    {
        let mut lead = Vec::new();
        let mut lat = Vec::new();
        for st in STAGGERS {
            let r = plates_flat_2d(&[(0.0, 0.0), (st, -g)], None, 200);
            let (l16, l32) = (lattice(st, g, 16, 4), lattice(st, g, 32, 4));
            for i in 0..2 {
                let (a16, a32) = (l16[i].0 / r[i].0, l32[i].0 / r[i].0);
                let rich = 2.0 * a32 - a16;
                let share = r[i].0 / (r[0].0 + r[1].0);
                println!(
                    "{g:4} {st:6} {i:5} {:9.4} {share:6.4} {a16:8.5} {a32:8.5} {rich:9.5}",
                    r[i].0
                );
                assert!(a16 < a32 && a32 < 1.0, "{g} {st} {i}: {a16} {a32}");
                assert!((rich - 1.0).abs() < 2e-3, "{g} {st} {i}: {rich}");
            }
            // The upper plate's own-c/4 moment follows its lift.
            let m32 = l32[0].1 / r[0].1;
            assert!(
                (m32 / (l32[0].0 / r[0].0) - 1.0).abs() < 0.015,
                "{g} {st}: {m32}"
            );
            lead.push(r[0].0 / (r[0].0 + r[1].0));
            lat.push(l32);
        }
        // The upper plate's share rises with stagger (half at zero stagger).
        assert!(lead.windows(2).all(|w| w[1] > w[0]), "{g}: {lead:?}");
        assert!((lead[1] - 0.5).abs() < 1e-12);
        // Stagger +0.5 and -0.5 swap the plates (a z flip of the pair).
        assert!((lead[0] + lead[3] - 1.0).abs() < 1e-12, "{lead:?}");
        for i in 0..2 {
            let (a, b) = (lat[3][i].0, lat[0][1 - i].0);
            assert!((a / b - 1.0).abs() < 1e-9, "{g} {i}: {a} {b}");
        }
    }
}
