//! T459: induced drag in ground effect against the image lifting line.
//! Rectangular and elliptic wings (AR 6 and 10, span 2) at h/b 0.05 to 2
//! above AVL's `IZsym = 1` ground plane, α = 4°: the Trefftz-plane
//! `CDi/CL²` over its free-air value against the discrete lifting line
//! with ground images ([`ground_lifting_line_loads`]) and Wieselsberger's
//! fit `1 − σ` (T417).
//!
//! Findings:
//! - The ground cuts the induced drag at a given lift: ×0.31-0.38 at
//!   h/b 0.05, ×0.50-0.55 at 0.1, ×0.76-0.78 at 0.25, ×0.97 at 1.
//! - The image lifting line is within 5% from h/b 0.1 up (rectangular
//!   4.6-4.8%, elliptic 2.2-2.3% at 0.1; within 1.4% from 0.25, 0.4% from
//!   0.5), and 5-11% off at 0.05: the lattice cuts the drag more, the
//!   chordwise ground effect again.
//! - Wieselsberger's fit is close below h/b 0.25 (within 1-9% of the
//!   elliptic lattice) and wrong above 0.5 (1.04 at h/b 1, T417).
//! - In free air the lifting line puts the rectangular wings' span
//!   efficiency 3-4% below the lattice's (0.954 against 0.984 at AR 6,
//!   0.921 against 0.960 at AR 10); the coarse elliptic lattice gives
//!   e = 1.018 (the known Trefftz e > 1 on coarse meshes).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::ground_lifting_line_loads;
use volar_theory::wings::EllipticWing;

const HEIGHTS: [f64; 6] = [0.05, 0.1, 0.25, 0.5, 1.0, 2.0];

/// Half rectangular wing (y symmetry), span 2, `hb` above the ground.
fn rectangular(ar: f64, hb: Option<f64>) -> String {
    let (iz, zsym) = hb.map_or((0, 0.0), |g| (1, -2.0 * g));
    let c = 2.0 / ar;
    format!(
        "W\n0.0\n1 {iz} {zsym}\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 16 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c
    )
}

/// Half elliptic wing, span 2, `hb` above the ground.
fn elliptic(ar: f64, hb: Option<f64>) -> String {
    let (iz, zsym) = hb.map_or((0, 0.0), |g| (1, -2.0 * g));
    let w = EllipticWing {
        aspect_ratio: ar,
        span: 2.0,
        intervals: 16,
        n_span: 2,
        ..EllipticWing::default()
    };
    let text = w.avl_text().unwrap();
    assert!(text.contains("\n1 0 0.0\n"));
    text.replacen("\n1 0 0.0\n", &format!("\n1 {iz} {zsym}\n"), 1)
}

/// Trefftz-plane `CDi/CL²` at α = 4°.
fn drag_factor(text: &str) -> f64 {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 4f64.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    s.far_field.value.cd / s.far_field.value.cl.powi(2)
}

/// Image lifting line `CDi/CL²`.
fn lifting_line(chord: impl Fn(f64) -> f64, ar: f64, hb: f64) -> f64 {
    let (cl, _, cdi) = ground_lifting_line_loads(chord, ar, hb, |_| 1.0, 400);
    cdi / (cl * cl)
}

fn sigma(hb: f64) -> f64 {
    (1.0 - 1.32 * hb) / (1.05 + 7.4 * hb)
}

#[test]
fn induced_drag_in_ground_effect_against_image_lifting_line() {
    let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
    // Lattice ratio over image-lifting-line ratio at each height,
    // measured: (AR, rectangular, elliptic).
    let measured = [
        (
            6.0,
            [0.8886, 0.9538, 0.9886, 0.9966, 0.9991, 0.9998],
            [0.9464, 0.9784, 0.9942, 0.9981, 0.9995, 0.9999],
        ),
        (
            10.0,
            [0.8943, 0.9525, 0.9865, 0.9958, 0.9988, 0.9997],
            [0.9405, 0.9771, 0.9939, 0.9980, 0.9994, 0.9999],
        ),
    ];
    for (ar, want_r, want_e) in measured {
        let free_r = drag_factor(&rectangular(ar, None));
        let free_e = drag_factor(&elliptic(ar, None));
        let ll_r = lifting_line(|_| 1.0, ar, 1e4);
        let ll_e = lifting_line(ellipse, ar, 1e4);
        // Free-air span efficiencies.
        let e = |k: f64| 1.0 / (PI * ar * k);
        assert!(
            e(free_r) > e(ll_r) * 1.025 && e(free_r) < e(ll_r) * 1.05,
            "AR {ar}: {} {}",
            e(free_r),
            e(ll_r)
        );
        assert!((e(free_e) - 1.018).abs() < 2e-3, "AR {ar}: {}", e(free_e));
        let mut last = 0.0;
        for (k, hb) in HEIGHTS.into_iter().enumerate() {
            let r = drag_factor(&rectangular(ar, Some(hb))) / free_r;
            let el = drag_factor(&elliptic(ar, Some(hb))) / free_e;
            let gr = r / (lifting_line(|_| 1.0, ar, hb) / ll_r);
            let ge = el / (lifting_line(ellipse, ar, hb) / ll_e);
            assert!((gr - want_r[k]).abs() < 2e-3, "AR {ar} h/b {hb}: rect {gr}");
            assert!((ge - want_e[k]).abs() < 2e-3, "AR {ar} h/b {hb}: ell {ge}");
            if hb >= 0.1 {
                assert!(
                    (gr - 1.0).abs() < 0.05 && (ge - 1.0).abs() < 0.05,
                    "AR {ar} h/b {hb}: row's 5%"
                );
            }
            // Less drag nearer the ground; Wieselsberger close below 0.25.
            assert!(el > last && el < 1.0 && r < 1.0, "AR {ar} h/b {hb}");
            last = el;
            if hb <= 0.25 {
                assert!(
                    (el / (1.0 - sigma(hb)) - 1.0).abs() < 0.1,
                    "AR {ar} h/b {hb}: {el}"
                );
            }
        }
    }
}
