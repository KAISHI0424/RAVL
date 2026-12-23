//! T476: the T475 tandem (stagger 2 c, both plates at height h) above
//! AVL's `IZsym = 1` ground plane, against
//! [`plates_with_image_2d`] with the opposite-sign ground image.
//!
//! Findings (4 chordwise vortices; N 8/16/32):
//! - The ground raises both plates' `cl_α` and moves load aft: at h 0.25,
//!   0.5 and 1 c the plates give 10.10/9.40, 8.47/7.15 and 8.08/5.91
//!   (free air 7.91/4.66), the aft plate's share 0.48, 0.46 and 0.42
//!   (free air 0.37). The ground's image of the lead vortex cancels much
//!   of its downwash at the aft plate.
//! - The span gap nearly vanishes over the ground (0.2% at N 8 for h 1,
//!   none at h 0.25, where the lattice sits 0.06% above the reference at
//!   every N): the ground's images of the trailing legs cancel their far
//!   field. Richardson from N 16/32 is within 0.07% (the row's 0.2%).
//! - The lead plate's `cm_α` matches to 0.05% at N 32.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plates_with_image_2d;

/// Two plates (chord 1), leading edges at (0, 0) and (stagger, −g), each
/// from AVL's `IYsym = 1` plane to a side wall at y = 1 with N image pairs
/// to y = 1 + 2N, in free air; section incidence `theta` degrees.
fn tank(st: f64, g: f64, theta: f64, n: u32, nc: u32) -> String {
    let mut s = "T\n0.0\n1 1 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\n".to_string();
    for (k, (x, z)) in [(0.0, g), (st, g)].into_iter().enumerate() {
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

const HEIGHTS: [f64; 3] = [0.25, 0.5, 1.0];

#[test]
fn tandem_in_ground_effect_matches_ground_images() {
    println!("   h  plate  ref cl_a  free air   N 16     N 32    Richardson");
    let mut shares = Vec::new();
    let tandem = |h: f64| [(0.0, h), (2.0, h)];
    let free = plates_with_image_2d(&tandem(1.0), None, 200);
    for h in HEIGHTS {
        let r = plates_with_image_2d(&tandem(h), Some((0.0, -1.0)), 200);
        let (l16, l32) = (lattice(2.0, h, 16, 4), lattice(2.0, h, 32, 4));
        for i in 0..2 {
            let (a16, a32) = (l16[i].0 / r[i].0, l32[i].0 / r[i].0);
            let rich = 2.0 * a32 - a16;
            println!(
                "{h:5} {i:5} {:9.4} {:9.4} {a16:8.5} {a32:8.5} {rich:9.5}",
                r[i].0, free[i].0
            );
            assert!((a32 - 1.0).abs() < 1e-3, "{h} {i}: {a32}");
            assert!((rich - 1.0).abs() < 2e-3, "{h} {i}: {rich}");
            // The ground raises both plates.
            assert!(r[i].0 > free[i].0, "{h} {i}");
        }
        let m32 = l32[0].1 / r[0].1;
        assert!((m32 - 1.0).abs() < 1e-3, "{h}: lead cm_a {m32}");
        shares.push(r[1].0 / (r[0].0 + r[1].0));
    }
    // The aft plate's share falls with height toward free air's.
    let free_share = free[1].0 / (free[0].0 + free[1].0);
    println!("aft share {shares:.5?}, free air {free_share:.5}");
    assert!(shares.windows(2).all(|w| w[1] < w[0]) && shares[2] > free_share);
}
