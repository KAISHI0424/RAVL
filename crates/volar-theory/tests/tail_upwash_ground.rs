//! T2086: the wing's pickup of the tail's upwash near the ground.
//!
//! The wing-tail pair of T2085 (flat AR 8 wing of chord 0.25, flat AR 4
//! tail of chord 0.2 and span 0.8 four wing chords behind at the same
//! height, full-span elevator hinged at 0.7 chord) over AVL's ground
//! plane at wing h/c 0.25 and 1 and in free air. A deflected elevator
//! lifts the tail; the tail's bound vortex upwashes the wing ahead and
//! lifts it too. The pickup is the wing's lift change over the tail's,
//! from AVL's surface loads at elevator ±1° (α = 0).
//!
//! Theory: the tail as one horseshoe of the same lift (uniform
//! circulation on its quarter-chord line, trailing legs aft,
//! `analytic::horseshoe_upwash`) and, over the ground, its image of
//! opposite circulation; the upwash at the wing's three-quarter chord
//! line is a section-angle change in the image lifting line
//! (`analytic::ground_lifting_line`) with the combined section slope
//! (the 2D plate over the same ground, line at AR/k, lift scaled by k).
//!
//! Findings:
//! - In free air the wing gains 0.0461 of the tail's lift change; the
//!   one-horseshoe model gives 0.0516 (12% high: the tail's real load
//!   falls off towards its tips, so less of it sits near the wing's
//!   middle).
//! - The ground almost cancels the pickup: ×0.480 of free air at h/c 1
//!   and ×0.061 at 0.25. The image horseshoe, only `2h` below, cancels
//!   most of the tail's upwash at the wing. The model's ratios, ×0.495
//!   and ×0.064, are within 3% and 5%; its absolute pickup is 15% and
//!   17% high (the row's 20% holds at h/c 1).
//! - So near the ground the tail's elevator power reaches the wing
//!   much less, which is why T2085's pair gains less `CL_δe` than the
//!   tail alone.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_lifting_line, horseshoe_upwash, plate_flap_2d};

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const X_T: f64 = 1.0;
const NC: usize = 8;

/// AVL's wing lift change over the tail's per elevator deflection at
/// α = 0, ground `hc` wing chords below (None: free air).
fn avl(hc: Option<f64>) -> f64 {
    let header = match hc {
        Some(h) => format!("1 1 {}", -h * C_W),
        None => "1 0 0.0".to_string(),
    };
    let control = "CONTROL\nelevator 1.0 0.7 0.0 0.0 0.0 1.0\n";
    let text = format!(
        "WT\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n\
         SURFACE\nWing\n{NC} 0.0 24 -2.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n\
         SURFACE\nTail\n{NC} 0.0 12 -2.0\nSECTION\n{X_T} 0.0 0.0 {C_T} 0.0\n{control}\
         SECTION\n{X_T} {} 0.0 {C_T} 0.0\n{control}",
        2.0 * C_W,
        0.25 * C_W,
        B_T / 2.0
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |d: f64| {
        let op = OperatingPoint {
            alpha: 0.0,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![d],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &[]).unwrap();
        (s.surfaces[0].cl, s.surfaces[1].cl)
    };
    let (p, m) = (at(1.0), at(-1.0));
    (p.0 - m.0) / (p.1 - m.1)
}

/// The model's pickup, ground `hc` wing chords below (None: free air).
fn model(hc: Option<f64>) -> f64 {
    let (a, b) = (
        [X_T + C_T / 4.0, -B_T / 2.0, 0.0],
        [X_T + C_T / 4.0, B_T / 2.0, 0.0],
    );
    let zi = hc.map(|h| -2.0 * h * C_W);
    // Upwash per unit tail circulation (V = 1) at the wing's 3/4 chord;
    // the wing's span is 2, so y = η.
    let w = |eta: f64| {
        let p = [0.75 * C_W, eta, 0.0];
        let own = horseshoe_upwash(a, b, p);
        own - zi.map_or(0.0, |z| {
            horseshoe_upwash([a[0], a[1], z], [b[0], b[1], z], p)
        })
    };
    let img = hc.map(|h| (-h, -1.0));
    let e = 1e-3;
    let zeros = [0.0; NC];
    let k = (plate_flap_2d(&zeros, 0.0, e, img) - plate_flap_2d(&zeros, 0.0, -e, img))
        / (2.0 * e)
        / (2.0 * PI);
    let ar = 2.0 / C_W;
    let hb = hc.map_or(1e6, |h| h * C_W / 2.0);
    let dcl = k * ground_lifting_line(|_| 1.0, ar / k, hb, w, 200).0;
    // Wing lift dCL q S_w (q = 1/2, S_w = 2 C_W) over the tail's Γ B_T.
    dcl * 0.5 * 2.0 * C_W / B_T
}

#[test]
fn wing_pickup_of_tail_upwash_near_the_ground() {
    let (free, free_model) = (avl(None), model(None));
    println!("free air: pickup AVL {free:.5}, model {free_model:.5}");
    assert!((free - 0.04609).abs() < 2e-5 && (free_model - 0.05160).abs() < 2e-5);
    // (h/c, AVL pickup, AVL ratio, model ratio)
    let want = [
        (0.25, 0.00281, 0.0610, 0.0640),
        (1.0, 0.02213, 0.4802, 0.4952),
    ];
    for (hc, w_g, w_ratio, w_model) in want {
        let (g, m) = (avl(Some(hc)), model(Some(hc)));
        println!(
            "h/c {hc}: pickup AVL {g:.5} (x{:.4} of free air), model {m:.5} (x{:.4})",
            g / free,
            m / free_model
        );
        assert!((g - w_g).abs() < 2e-5, "h/c {hc}: {g}");
        assert!(
            (g / free - w_ratio).abs() < 5e-4 && (m / free_model - w_model).abs() < 5e-4,
            "h/c {hc}"
        );
        assert!(
            ((m / free_model) / (g / free) - 1.0).abs() < 0.06,
            "h/c {hc}"
        );
        if hc == 1.0 {
            // The row: the model's pickup within 20% of AVL's.
            assert!((m / g - 1.0).abs() < 0.2, "{m} {g}");
        }
    }
}
