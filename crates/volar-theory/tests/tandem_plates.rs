//! T475: two 2D plates in tandem (gap 0 and 0.1 c, stagger s = 1.5-5 c)
//! between side walls, against [`plates_flat_2d`]. The lead plate sits in
//! the aft plate's upwash and lifts more than 2π (8.52 at s 1.5); the aft
//! plate sits in the lead plate's downwash and lifts less (4.05).
//!
//! Findings (4 chordwise vortices; N 8/16/32):
//! - Point vortices give `cl_1 ≈ 2π + cl_2/(2s)` and `cl_2 ≈ 2π − cl_1/(2s)`,
//!   so the aft plate's relative loss `1 − cl_2/cl_1` times `s` tends to 1;
//!   it is 0.79, 0.82, 0.87 and 0.91 at s 1.5, 2, 3, 5 and 0.98 at s 20
//!   (the chord's finite size slows the approach). The row's "levels off
//!   within 5%" holds only from s 3 to 5 (5.2%); the test checks the limit.
//! - Richardson from N 16 and 32 is within 0.12% for every plate (the
//!   row's 0.2%); the aft plate converges from above, the lead from below
//!   at large stagger.
//! - A gap of 0.1 c changes the loads by less than 0.4%.

use std::f64::consts::PI;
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

const STAGGERS: [f64; 4] = [1.5, 2.0, 3.0, 5.0];

#[test]
fn tandem_plates_in_one_plane() {
    check_gap(0.0);
}

#[test]
fn tandem_plates_a_tenth_chord_apart() {
    check_gap(0.1);
}

/// Each plate against [`plates_flat_2d`] at the four staggers.
fn check_gap(g: f64) {
    println!("  g   stagger plate  ref cl_a   N 16     N 32    Richardson  loss*s");
    let mut scaled = Vec::new();
    for st in STAGGERS {
        let r = plates_flat_2d(&[(0.0, 0.0), (st, -g)], None, 200);
        let (l16, l32) = (lattice(st, g, 16, 4), lattice(st, g, 32, 4));
        let loss = (1.0 - r[1].0 / r[0].0) * st;
        for i in 0..2 {
            let (a16, a32) = (l16[i].0 / r[i].0, l32[i].0 / r[i].0);
            let rich = 2.0 * a32 - a16;
            println!(
                "{g:4} {st:6} {i:5} {:9.4} {a16:8.5} {a32:8.5} {rich:9.5} {loss:9.5}",
                r[i].0
            );
            assert!(a16 < a32 && a32 < 1.0, "{g} {st} {i}: {a16} {a32}");
            assert!((rich - 1.0).abs() < 2e-3, "{g} {st} {i}: {rich}");
        }
        // Upwash on the lead plate, downwash on the aft one.
        assert!(r[0].0 > 2.0 * PI && r[1].0 < 2.0 * PI, "{st}: {r:?}");
        scaled.push(loss);
    }
    assert!(
        scaled.windows(2).all(|w| w[1] > w[0] && w[1] < 1.0),
        "{scaled:?}"
    );
    // The point-vortex limit: loss * s -> 1.
    let r = plates_flat_2d(&[(0.0, 0.0), (20.0, -g)], None, 200);
    let far = (1.0 - r[1].0 / r[0].0) * 20.0;
    println!("loss*s at s 20: {far:.5}");
    assert!(far > scaled[3] && (far - 1.0).abs() < 0.03, "{far}");
}
