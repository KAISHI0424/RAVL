//! T484: AVL's `CLAF` lift-slope factor. `CSPACER` moves each control
//! point with `CLAF` (`volar_geom::spacing::cspacer`), so a section with
//! `CLAF k` should behave like a 2D plate of lift slope `2π k`. The T460
//! tunnel (chord 1, from AVL's `IYsym = 1` plane to a side wall at y = 1,
//! N image pairs of the far wall to y = 1 + 2N, cosine chordwise spacing)
//! with `CLAF` 0.8 to 1.1 against [`lumped_plate_lift_slope`] on the moved
//! control points; slopes from α = ±1e-4 rad.
//!
//! Findings:
//! - The lumped-vortex plate with the moved control points is not exactly
//!   `2π k`: 0.8090, 0.9067, 1.0878 at nc 1 for k 0.8, 0.9, 1.1 (1.1% off
//!   at 0.8), 0.8010, 0.9007, 1.0987 at nc 4, 0.8003, 0.9002, 1.0996 at
//!   nc 8: the error (1.1%, 0.12%, 0.034% at k 0.8) falls faster than
//!   `1/nc`, roughly as `1/nc²` from nc 4 on. `CLAF 1` is exact for any nc.
//! - The lattice tends to that model: its ratio to it is 0.987-0.984,
//!   0.994-0.991, 0.997-0.996 at N 16, 32, 64 (the side walls' gap,
//!   proportional to the lift slope). Richardson in `1/N` from 32 and 64
//!   is within 1.4e-6 to 2.5e-5, growing with k and the same for nc 1 and
//!   4 within 1.2e-6: a spanwise effect of the wall images, not of
//!   `CLAF`. The row's 1e-6 holds only at k 0.8; as in T460 (Richardson
//!   within 1e-4 there) the higher-order span terms stay.
use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_geom::spacing::cspacer;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lumped_plate_lift_slope;

fn tunnel(claf: f64, n: u32, nc: u32) -> String {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nCLAF\n{claf}\n");
    format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}SURFACE\nImages\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
        sec(0.0, 1),
        sec(1.0, 1),
        sec(1.0, 2 * n),
        sec(1.0 + 2.0 * f64::from(n), 2 * n)
    )
}

fn cl_alpha(claf: f64, n: u32, nc: u32) -> f64 {
    let f = parse_avl(&tunnel(claf, n, nc)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |a: f64| {
        let op = OperatingPoint {
            alpha: a,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap().surfaces[0].cl
    };
    let h = 1e-4;
    (at(h) - at(-h)) / (2.0 * h.sin())
}

#[test]
fn claf_0_8() {
    check(0.8);
}

#[test]
fn claf_0_9() {
    check(0.9);
}

#[test]
fn claf_1() {
    check(1.0);
}

#[test]
fn claf_1_1() {
    check(1.1);
}

/// The lattice against the moved-control-point plate at nc 1 and 4.
fn check(claf: f64) {
    let mut rich = Vec::new();
    for nc in [1u32, 4] {
        let c = cspacer(nc as usize, 1.0, claf);
        let m = lumped_plate_lift_slope(&c.vortex, &c.control);
        let v: Vec<f64> = [16u32, 32, 64]
            .iter()
            .map(|&n| cl_alpha(claf, n, nc) / m)
            .collect();
        let r = 2.0 * v[2] - v[1] - 1.0;
        println!(
            "CLAF {claf} nc {nc}: model/2pi {:.6}, lattice/model N 16/32/64 {v:.6?}, Richardson {r:.2e}",
            m / (2.0 * PI)
        );
        // Converging from below as 1/N.
        assert!(v[0] < v[1] && v[1] < v[2] && v[2] < 1.0, "{v:?}");
        let q = (1.0 - v[1]) / (1.0 - v[2]);
        assert!(q > 1.9 && q < 2.1, "{claf} {nc}: 1/N, {q}");
        assert!(r.abs() < 3e-5, "{claf} {nc}: {r}");
        // The model: 2 pi k exactly for CLAF 1, else off by less than 1.2% nc^-1.5.
        let off = m / (2.0 * PI * claf) - 1.0;
        if claf == 1.0 {
            assert!(off.abs() < 1e-12, "{off}");
        } else {
            assert!(
                off.abs() > 0.0 && off.abs() < 0.012 / f64::from(nc).powf(1.5),
                "{claf} {nc}: {off}"
            );
        }
        rich.push(r);
    }
    // The leftover is a span effect: the same for nc 1 and 4.
    assert!((rich[0] - rich[1]).abs() < 2e-6, "{rich:?}");
}
