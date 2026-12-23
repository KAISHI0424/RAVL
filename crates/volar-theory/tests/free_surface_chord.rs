//! T2034: a wing under a free surface along the chord, against the 2D
//! plate under a free surface.
//!
//! Flat rectangular half wings (y symmetry, span 2, AR 1 to 16, 4 and 8
//! chordwise vortices, 24 cosine strips per side) at depths h/c = 0.25,
//! 0.5, 1 and 2 below AVL's `IZsym = −1` plane (a constant-pressure
//! plane: a free surface at infinite Froude number), at α = 0.05: the CL
//! over its free-air value and `x_ac/c = −Cm/CL` about the leading edge.
//!
//! Theory: the 2D plate under the surface with the same chordwise
//! lattice (`analytic::free_surface_flat_plate_2d`, gain `k₂(h/c)` on
//! `2π`, `x_ac/c = 1/4 − cm_α/cl_α`), put into the lifting line whose
//! trailing legs have same-sign images
//! (`analytic::free_surface_lifting_line_loads`, new) as its section
//! slope, as T2030 does over the ground.
//!
//! Findings:
//! - The surface takes lift: CL is 0.69 of free air at h/c = 0.25 on AR
//!   4 to 16 and 0.81 on AR 1.
//! - The combined estimate is within 2.4% from AR 4 to 16 at every depth,
//!   and 3.8% at AR 1. The 2D plate alone, without the trailing images,
//!   is 6-7% high at AR 8. At α = 0.05 AVL's ratio holds a second-order
//!   part (−2.0% of the lift at AR 8, h/c = 0.25, T2038): the plane above
//!   the wing slows the flow there as the ground does from below. On the
//!   lift slope ratio the estimate is within 0.5% from AR 8 up.
//! - The aerodynamic centre moves forward: at AR 8 and 16 within 0.01 c
//!   of the 2D plate's centre, the shift 0.96 to 1.1 times the 2D shift.
//!   On AR 1 it is 0.77 of the 2D shift at h/c = 0.25.
//! - Converged at 4 chordwise vortices (CL ratio within 1e-3, centre
//!   within 1e-3 c).

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    free_surface_flat_plate_2d, free_surface_lifting_line_loads, ground_lifting_line_loads,
};

const ARS: [f64; 4] = [1.0, 4.0, 8.0, 16.0];
const HC: [f64; 4] = [0.25, 0.5, 1.0, 2.0];

/// `(CL, x_ac/c)` of a flat rectangular half wing, `h` below the surface.
fn rect(ar: f64, nc: usize, h: Option<f64>) -> (f64, f64) {
    let (iz, zsym) = h.map_or((0, 0.0), |g| (-1, g));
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
    (l.cl, -l.cm.y / l.cl)
}

#[test]
fn free_surface_along_the_chord() {
    for &ar in &ARS {
        let (cl0, x0) = rect(ar, 8, None);
        let (cl04, x04) = rect(ar, 4, None);
        let far = ground_lifting_line_loads(|_| 1.0, ar, 1e6, |_| 1.0, 400).0;
        let mut last = 0.0;
        for &hc in &HC {
            let h = Some(hc * 2.0 / ar);
            let (cl, x) = rect(ar, 8, h);
            let (cl4, x4) = rect(ar, 4, h);
            let (a, m, _) = free_surface_flat_plate_2d(hc, 8);
            let k = a / (2.0 * PI);
            let theory =
                k * free_surface_lifting_line_loads(|_| 1.0, ar / k, hc / ar, |_| 1.0, 400).0 / far;
            let (r, x2) = (cl / cl0, 0.25 - m / a);
            let gap = r / theory - 1.0;
            let shift = (x - x0) / (x2 - 0.25);
            println!(
                "AR {ar} h/c {hc}: CL ratio {r:.4} (nc 4 {:.4}), theory {theory:.4} \
                 (2D {k:.4}), gap {gap:.4}; x_ac {x:.4} (free {x0:.4}), 2D {x2:.4}, shift ratio {shift:.4}",
                cl4 / cl04
            );
            // Less lift, less so deeper; the centre moves forward.
            assert!(r < 1.0 && r > last, "{r} {last}");
            last = r;
            assert!(x < x0 && x2 < 0.25, "{x} {x0} {x2}");
            assert!(gap.abs() < if ar < 2.0 { 0.04 } else { 0.025 }, "{gap}");
            assert!((cl4 / cl04 - r).abs() < 1e-3, "{}", cl4 / cl04);
            assert!(((x4 - x04) - (x - x0)).abs() < 1e-3, "{x4} {x}");
            if ar >= 8.0 {
                assert!((x - x2).abs() < 0.01, "{x} {x2}");
                assert!(shift > 0.95 && shift < 1.1, "{shift}");
            }
            if ar == 8.0 && hc <= 1.0 {
                assert!(k / r - 1.0 > 0.05, "2D alone {k} {r}");
            }
        }
    }
}
