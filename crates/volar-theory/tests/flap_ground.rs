//! T2055: a plain flap near the ground, to second order.
//!
//! The 2D plate of T462 (chord 1, 8 equally spaced chordwise vortices, a
//! full-span `CONTROL` hinged at 0.7 chord on a wing from AVL's
//! `IYsym = 1` plane to a wall at y = 1 and on the far wall's image
//! pairs) over AVL's ground plane at h/c 0.1, 0.25 and 1, at α = 0 and
//! 3° with the flap at ±2° and 10°. From these: `cl_δ` (odd part at
//! ±2°), the second-order part `cl_δδ` (even part) and the cross term
//! `cl_αδ` (the change of the odd part between α = 0 and 3°).
//!
//! Theory: `analytic::plate_flap_2d` (new), fed with AVL's control gains
//! (`control_gain`: 0.4 on the panel the hinge cuts, 1 behind it, T481).
//! AVL superposes control sensitivities solved on the undeflected
//! normals, so its circulation is linear in δ (no `u δ` tangency term);
//! only the local-velocity force makes the lift quadratic. Against it,
//! `analytic::plate_normals_2d` with the panels really turned by
//! `g_i δ`, as a camber line or incidence is (T2047, T2053).
//!
//! Findings:
//! - AVL equals the linear-circulation model: within 1e-4 with 16 side
//!   pairs at every case, within 3e-6 with 64 (theory-slow). In free air
//!   its lift is exactly linear in δ at α = 0 (10° gives 5 times 2°),
//!   and the model holds there too once the side-wall gap is
//!   extrapolated (theory-slow).
//! - Near the ground the flap's second-order lift is smaller than a
//!   real deflection's: `cl_δδ` is 0.60 of the turned-panel model's at
//!   h/c 0.1, 0.56 at 0.25 and 0.51 at 1 (the missing tangency term). A
//!   flap and a camber line with the same slopes differ in AVL near an
//!   image plane, though not in free air.
//! - Flap and α interact near the ground: `cl_αδ` is −47.2 per rad² at
//!   h/c 0.1, −11.7 at 0.25 and −2.17 at 1, so `cl_δ` falls by 29%, 11%
//!   and 2.8% from α = 0 to 3° (the turned-panel model's cross term is
//!   larger still: −54.5, −14.9, −3.12). Flap power taken at α = 0 near
//!   the ground overstates it at the operating α.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{plate_flap_2d, plate_normals_2d};

const NC: usize = 8;

/// The plate's cl at `alpha` and flap `d` (degrees), ground `hc` below
/// (None: no ground plane), and its panels' control gains.
fn run(hc: Option<f64>, pairs: u32, alpha: f64, d: f64) -> (f64, Vec<f64>) {
    let sec = |y: f64, m: u32| {
        format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nCONTROL\nflap 1.0 0.7 0.0 0.0 0.0 1.0\n")
    };
    let surf = |name: &str, y0: f64, y1: f64, m: u32| {
        format!(
            "SURFACE\n{name}\n{NC} 0.0\nCOMPONENT\n1\n{}{}",
            sec(y0, m),
            sec(y1, m)
        )
    };
    let header = match hc {
        Some(h) => format!("1 1 {}", -h),
        None => "1 0 0.0".to_string(),
    };
    let text = format!(
        "G\n0.0\n{header}\n1.0 1.0 2.0\n0.25 0.0 0.0\n{}{}",
        surf("Test", 0.0, 1.0, 1),
        surf("Images", 1.0, 1.0 + 2.0 * f64::from(pairs), 2 * pairs)
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    assert_eq!(f.surfaces[0].name, "Test");
    let gains = mesh.vortices[..NC]
        .iter()
        .map(|v| v.control_gain[0])
        .collect();
    let op = OperatingPoint {
        alpha: alpha.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![d],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    (solve(&f, &mesh, &op, &[]).unwrap().surfaces[0].cl, gains)
}

const CASES: [(f64, f64); 5] = [
    (0.0, 2.0),
    (0.0, -2.0),
    (0.0, 10.0),
    (3.0, 2.0),
    (3.0, -2.0),
];

/// (cl_δ, cl_δδ, cl_αδ) per radian from cl at CASES.
fn parts(cl: &[f64]) -> [f64; 3] {
    let (d, a) = (2f64.to_radians(), 3f64.to_radians());
    let odd0 = (cl[0] - cl[1]) / (2.0 * d);
    let odd3 = (cl[3] - cl[4]) / (2.0 * d);
    [odd0, (cl[0] + cl[1]) / (2.0 * d * d), (odd3 - odd0) / a]
}

fn check(pairs: u32, tol: f64) -> Vec<[[f64; 3]; 3]> {
    let mut out = Vec::new();
    for hc in [0.1, 0.25, 1.0] {
        let img = Some((-hc, -1.0));
        let (_, gains) = run(Some(hc), pairs, 0.0, 0.0);
        let mut avl = Vec::new();
        let mut model = Vec::new();
        let mut geo = Vec::new();
        for (al, d) in CASES {
            let (c, _) = run(Some(hc), pairs, al, d);
            let m = plate_flap_2d(&gains, d.to_radians(), al.to_radians(), img);
            let turned: Vec<f64> = gains.iter().map(|g| g * d.to_radians()).collect();
            geo.push(plate_normals_2d(&turned, al.to_radians(), img));
            assert!((c / m - 1.0).abs() < tol, "h/c {hc} a {al} d {d}: {c} {m}");
            avl.push(c);
            model.push(m);
        }
        let (pa, pm, pg) = (parts(&avl), parts(&model), parts(&geo));
        println!(
            "h/c {hc} N {pairs}: cl_d {:.4} ({:.4}), cl_dd {:.4} ({:.4}, turned {:.4}), \
             cl_ad {:.3} ({:.3}, turned {:.3})",
            pa[0], pm[0], pa[1], pm[1], pg[1], pa[2], pm[2], pg[2]
        );
        out.push([pa, pm, pg]);
    }
    out
}

#[test]
fn flap_near_the_ground() {
    let rows = check(16, 1e-4);
    // (cl_δδ over the turned model's, cl_αδ, cl_δ drop from α 0 to 3°)
    let want = [
        (0.601, -47.23, 0.293),
        (0.557, -11.70, 0.114),
        (0.508, -2.174, 0.028),
    ];
    for ([pa, _, pg], (share, cross, drop)) in rows.iter().zip(want) {
        let r = pa[1] / pg[1];
        assert!(pa[1] < 0.0 && pg[1] < 0.0, "{pa:?} {pg:?}");
        assert!((r - share).abs() < 0.01, "cl_dd share {r}");
        assert!((pa[2] / cross - 1.0).abs() < 0.03, "cl_ad {}", pa[2]);
        let fall = -pa[2] * 3f64.to_radians() / pa[0];
        assert!((fall - drop).abs() < 0.005, "cl_d fall {fall}");
        // The turned panels' cross term is larger too.
        assert!(pg[2] < pa[2], "{pg:?} {pa:?}");
    }
    // Free air, α = 0: AVL's flap lift is linear in δ.
    let c2 = run(None, 16, 0.0, 2.0).0;
    let c10 = run(None, 16, 0.0, 10.0).0;
    assert!((c10 / c2 - 5.0).abs() < 1e-12, "{c2} {c10}");
}

#[cfg(feature = "theory-slow")]
#[test]
fn flap_near_the_ground_64_pairs() {
    check(64, 3e-6);
    // Free air: Richardson in 1/N from 16 and 64 pairs (gap about
    // 0.25/N, T460) against the model.
    let (_, gains) = run(None, 16, 0.0, 0.0);
    for (al, d) in CASES {
        let (c16, c64) = (run(None, 16, al, d).0, run(None, 64, al, d).0);
        let rich = (4.0 * c64 - c16) / 3.0;
        let m = plate_flap_2d(&gains, d.to_radians(), al.to_radians(), None);
        assert!((rich / m - 1.0).abs() < 3e-5, "a {al} d {d}: {rich} {m}");
    }
}
