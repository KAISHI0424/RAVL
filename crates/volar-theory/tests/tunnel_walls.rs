//! T437: a wing between the floor and ceiling of a closed tunnel (no side
//! walls), built from explicit image wings: AVL has one z image plane
//! only, so the walls at z = ±H/2 are modelled as images at heights nH
//! (n = ±1 .. ±5) with incidence `(−1)^n` times the wing's, all in one
//! `COMPONENT`, at α = 0 so the free stream is mirror symmetric (as the
//! explicit mirror of T417). Elliptic wing, AR 6, span 2, incidence 2°.
//!
//! Against two estimates of the lift gain:
//! - the small-wing image sum ([`channel_wall_upwash`]): `Δα = (π/48)
//!   (S/H²) CL`, so the lift grows by `1/(1 − (π/48)(S/H²) CL_α)`;
//! - the lifting line with the images' downwash ([`lifting_line_downwash`]
//!   of each image) at the Pistolesi point (3/4 chord) across the span.
//!
//! Findings (4 chordwise vortices, 16 strips per half wing):
//! - The lattice's lift gain (0.46%, 1.25%, 2.37% at span/height 0.3,
//!   0.5, 0.7) is below the small-wing sum by 2%, 4%, 9% of the gain (the
//!   row's 10% holds): a finite span sees less of the images' upwash.
//! - The lifting line with images at the 3/4-chord point is within 3% of
//!   the lattice's gain; at the quarter-chord line it falls 3% to 12%
//!   short (the images' upwash grows along the chord: streamline
//!   curvature).
//! - The image series alternates: one pair overshoots the gain by 20%,
//!   ±3 pairs are within 3% of ±5 (0.06% of the lift).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    channel_wall_upwash, lifting_line_downwash, lifting_line_lift_slope, lifting_line_load,
};
use volar_theory::wings::EllipticWing;

const AR: f64 = 6.0;
const HEAD: &str = "SURFACE\nWing\n#Nchordwise Cspace\n4 1\n";

fn ellipse(eta: f64) -> f64 {
    (1.0 - eta * eta).max(0.0).sqrt()
}

/// The wing (incidence 2°) and its images ±1 .. ±`pairs` at heights `nH`.
fn text(height: f64, pairs: i32) -> String {
    let w = EllipticWing {
        aspect_ratio: AR,
        span: 2.0,
        intervals: 16,
        n_span: 1,
        n_chord: 4,
        ..Default::default()
    };
    let t = w.avl_text().unwrap();
    assert!(t.contains(HEAD) && t.contains(" 0.0 1 0\n"));
    let t =
        t.replace(" 0.0 1 0\n", " 2.0 1 0\n")
            .replacen(HEAD, &format!("{HEAD}COMPONENT\n1\n"), 1);
    let surface = t[t.find("SURFACE").unwrap()..].to_string();
    let mut out = t.clone();
    for n in (-pairs..=pairs).filter(|&n| n != 0) {
        let ainc = if n % 2 == 0 { "2.0" } else { "-2.0" };
        out += &surface
            .replacen("SURFACE\nWing\n", &format!("SURFACE\nImage{n}\n"), 1)
            .replace(" 2.0 1 0\n", &format!(" {ainc} 1 0\n"))
            .replacen(
                "COMPONENT\n1\n",
                &format!(
                    "COMPONENT\n1\nTRANSLATE\n0.0 0.0 {}\n",
                    f64::from(n) * height
                ),
                1,
            );
    }
    out
}

/// The real wing's lift coefficient.
fn lift(text: &str) -> f64 {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    solve(&f, &mesh, &op, &[]).unwrap().surfaces[0].cl
}

/// Lifting-line lift gain with the images' downwash taken at the chord
/// fraction `xc` behind the quarter-chord line (lifting-line units: span
/// 1, so heights are `height/2`).
fn lifting_line_gain(height: f64, xc: f64) -> f64 {
    let root_chord = 4.0 / (PI * AR); // over the span
    let twist = |eta: f64| {
        let x = xc * root_chord * ellipse(eta);
        let mut up = 0.0;
        for n in 1..=20 {
            let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
            for side in [1.0, -1.0] {
                let p = [x, eta / 2.0, side * f64::from(n) * height / 2.0];
                up += sign * lifting_line_downwash(ellipse, AR, p, 30, 401);
            }
        }
        1.0 - up
    };
    let (with, _) = lifting_line_load(ellipse, AR, twist, 30);
    let (alone, _) = lifting_line_load(ellipse, AR, |_| 1.0, 30);
    with / alone - 1.0
}

#[test]
fn closed_channel_walls_against_images() {
    let free = lift(&text(1.0, 0));
    let cla = lifting_line_lift_slope(ellipse, AR, 30);
    let area = 4.0 / AR;
    let mut last = 0.0;
    for b_over_h in [0.3, 0.5, 0.7] {
        let height = 2.0 / b_over_h;
        let gain = lift(&text(height, 5)) / free - 1.0;
        assert!(gain > last, "span/height {b_over_h}: {gain}");
        last = gain;
        let small = 1.0 / (1.0 - channel_wall_upwash(area / (height * height)) * cla) - 1.0;
        let r = gain / small;
        assert!(
            r < 1.0 && r > 0.9,
            "span/height {b_over_h}: {gain} against {small}"
        );
        let three_quarter = lifting_line_gain(height, 0.5);
        assert!(
            (gain / three_quarter - 1.0).abs() < 0.03,
            "span/height {b_over_h}: {gain} against {three_quarter}"
        );
        let quarter = lifting_line_gain(height, 0.0);
        assert!(quarter < gain, "span/height {b_over_h}: {quarter} {gain}");
    }
    // The alternating image series.
    let height = 2.0 / 0.7;
    let g1 = lift(&text(height, 1)) / free - 1.0;
    let g3 = lift(&text(height, 3)) / free - 1.0;
    assert!(g1 > 1.1 * last, "{g1} {last}");
    assert!((g3 / last - 1.0).abs() < 0.03, "{g3} {last}");
}
