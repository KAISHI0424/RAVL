//! T2083: aileron adverse yaw under a free surface.
//!
//! The aileron wing of T2079 (flat AR 8, ailerons on the outer 30%
//! hinged at 0.7 chord, 8 equally spaced chordwise vortices, 24 strips
//! per half wing) at α 2° below AVL's constant-pressure plane (`IZsym`
//! −1) at depth/c 0.25 and 1: `Cn_δa/(CL Cl_δa)` (standard stability
//! axes) over its free-air value.
//!
//! Theory: the same-sign image lifting line's induced yawing moment
//! (`analytic::image_lifting_line_yawing_moment` with sign +1,
//! `analytic::free_surface_lifting_line_loads`) with section angle
//! `α + τ δ` on the ailerons, plain (slope 2π, free-air `τ`) and
//! combined (the 2D plate under the same surface sets `k` and `τ`, as in
//! T2082; the line at AR/k, the ratio over k).
//!
//! Findings:
//! - The surface raises the adverse-yaw ratio: ×1.573 of free air at
//!   depth/c 0.25 and ×1.220 at 1 (the ground cut it, T2079). The
//!   same-sign images add downwash, so the induced drag, and the yaw it
//!   makes, rise.
//! - The combined model gives ×1.519 and ×1.193 (3.5% and 2.2% low),
//!   the plain image line ×1.438 and ×1.181 (8.6% and 3.1% low).

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    free_surface_lifting_line_loads, image_lifting_line_yawing_moment, plate_flap_2d,
};

const AR: f64 = 8.0;
const ETA_A: f64 = 0.7;
const NC: usize = 8;

/// AVL's `Cn_δa/(CL Cl_δa)` at α 2° (standard stability axes), free
/// surface `hc` chords above (None: free air), and an aileron strip's gains.
fn avl(hc: Option<f64>) -> (f64, Vec<f64>) {
    let c = 2.0 / AR;
    let header = match hc {
        Some(h) => format!("0 -1 {}", h * c),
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
/// `τ`, `hb` spans below the surface (the loads are bilinear in α and δ,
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
    let cnd = (image_lifting_line_yawing_moment(|_| 1.0, ar, hb, 1.0, twist(d), n)
        - image_lifting_line_yawing_moment(|_| 1.0, ar, hb, 1.0, twist(-d), n))
        / (2.0 * d);
    let (cl, _) = {
        let (cl, roll, _) = free_surface_lifting_line_loads(|_| 1.0, ar, hb, twist(0.0), n);
        (cl, roll)
    };
    let cld = (free_surface_lifting_line_loads(|_| 1.0, ar, hb, twist(d), n).1
        - free_surface_lifting_line_loads(|_| 1.0, ar, hb, twist(-d), n).1)
        / (2.0 * d);
    cnd / (cl * cld) / k
}

#[test]
fn adverse_yaw_under_a_free_surface() {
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
    // (depth/c, AVL change, plain line change, combined change)
    let want = [
        (0.25, 1.5730, 1.4382, 1.5187),
        (1.0, 1.2196, 1.1812, 1.1930),
    ];
    for (hc, w_cut, w_plain, w_comb) in want {
        let (r, g) = avl(Some(hc));
        assert_eq!(g, gains);
        let (k, tau) = section(&gains, Some((hc, 1.0)));
        let hb = hc / AR;
        let cut = r / free;
        let plain = line(1.0, tau0, hb) / plain_free;
        let comb = line(k, tau, hb) / comb_free;
        println!(
            "depth/c {hc}: AVL change {cut:.4}, plain line {plain:.4}, combined {comb:.4} (k {k:.4} tau {tau:.4})"
        );
        assert!(
            (cut - w_cut).abs() < 1e-3
                && (plain - w_plain).abs() < 1e-3
                && (comb - w_comb).abs() < 1e-3,
            "depth/c {hc}: {cut} {plain} {comb}"
        );
        // The row: within 10% at depth/c 1 (it also holds at 0.25).
        assert!((comb / cut - 1.0).abs() < 0.1, "depth/c {hc}");
    }
}
