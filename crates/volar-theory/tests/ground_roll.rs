//! T456: ground effect on roll damping. A flat rectangular wing (AR 6,
//! both halves) at h/b 0.05 to 2 above AVL's `IZsym = 1` ground plane:
//! `Cl_p` and `CL_α` over their free-air values, against a discrete
//! lifting line with ground images ([`ground_lifting_line`]).
//!
//! Findings:
//! - The ground raises the roll damping (×1.53 at h/b 0.05, ×1.20 at
//!   0.1, ×1.035 at 0.25), less than the lift slope (×1.58, ×1.25,
//!   ×1.07).
//! - The image lifting line matches both ratios within 0.5% from h/b 0.5
//!   up (`Cl_p` 0.4% and `CL_α` 1.6% at 0.25), but misses the
//!   near-ground rise (the lattice is 6% and 22% above it for `Cl_p`,
//!   11% and 34% for `CL_α`, at h/b 0.1 and 0.05): the lifting surface
//!   feels the ground along its chord (T417).
//! - Far from the ground the `CL_α` excess falls as `(b/h)²` (×3.9 from
//!   h/b 1 to 2) but the `Cl_p` excess much faster (×11 from 0.5 to 1,
//!   ×16 from 1 to 2, towards `(b/h)⁴`): the antisymmetric load and its
//!   image form a quadrupole far off. The row's `(b/h)²` holds for the
//!   lift, not for the roll damping.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::ground_lifting_line;

const AR: f64 = 6.0;
const HEIGHTS: [f64; 6] = [0.05, 0.1, 0.25, 0.5, 1.0, 2.0];

/// Wing of span 2 and chord 2/AR, `hb` spans above the plane (`izsym` 1)
/// or in free air (`izsym` 0).
fn wing(izsym: i32, hb: f64) -> String {
    let c = 2.0 / AR;
    format!(
        "W\n0.0\n0 {izsym} {zsym}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 1.0 16 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c,
        c / 4.0,
        zsym = -2.0 * hb
    )
}

/// `(CL_α, Cl_p)` at α = 0.
fn derivatives(text: &str) -> (f64, f64) {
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
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let refs = references(&f.header);
    let v = vinfab(0.0, 0.0);
    (
        force_derivatives(&s.totals, &v, &rates, refs).cl.alpha,
        moment_derivatives(&s.totals, &v, &rates, 0.0, -1.0, refs)
            .cl
            .p,
    )
}

/// Image lifting line `(CL_α, Cl_p)` at `hb`.
fn lifting_line(hb: f64) -> (f64, f64) {
    let (cla, _) = ground_lifting_line(|_| 1.0, AR, hb, |_| 1.0, 400);
    let (_, clp) = ground_lifting_line(|_| 1.0, AR, hb, |eta| eta, 400);
    (cla, clp)
}

#[test]
fn ground_effect_on_roll_damping() {
    let (a0, p0) = derivatives(&wing(0, 0.0));
    let (la0, lp0) = lifting_line(1e4);
    assert!(p0 < 0.0 && lp0 < 0.0);
    // (h/b, lattice/lifting line for CL_α and Cl_p) close to the ground.
    let near = [
        (0.05, 1.3441, 1.2236),
        (0.1, 1.1124, 1.0612),
        (0.25, 1.0162, 1.0043),
    ];
    let mut rows = Vec::new();
    for hb in HEIGHTS {
        let (a, p) = derivatives(&wing(1, hb));
        let (la, lp) = lifting_line(hb);
        let (ra, rp) = (a / a0, p / p0);
        let (ga, gp) = (ra / (la / la0), rp / (lp / lp0));
        assert!(ra > 1.0 && rp > 1.0 && rp < ra, "h/b {hb}: {ra} {rp}");
        if let Some(&(_, wa, wp)) = near.iter().find(|r| r.0 == hb) {
            assert!(
                (ga - wa).abs() < 3e-3 && (gp - wp).abs() < 3e-3,
                "h/b {hb}: {ga} {gp}"
            );
        } else {
            assert!(
                (ga - 1.0).abs() < 5e-3 && (gp - 1.0).abs() < 5e-3,
                "h/b {hb}: {ga} {gp}"
            );
        }
        rows.push((ra - 1.0, rp - 1.0));
    }
    // Far off: CL_α's excess as (b/h)², Cl_p's much faster.
    let lift = rows[4].0 / rows[5].0;
    assert!(lift > 3.6 && lift < 4.1, "{lift}");
    let roll1 = rows[3].1 / rows[4].1;
    let roll2 = rows[4].1 / rows[5].1;
    assert!(
        roll1 > 8.0 && roll2 > 12.0 && roll2 > roll1,
        "{roll1} {roll2}"
    );
}
