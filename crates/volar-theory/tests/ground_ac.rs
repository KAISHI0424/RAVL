//! T2032: the aerodynamic centre's shift in ground effect on AVL's
//! lattice, against the 2D flat plate over the ground.
//!
//! Flat rectangular half wings (y symmetry, span 2, AR 1 to 16, 4 and 8
//! chordwise vortices, 24 cosine strips per side) at h/c = 0.1, 0.25,
//! 0.5 and 1 above AVL's `IZsym = 1` ground plane and in free air, with
//! the moment reference at the leading edge: `x_ac/c = −Cm/CL` at
//! α = 0.05. Near the plane AVL's loads have a part in α² (T2038), so
//! this is the centre of the whole load at that α, not exactly
//! `−Cm_α/CL_α`: at h/c = 0.1 on AR 8 it is 0.3073 c at α = 0.05 and
//! 0.3007 c at α = 0.001; from h/c = 0.25 up the two differ by 1e-3 c.
//!
//! Theory: the 2D plate in ground effect with the same chordwise lattice
//! (`analytic::ground_flat_plate_2d`): `x_ac/c = 1/4 − cm_α/cl_α`. The
//! images below the plate slow the flow under its rear part less than
//! under its front, so the centre moves aft as the ground nears (Katz &
//! Plotkin §5.6).
//!
//! Findings:
//! - In free air the lattice's centre is ahead of the quarter chord on a
//!   low-aspect-ratio wing (0.167 c at AR 1, 0.242 c at AR 8, 0.246 c at
//!   AR 16), as lifting-surface theory says.
//! - Its aft shift near the ground follows the 2D plate: at AR 8 and 16
//!   from h/c = 0.25 up the shift is 1.04 to 1.10 times the 2D shift
//!   (0.039 against 0.035 c at h/c = 0.25), and the centre is within
//!   0.01 c of the 2D value. At h/c = 0.1 the lattice shifts 1.2 times
//!   as far at α = 0.05 (1.08 times at α = 0.001). At AR 1 the shift is
//!   0.90 of the 2D shift
//!   at h/c = 0.1, falling to 0.35 at h/c = 1.
//! - The shift is converged at 4 chordwise vortices (within 1e-3 c).

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::ground_flat_plate_2d;

const ARS: [f64; 5] = [1.0, 2.0, 4.0, 8.0, 16.0];
const HC: [f64; 4] = [0.1, 0.25, 0.5, 1.0];

/// `x_ac/c` of a flat rectangular half wing, `h` above the ground.
fn xac(ar: f64, nc: usize, h: Option<f64>) -> f64 {
    let (iz, zsym) = h.map_or((0, 0.0), |g| (1, -g));
    let c = 2.0 / ar;
    let text = format!(
        "W\n0.0\n1 {iz} {zsym}\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n{nc} 1.0 24 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let l = solve(&f, &mesh, &op, &[]).unwrap().totals.loads;
    -l.cm.y / l.cl
}

#[test]
fn ground_moves_the_aerodynamic_centre_aft_as_in_2d() {
    for (a, &ar) in ARS.iter().enumerate() {
        let free = xac(ar, 8, None);
        assert!((xac(ar, 4, None) - free).abs() < 1e-3);
        assert!(free < 0.25, "{free}");
        let mut last = f64::INFINITY;
        let mut last_ratio = f64::INFINITY;
        for &hc in &HC {
            let x = xac(ar, 8, Some(hc * 2.0 / ar));
            let x4 = xac(ar, 4, Some(hc * 2.0 / ar));
            let (cla, cma, _) = ground_flat_plate_2d(hc, 8);
            let x2 = 0.25 - cma / cla;
            let ratio = (x - free) / (x2 - 0.25);
            println!(
                "AR {ar} h/c {hc}: free {free:.4}, ground {x:.4} (nc 4 {x4:.4}), \
                 2D {x2:.4}; shift ratio {ratio:.4}"
            );
            assert!((x4 - x).abs() < 1e-3, "{x4} {x}");
            // Aft, and further aft closer to the ground.
            let shift = x - free;
            assert!(shift > 0.0 && shift < last, "{shift} {last}");
            last = shift;
            if ar >= 8.0 && hc >= 0.25 {
                assert!((x - x2).abs() < 0.01, "{x} {x2}");
                assert!(ratio > 1.0 && ratio < 1.11, "{ratio}");
            }
            if a == 0 {
                // The shift falls below the 2D one, more with height.
                assert!(ratio < last_ratio && ratio > 0.3, "{ratio} {last_ratio}");
            }
            last_ratio = ratio;
            if ar >= 8.0 && hc < 0.2 {
                assert!(ratio > 1.15 && ratio < 1.25, "{ratio}");
            }
        }
    }
}
