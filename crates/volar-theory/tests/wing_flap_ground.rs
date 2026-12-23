//! T2057: flap effectiveness near the ground on a 3D wing.
//!
//! The flat rectangular AR 8 half wing of T2040 (span 2, 8 equally
//! spaced chordwise vortices, 24 strips per side) with a full-span flap
//! hinged at 0.7 chord, over AVL's ground plane at h/c 0.1, 0.25 and 1
//! and in free air. From CL at α = ±1° (flap 0) and at flap ±2° (α = 0
//! and 3°): `CL_α`, `CL_δ` at α = 0 and 3°, the effectiveness
//! `τ = CL_δ/CL_α`, the fall of `CL_δ` from α = 0 to 3° and `CL_δδ`.
//!
//! Theory: T2055's 2D plate (`analytic::plate_flap_2d` with the wing's
//! own control gains and the same ground image), whose `cl_δ/cl_α` is
//! the section's effectiveness. A lifting line carries a section's
//! effectiveness over to the wing when flap and α load the span alike.
//!
//! Findings:
//! - The wing's `τ` is the 2D plate's within 1.7% to 2.2% at every
//!   height (0.532 against 0.523 at h/c 0.1, 0.641 against 0.627 in free
//!   air), a little higher everywhere; the ground does not change the
//!   ratio by more than 0.5%.
//! - The flap-α interaction of T2055 carries over, somewhat weaker:
//!   `CL_δ` falls by 25% from α = 0 to 3° at h/c 0.1 (2D 29%), 9.4% at
//!   0.25 (11%) and 1.9% at 1 (2.8%); in free air by 0.2%.
//! - `CL_δδ` is −9.0 at h/c 0.1 (2D −12.2) and zero in free air.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plate_flap_2d;

const AR: f64 = 8.0;

/// The wing's CL at `alpha` and flap `d` (degrees), ground `hc` chords
/// below (None: free air), and the first strip's control gains.
fn run(hc: Option<f64>, alpha: f64, d: f64) -> (f64, Vec<f64>) {
    let c = 2.0 / AR;
    let header = match hc {
        Some(h) => format!("1 1 {}", -h * c),
        None => "1 0 0.0".to_string(),
    };
    let sec =
        |y: f64| format!("SECTION\n0.0 {y} 0.0 {c} 0.0\nCONTROL\nflap 1.0 0.7 0.0 0.0 0.0 1.0\n");
    let text = format!(
        "W\n0.0\n{header}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 0.0 24 -2.0\n{}{}",
        2.0 * c,
        0.25 * c,
        sec(0.0),
        sec(1.0)
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let gains = mesh.vortices[..8]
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
    (solve(&f, &mesh, &op, &[]).unwrap().totals.loads.cl, gains)
}

/// (τ, fall of the flap slope from α 0 to 3°, flap second-order part).
fn parts(f: &dyn Fn(f64, f64) -> f64) -> [f64; 3] {
    let (one, dr) = (1f64.to_radians(), 2f64.to_radians());
    let cla = (f(1.0, 0.0) - f(-1.0, 0.0)) / (2.0 * one);
    let cd0 = (f(0.0, 2.0) - f(0.0, -2.0)) / (2.0 * dr);
    let cd3 = (f(3.0, 2.0) - f(3.0, -2.0)) / (2.0 * dr);
    let cdd = (f(0.0, 2.0) + f(0.0, -2.0)) / (2.0 * dr * dr);
    [cd0 / cla, 1.0 - cd3 / cd0, cdd]
}

#[test]
fn flap_on_a_wing_near_the_ground() {
    // (h/c, τ wing/2D, wing fall, 2D fall, wing CL_δδ)
    let want = [
        (Some(0.1), 1.017, 0.252, 0.293, -9.016),
        (Some(0.25), 1.019, 0.094, 0.114, -2.269),
        (Some(1.0), 1.021, 0.0194, 0.0279, -0.3395),
        (None, 1.022, 0.0024, 0.0014, 0.0),
    ];
    for (hc, tau_ratio, fall, fall_2d, cdd) in want {
        let (_, gains) = run(hc, 0.0, 0.0);
        let img = hc.map(|h| (-h, -1.0));
        let w = parts(&|a, d| run(hc, a, d).0);
        let m = parts(&|a, d| plate_flap_2d(&gains, d.to_radians(), a.to_radians(), img));
        println!(
            "h/c {hc:?}: tau {:.4} (2D {:.4}, ratio {:.4}), CL_d fall {:.4} (2D {:.4}), \
             CL_dd {:.4} (2D {:.4})",
            w[0],
            m[0],
            w[0] / m[0],
            w[1],
            m[1],
            w[2],
            m[2]
        );
        assert!(
            (w[0] / m[0] - tau_ratio).abs() < 2e-3,
            "h/c {hc:?}: tau {w:?} {m:?}"
        );
        assert!(
            (w[1] - fall).abs() < 1e-3 + 0.01 * fall,
            "h/c {hc:?}: fall {}",
            w[1]
        );
        assert!(
            (m[1] - fall_2d).abs() < 1e-3 + 0.01 * fall_2d,
            "h/c {hc:?}: 2D fall {}",
            m[1]
        );
        assert!(
            (w[2] - cdd).abs() < 1e-3 + 0.01 * cdd.abs(),
            "h/c {hc:?}: CL_dd {}",
            w[2]
        );
        if hc.is_some() {
            assert!(
                w[1] < m[1] && w[2] < 0.0 && w[2] > m[2],
                "h/c {hc:?}: {w:?} {m:?}"
            );
        }
    }
}
