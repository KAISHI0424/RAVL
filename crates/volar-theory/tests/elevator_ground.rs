//! T2085: elevator power near the ground.
//!
//! A wing-tail pair over AVL's ground plane (`IYsym` 1, `IZsym` 1) at
//! wing h/c 0.25 and 1 and in free air: a flat rectangular AR 8 wing
//! (span 2, chord 0.25) and, 4 wing chords behind at the same height, a
//! flat AR 4 tail (span 0.8, chord 0.2) with a full-span elevator hinged
//! at 0.7 chord; 8 equally spaced chordwise vortices on each, 24 and 12
//! strips per half. `CL_δe` and `Cm_δe` (about the wing's quarter chord)
//! from AVL's control sensitivities at α = 0, and their gains over free
//! air; the same for the tail alone.
//!
//! Theory: the tail alone at its own height in the combined image-line
//! model (T2030, T2077): the 2D plate over the same ground
//! (`analytic::plate_flap_2d`, the tail's own control gains) sets the
//! section slope `k 2π` and `τ = cl_δ/cl_α`; the image lifting line
//! (`analytic::ground_lifting_line`) at AR/k carries them to the tail.
//!
//! Findings:
//! - In free air `CL_δe` is 0.7915 per radian with the wing, 0.7599 for
//!   the tail alone: the tail's lift upwashes the wing ahead and adds 4%.
//!   The model's free-air tail lift is 6% above the lattice's (the
//!   lifting line on an AR 4 tail and the hinge's chordwise
//!   discretisation, as T432).
//! - The ground raises the tail-alone elevator power ×1.406 at h/c 0.25
//!   and ×1.066 at 1; the combined model gives ×1.425 and ×1.074 (1.3%
//!   and 0.7% high).
//! - With the wing, `CL_δe` gains less (×1.354 and ×1.045): the ground's
//!   images cut the wing's pickup of the tail's upwash. `Cm_δe`, which
//!   the tail's own lift sets, gains as the tail alone (×1.403, ×1.067).
//!   The tail-alone model is 2.8% above the pair's `CL_δe` gain at h/c 1
//!   (the row's 10% holds) and 5.3% at 0.25.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_lifting_line, plate_flap_2d};

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const NC: usize = 8;

/// AVL's `(CL_δe, Cm_δe)` per radian at α = 0, ground `hc` wing chords
/// below (None: free air), with or without the wing, and the gains of
/// an elevator strip.
fn run(hc: Option<f64>, with_wing: bool) -> (f64, f64, Vec<f64>) {
    let header = match hc {
        Some(h) => format!("1 1 {}", -h * C_W),
        None => "1 0 0.0".to_string(),
    };
    let wing = format!(
        "SURFACE\nWing\n{NC} 0.0 24 -2.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n"
    );
    let control = "CONTROL\nelevator 1.0 0.7 0.0 0.0 0.0 1.0\n";
    let xt = 4.0 * C_W;
    let tail = format!(
        "SURFACE\nTail\n{NC} 0.0 12 -2.0\nSECTION\n{xt} 0.0 0.0 {C_T} 0.0\n{control}\
         SECTION\n{xt} {} 0.0 {C_T} 0.0\n{control}",
        B_T / 2.0
    );
    let text = format!(
        "WT\n0.0\n{header}\n{} {C_W} 2.0\n{} 0.0 0.0\n{}{tail}",
        2.0 * C_W,
        0.25 * C_W,
        if with_wing { wing.as_str() } else { "" }
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let gains: Vec<f64> = mesh
        .vortices
        .chunks(NC)
        .map(|s| s.iter().map(|v| v.control_gain[0]).collect::<Vec<_>>())
        .find(|g| g.iter().any(|x| *x != 0.0))
        .unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let t = solve(&f, &mesh, &op, &[]).unwrap().totals;
    let per_rad = 1f64.to_radians().recip();
    (
        t.derivs.d[0].cl * per_rad,
        t.derivs.d[0].cm.y * per_rad,
        gains,
    )
}

/// The tail's lift per radian of elevator in the combined model, ground
/// `hc` wing chords below (None: free air), on the tail's own area.
fn tail_model(gains: &[f64], hc: Option<f64>) -> f64 {
    let img = hc.map(|h| (-h * C_W / C_T, -1.0));
    let e = 1e-3;
    let cla = (plate_flap_2d(gains, 0.0, e, img) - plate_flap_2d(gains, 0.0, -e, img)) / (2.0 * e);
    let cld = (plate_flap_2d(gains, e, 0.0, img) - plate_flap_2d(gains, -e, 0.0, img)) / (2.0 * e);
    let (k, tau) = (cla / (2.0 * PI), cld / cla);
    let ar = B_T / C_T;
    let hb = hc.map_or(1e6, |h| h * C_W / B_T);
    k * ground_lifting_line(|_| 1.0, ar / k, hb, |_| tau, 200).0
}

#[test]
fn elevator_power_near_the_ground() {
    let (cl0, cm0, gains) = run(None, true);
    let (tl0, tm0, tg) = run(None, false);
    assert_eq!(gains, tg);
    let model0 = tail_model(&gains, None);
    assert!(
        (cl0 - 0.79151).abs() < 1e-4 && (tl0 - 0.75990).abs() < 1e-4,
        "{cl0} {tl0}"
    );
    assert!(
        (cm0 + 3.13251).abs() < 1e-4 && (tm0 + 3.14439).abs() < 1e-4,
        "{cm0} {tm0}"
    );
    assert!((model0 * B_T * C_T / (2.0 * C_W) - 0.80800).abs() < 1e-4);
    // (h/c, CL_δe gain, Cm_δe gain, tail-alone CL and Cm gains, model)
    let want = [
        (0.25, 1.3536, 1.4030, 1.4060, 1.3978, 1.4247),
        (1.0, 1.0451, 1.0669, 1.0663, 1.0639, 1.0742),
    ];
    println!(
        "free air: CL_de {cl0:.5} Cm_de {cm0:.5}; tail alone {tl0:.5} {tm0:.5}; model {:.5}",
        model0 * B_T * C_T / (2.0 * C_W)
    );
    for (hc, w_cl, w_cm, w_tl, w_tm, w_model) in want {
        let (cl, cm, _) = run(Some(hc), true);
        let (tl, tm, _) = run(Some(hc), false);
        let model = tail_model(&gains, Some(hc)) / model0;
        println!(
            "h/c {hc}: CL_de gain {:.4}, Cm_de gain {:.4}; tail alone {:.4} {:.4}; model {model:.4}",
            cl / cl0,
            cm / cm0,
            tl / tl0,
            tm / tm0
        );
        let got = [cl / cl0, cm / cm0, tl / tl0, tm / tm0, model];
        for (g, w) in got.iter().zip([w_cl, w_cm, w_tl, w_tm, w_model]) {
            assert!((g - w).abs() < 1e-3, "h/c {hc}: {got:?}");
        }
        // The row: the tail-alone model within 10% of the pair's gain.
        assert!((model / (cl / cl0) - 1.0).abs() < 0.1, "h/c {hc}");
    }
}
