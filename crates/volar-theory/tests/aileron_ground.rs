//! T2077: aileron roll power near the ground.
//!
//! A flat rectangular AR 8 wing (span 2, both halves through
//! `YDUPLICATE`, 8 equally spaced chordwise vortices, 24 strips per half
//! wing) with antisymmetric ailerons (`SgnDup` −1) on the outer 30% of
//! each half span, hinged at 0.7 chord, over AVL's ground plane
//! (`IZsym` 1) at h/c 0.25 and 1 and in free air. `Cl_δa` is AVL's
//! control sensitivity at α = 0 in standard axes (`Cl = −cm.x`), and its
//! ground gain is the ratio to free air.
//!
//! Theory: the image lifting line (`analytic::ground_lifting_line`)
//! with the aileron as an antisymmetric step in the section angle:
//! - plain: section slope 2π and the free-air 2D effectiveness `τ`;
//! - combined (T2030, T2069): the 2D plate over the same ground
//!   (`analytic::plate_flap_2d` with the wing's own control gains and
//!   the image) sets the section slope `k 2π` (the line at AR/k) and the
//!   step `τ = cl_δ/cl_α`, both measured on the plate.
//!
//! Findings:
//! - In free air AVL's `Cl_δa` is −0.2330 per radian, 9.1% below the
//!   plain lifting line (as T432: the hinge's chordwise discretisation
//!   and the lifting-surface gap of an antisymmetric load).
//! - The ground raises it ×1.461 at h/c 0.25 and ×1.074 at h/c 1. The
//!   combined model gives ×1.491 and ×1.084 (AVL 2.1% and 0.9% below:
//!   the row's 10% holds), the plain image lifting line only ×1.250
//!   and ×1.067 (14% low at h/c 0.25).
//! - Two section effects pull apart near the ground: the plate's slope
//!   rises (k = 1.524 at h/c 0.25) while its flap effectiveness falls
//!   (τ 0.563 against 0.627 in free air, T2055); their product, the
//!   section's `cl_δ`, rises ×1.37. As for the lift (T2030) the gain
//!   is chord-dominated, so the plain line misses most of it.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{ground_lifting_line, plate_flap_2d};

const AR: f64 = 8.0;
const ETA_A: f64 = 0.7;
const HINGE: f64 = 0.7;
const NC: usize = 8;
const WANT_FREE: f64 = -0.23302;
const WANT_FREE_RATIO: f64 = 0.9094;
const WANT: [[f64; 3]; 2] = [[1.4606, 1.2499, 1.4915], [1.0738, 1.0666, 1.0835]];

/// AVL's `Cl_δa` per radian (standard axes) at α = 0, ground `hc`
/// chords below (None: free air), and the gains of an aileron strip.
fn run(hc: Option<f64>) -> (f64, Vec<f64>) {
    let c = 2.0 / AR;
    let header = match hc {
        Some(h) => format!("0 1 {}", -h * c),
        None => "0 0 0.0".to_string(),
    };
    let control = format!("CONTROL\naileron 1.0 {HINGE} 0.0 0.0 0.0 -1.0\n");
    let text = format!(
        "W\n0.0\n{header}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n{NC} 0.0 24 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 {ETA_A} 0.0 {c} 0.0\n{control}\
         SECTION\n0.0 1.0 0.0 {c} 0.0\n{control}",
        2.0 * c,
        0.25 * c,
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
    (-t.derivs.d[0].cm.x / 1f64.to_radians(), gains)
}

/// The 2D plate's `(k, τ)` over the image `img`: `cl_α/2π` and
/// `cl_δ/cl_α` at α = δ = 0.
fn section(gains: &[f64], img: Option<(f64, f64)>) -> (f64, f64) {
    let e = 1e-3;
    let cla = (plate_flap_2d(gains, 0.0, e, img) - plate_flap_2d(gains, 0.0, -e, img)) / (2.0 * e);
    let cld = (plate_flap_2d(gains, e, 0.0, img) - plate_flap_2d(gains, -e, 0.0, img)) / (2.0 * e);
    (cla / (2.0 * PI), cld / cla)
}

/// The image lifting line's rolling moment per radian of aileron with
/// section slope `k 2π`, step `τ`, `hb` spans above the ground, on the
/// real wing's area (the line at AR/k has k times the area, so its
/// coefficient is scaled back by k).
fn line(k: f64, tau: f64, hb: f64) -> f64 {
    let step = |eta: f64| {
        if eta > ETA_A {
            tau
        } else if eta < -ETA_A {
            -tau
        } else {
            0.0
        }
    };
    k * ground_lifting_line(|_| 1.0, AR / k, hb, step, 200).1
}

#[test]
fn aileron_roll_power_near_the_ground() {
    let (free, gains) = run(None);
    let (k0, tau0) = section(&gains, None);
    let (plain_free, comb_free) = (line(1.0, tau0, 1e6), line(k0, tau0, 1e6));
    println!(
        "free air: Cl_da {free:.5}, LL {plain_free:.5}, combined {comb_free:.5}, k {k0:.4} tau {tau0:.4}"
    );
    assert!(free < 0.0 && plain_free < 0.0);
    assert!((free - WANT_FREE).abs() < 1e-4, "{free}");
    assert!((free / plain_free - WANT_FREE_RATIO).abs() < 1e-3);
    // (h/c, AVL gain, plain line gain, combined gain)
    let want = [
        (0.25, WANT[0][0], WANT[0][1], WANT[0][2]),
        (1.0, WANT[1][0], WANT[1][1], WANT[1][2]),
    ];
    for (hc, w_gain, w_plain, w_comb) in want {
        let (cl, g) = run(Some(hc));
        assert_eq!(g, gains);
        let img = Some((-hc, -1.0));
        let (k, tau) = section(&gains, img);
        let hb = hc / AR;
        let plain = line(1.0, tau0, hb) / plain_free;
        let comb = line(k, tau, hb) / comb_free;
        let gain = cl / free;
        println!(
            "h/c {hc}: Cl_da {cl:.5}, gain {gain:.4}; plain LL gain {plain:.4}, combined {comb:.4} \
             (k {k:.4}, tau {tau:.4}); AVL/combined {:.4}",
            gain / comb
        );
        assert!(
            (gain - w_gain).abs() < 1e-3
                && (plain - w_plain).abs() < 1e-3
                && (comb - w_comb).abs() < 1e-3,
            "h/c {hc}: {gain} {plain} {comb}"
        );
        // The row: the ground gain within 10% of the combined model's.
        assert!((gain / comb - 1.0).abs() < 0.1, "h/c {hc}");
    }
}
