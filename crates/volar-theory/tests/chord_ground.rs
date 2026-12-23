//! T2030: the chord-dominated ground effect on AVL's vortex lattice.
//!
//! Flat rectangular half wings (y symmetry, span 2, AR 1, 2, 4 and 8,
//! 4 and 8 chordwise vortices, 24 cosine strips per side) at h/c = 0.1,
//! 0.25, 0.5 and 1 above AVL's `IZsym = 1` ground plane, at α = 0.05: the
//! CL over its free-air value. Near the plane AVL's lift is not linear
//! in α (T2038): at α = 0.05 the ratio holds a second-order part that is
//! −4.8% of the lift at AR 8 and h/c = 0.25.
//!
//! Theory: the 2D flat plate in ground effect with the same chordwise
//! lattice (`analytic::ground_flat_plate_2d`, gain `k₂(h/c)` on the
//! section slope `2π`), put into the lifting line with the wing's ground
//! image (`analytic::ground_lifting_line`, h/b = (h/c)/AR) as its section
//! slope `a₀ = 2π k₂`. With the solver's chord normalised to the mean,
//! a section slope `k a₀` is the lifting line at aspect ratio `AR/k`
//! with the CL scaled by `k`. The free-air reference is the same lifting
//! line far from the ground.
//!
//! Findings:
//! - The chordwise images set the effect close to the ground: at AR 4
//!   and h/c = 0.25 the 2D gain is 52%, the trailing-vortex images' gain
//!   23%, and AVL's 64%.
//! - The combined estimate is within 5% of AVL's CL ratio at AR 4 for
//!   h/c ≥ 0.25 (1.723 against 1.641 at 0.25), but it overstates the
//!   gain itself by 11-14% there, and by 25-47% at AR 1. At AR 4 to 8
//!   most of that is AVL's second-order lift, which this linear estimate
//!   leaves out: AVL's lift slope ratio is within 1.5% of the estimate
//!   (T2038). At AR 1 and 2 the estimate's own error remains (2-9% of the
//!   lift slope ratio).
//! - AVL's ground effect is converged in the chordwise count already at
//!   4 vortices for h/c ≥ 0.25 (within 0.03% of 8); at h/c = 0.1 it
//!   moves up to 1.7%.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_flat_plate_2d, ground_lifting_line};

const ARS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];
const HC: [f64; 4] = [0.1, 0.25, 0.5, 1.0];

/// CL of a flat rectangular half wing at α = 0.05, `h` above the ground.
fn rect(ar: f64, nc: usize, h: Option<f64>) -> f64 {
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
    solve(&f, &mesh, &op, &[]).unwrap().totals.loads.cl
}

/// Lifting line with the wing's image and section slope `2π k`.
fn ll(ar: f64, k: f64, hb: f64) -> f64 {
    k * ground_lifting_line(|_| 1.0, ar / k, hb, |_| 1.0, 400).0
}

/// `(AVL ratio, theory ratio, 2D gain factor, image lifting line ratio)`
/// per AR and h/c.
fn table(nc: usize) -> Vec<Vec<(f64, f64, f64, f64)>> {
    ARS.iter()
        .map(|&ar| {
            let free = rect(ar, nc, None);
            HC.iter()
                .map(|&hc| {
                    let g = rect(ar, nc, Some(hc * 2.0 / ar));
                    let k2 = ground_flat_plate_2d(hc, nc).0 / (2.0 * PI);
                    let hb = hc / ar;
                    let far = ll(ar, 1.0, 1e6);
                    (g / free, ll(ar, k2, hb) / far, k2, ll(ar, 1.0, hb) / far)
                })
                .collect()
        })
        .collect()
}

#[test]
fn chord_dominated_ground_effect() {
    let t4 = table(4);
    let t8 = table(8);
    let gap = |r: &(f64, f64, f64, f64)| (r.0 - 1.0) / (r.1 - 1.0) - 1.0;
    for (a, ar) in ARS.iter().enumerate() {
        for (h, hc) in HC.iter().enumerate() {
            let r = t8[a][h];
            println!(
                "AR {ar} h/c {hc}: AVL {:.4} (nc 4 {:.4}), theory {:.4} (2D {:.4}, \
                 image LL {:.4}); gain gap {:.4}",
                r.0,
                t4[a][h].0,
                r.1,
                r.2,
                r.3,
                gap(&r)
            );
            // Ground effect raises the lift; the estimate overstates the gain.
            assert!(r.0 > 1.0 && r.1 > r.0, "{r:?}");
            assert!(gap(&r) > -0.48 && gap(&r) < -0.08, "{}", gap(&r));
            // Chordwise convergence.
            let conv = (t4[a][h].0 / r.0 - 1.0).abs();
            assert!(conv < if *hc > 0.2 { 1e-3 } else { 0.02 }, "{conv}");
        }
    }
    // AR 4, h/c >= 0.25: CL ratio within 5%; the 2D gain dominates.
    for r in &t8[2][1..] {
        assert!((r.0 / r.1 - 1.0).abs() < 0.05, "{r:?}");
    }
    assert!(
        t8[2][1].2 - 1.0 > 2.0 * (t8[2][1].3 - 1.0),
        "{:?}",
        t8[2][1]
    );
    // The gain gap shrinks with AR for h/c >= 0.5.
    for h in 2..HC.len() {
        let g: Vec<f64> = t8.iter().map(|row| gap(&row[h]).abs()).collect();
        assert!(g.windows(2).all(|w| w[1] < w[0]), "{g:?}");
    }
}
