//! T2080: aileron adverse yaw near the ground against the image lifting
//! line.
//!
//! AVL side: the T2079 wing (flat AR 8, ailerons on the outer 30% hinged
//! at 0.7 chord, 8 equally spaced chordwise vortices, 24 strips per half
//! wing) at α 2°, where T2079 measured `Cn_δa/(CL Cl_δa)` over AVL's
//! ground plane at ×0.784 (h/c 1) and ×0.437 (h/c 0.25) of free air.
//!
//! Theory: the image lifting line's induced yawing moment
//! (`analytic::image_lifting_line_yawing_moment`, the induced drag of
//! each horseshoe times its arm) with section angle `α + τ δ` on the
//! ailerons, the same ratio and its ground cut:
//! - plain: section slope 2π and the free-air plate's `τ`;
//! - combined (T2030, T2077): the 2D plate over the same ground
//!   (`analytic::plate_flap_2d`, the wing's own control gains) sets the
//!   slope `k 2π` (the line at AR/k; its coefficients on k times the
//!   area, so the ratio is the line's over k) and the step `τ`.
//!
//! Findings:
//! - In free air AVL's ratio is 0.833 of the lifting line's (T432: 0.86
//!   for its 40%-span ailerons at AR 8).
//! - The ground cut of the ratio: AVL ×0.437 and ×0.784 at h/c 0.25
//!   and 1; the combined model ×0.470 and ×0.804 (7.6% and 2.5% high),
//!   the plain image line ×0.556 and ×0.818 (27% and 4.3% high). As for
//!   the roll power (T2077) and the induced drag (T2069), most of the
//!   near-ground gap of the plain line is the section's chord-wise
//!   ground effect, which the combined model brings in.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    ground_lifting_line, image_lifting_line_yawing_moment, plate_flap_2d,
};

const AR: f64 = 8.0;
const ETA_A: f64 = 0.7;
const NC: usize = 8;

/// AVL's `Cn_δa/(CL Cl_δa)` at α 2° (standard stability axes), ground
/// `hc` chords below (None: free air), and an aileron strip's gains.
fn avl(hc: Option<f64>) -> (f64, Vec<f64>) {
    let c = 2.0 / AR;
    let header = match hc {
        Some(h) => format!("0 1 {}", -h * c),
        None => "0 0 0.0".to_string(),
    };
    let control = "CONTROL\naileron 1.0 0.7 0.0 0.0 0.0 -1.0\n";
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
    let a = 2f64.to_radians();
    let op = OperatingPoint {
        alpha: a,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let t = solve(&f, &mesh, &op, &[]).unwrap().totals;
    let cm = t.derivs.d[0].cm;
    let (roll, yaw) = (-cm.x, -cm.z);
    let (ca, sa) = (a.cos(), a.sin());
    let (cld, cnd) = (roll * ca + yaw * sa, yaw * ca - roll * sa);
    (cnd / (t.loads.cl * cld), gains)
}

/// The 2D plate's `(k, τ)` over the image `img`.
fn section(gains: &[f64], img: Option<(f64, f64)>) -> (f64, f64) {
    let e = 1e-3;
    let cla = (plate_flap_2d(gains, 0.0, e, img) - plate_flap_2d(gains, 0.0, -e, img)) / (2.0 * e);
    let cld = (plate_flap_2d(gains, e, 0.0, img) - plate_flap_2d(gains, -e, 0.0, img)) / (2.0 * e);
    (cla / (2.0 * PI), cld / cla)
}

/// The image lifting line's `Cn_δa/(CL Cl_δa)` with slope `k 2π`, step
/// `τ`, `hb` spans above the ground (the loads are bilinear in α and δ,
/// so central differences are exact).
fn line(k: f64, tau: f64, hb: f64) -> f64 {
    let (alpha, d) = (0.05, 0.05);
    let twist = |dd: f64| {
        move |eta: f64| {
            if eta > ETA_A {
                alpha + tau * dd
            } else if eta < -ETA_A {
                alpha - tau * dd
            } else {
                alpha
            }
        }
    };
    let ar = AR / k;
    let n = 200;
    let cnd = (image_lifting_line_yawing_moment(|_| 1.0, ar, hb, -1.0, twist(d), n)
        - image_lifting_line_yawing_moment(|_| 1.0, ar, hb, -1.0, twist(-d), n))
        / (2.0 * d);
    let (cl, _) = ground_lifting_line(|_| 1.0, ar, hb, twist(0.0), n);
    let cld = (ground_lifting_line(|_| 1.0, ar, hb, twist(d), n).1
        - ground_lifting_line(|_| 1.0, ar, hb, twist(-d), n).1)
        / (2.0 * d);
    cnd / (cl * cld) / k
}

#[test]
fn adverse_yaw_cut_against_the_image_lifting_line() {
    let (free, gains) = avl(None);
    let (_, tau0) = section(&gains, None);
    let (plain_free, comb_free) = (line(1.0, tau0, 1e6), line(1.0, tau0, 1e6));
    assert!(
        (free / plain_free - 0.8332).abs() < 1e-3,
        "{free} {plain_free}"
    );
    println!(
        "free air: AVL ratio {free:.5}, line {plain_free:.5}, AVL/line {:.4}",
        free / plain_free
    );
    // (h/c, AVL cut, plain line cut, combined cut)
    let want = [
        (0.25, 0.4365, 0.5564, 0.4697),
        (1.0, 0.7844, 0.8179, 0.8041),
    ];
    for (hc, w_cut, w_plain, w_comb) in want {
        let (r, g) = avl(Some(hc));
        assert_eq!(g, gains);
        let (k, tau) = section(&gains, Some((-hc, -1.0)));
        let hb = hc / AR;
        let cut = r / free;
        let plain = line(1.0, tau0, hb) / plain_free;
        let comb = line(k, tau, hb) / comb_free;
        println!(
            "h/c {hc}: AVL cut {cut:.4}, plain line {plain:.4}, combined {comb:.4} (k {k:.4} tau {tau:.4})"
        );
        assert!(
            (cut - w_cut).abs() < 1e-3
                && (plain - w_plain).abs() < 1e-3
                && (comb - w_comb).abs() < 1e-3,
            "h/c {hc}: {cut} {plain} {comb}"
        );
        // The row: within 10% at h/c 1 (it also holds at 0.25).
        assert!((comb / cut - 1.0).abs() < 0.1, "h/c {hc}");
    }
}
