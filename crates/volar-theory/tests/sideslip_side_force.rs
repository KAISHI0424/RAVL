//! T495: the near-field/Trefftz split at sideslip on two more wings at
//! α = 0.1 rad: T470's 30° swept constant-chord wing (chord 0.35) and an
//! AR 6 rectangle (chord 1/3) with 5°, 10° or 20° dihedral. Both are
//! `YDUPLICATE` wings of span 2 with 32 equal strips per side and 4
//! chordwise vortices.
//!
//! Findings:
//! - Swept (planar) wing: everything of T494 holds. No side force (near
//!   and Trefftz CY zero), `CL + CD tan α = cos β · CL_ff` to 1e-12, and
//!   CD over `CD_ff cos α` is 1 − 2.121% (T470's planform gap) at every
//!   β to 1e-9. The swept bound legs change the drag split, not the
//!   lift identity.
//! - Dihedral wing: the near-field CL carries an extra part beyond the
//!   cos β rule and the body-x induced force, proportional to the sine of
//!   the dihedral: `(CL + CD tan α)/(cos β CL_ff) − 1` = 0.0234 sin Γ
//!   (2.0e-3, 4.1e-3, 8.0e-3 for 5°, 10°, 20°), nearly the same at every
//!   β (within 10% to β = 0.2). Likely reason (T496 isolates it): the
//!   bound legs of the two halves are no longer coplanar, so each half
//!   induces a streamwise velocity u on the other, and `u x l` has a
//!   lift part. On a planar
//!   wing (rectangle, swept) a bound leg induces only normal velocity in
//!   its own plane and this term is zero. The β = 0 drag is also above
//!   `CD_ff cos α` by about 0.105 sin Γ (0.91%, 1.82%, 3.71%).
//! - Dihedral side force: near-field CY = `k cos β · CY_ff` with k a
//!   constant per dihedral (1 − 0.46%, 1 − 0.43%, 1 − 0.36%) at every β.
//!   AVL's Trefftz CY has the same 1/cos β excess as its CL (T494).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ALPHA: f64 = 0.1;
const BETAS: [f64; 4] = [0.0, 0.05, 0.1, 0.2];

/// Root at the origin, tip leading edge at `(xt, 1, zt)`, chord `c`.
fn wing(xt: f64, zt: f64, c: f64) -> String {
    format!(
        "W\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
         4 1.0 32 0.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {c} 0.0\n\
         SECTION\n{xt} 1.0 {zt} {c} 0.0\n",
        2.0 * c
    )
}

fn swept() -> String {
    wing(0.5774, 0.0, 0.35)
}

fn dihedral(deg: f64) -> String {
    wing(0.0, deg.to_radians().tan(), 1.0 / 3.0)
}

/// `(CL, CD, CY, CL_ff, CD_ff, CY_ff)` at α = 0.1 and `beta`.
fn loads(text: &str, beta: f64) -> [f64; 6] {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: ALPHA,
        beta,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    [t.cl, t.cd, t.cy, ff.cl, ff.cd, ff.cy]
}

/// `(CL + CD tan α) / (cos β CL_ff) − 1`.
fn extra_lift(l: [f64; 6], beta: f64) -> f64 {
    (l[0] + l[1] * ALPHA.tan()) / (beta.cos() * l[3]) - 1.0
}

#[test]
fn swept_wing_keeps_the_planar_identities() {
    let text = swept();
    for beta in BETAS {
        let l = loads(&text, beta);
        let lift = extra_lift(l, beta);
        let drag = l[1] / (l[4] * ALPHA.cos()) - 1.0;
        println!("swept beta {beta}: lift {lift:.2e} drag {drag:.6e}");
        assert!(lift.abs() < 1e-12, "beta {beta}: {lift}");
        assert!((drag + 0.021210).abs() < 1e-6, "beta {beta}: {drag}");
        assert!(
            l[2].abs() < 1e-15 && l[5].abs() < 1e-15,
            "beta {beta}: {l:?}"
        );
    }
}

#[test]
fn dihedral_adds_lift_from_streamwise_induced_velocity() {
    for (deg, drag0) in [(5.0f64, 0.00906), (10.0, 0.01820), (20.0, 0.03706)] {
        let text = dihedral(deg);
        let s = deg.to_radians().sin();
        let l0 = loads(&text, 0.0);
        let e0 = extra_lift(l0, 0.0);
        let d0 = l0[1] / (l0[4] * ALPHA.cos()) - 1.0;
        println!(
            "dihedral {deg}: extra lift {e0:.4e} = {:.5} sin, drag {d0:.4e}",
            e0 / s
        );
        assert!((0.0230..0.0236).contains(&(e0 / s)), "{deg}: {e0}");
        assert!((d0 / drag0 - 1.0).abs() < 1e-3, "{deg}: {d0}");
        for beta in [0.1, 0.2] {
            let e = extra_lift(loads(&text, beta), beta);
            println!("  beta {beta}: extra lift {e:.4e}");
            assert!((e / e0 - 1.0).abs() < 0.1, "{deg} beta {beta}: {e} vs {e0}");
        }
    }
}

#[test]
fn dihedral_side_force_follows_the_cos_beta_rule() {
    for (deg, k) in [(5.0, -4.627e-3), (10.0, -4.2685e-3), (20.0, -3.6246e-3)] {
        let text = dihedral(deg);
        for beta in [0.05, 0.1, 0.2] {
            let l = loads(&text, beta);
            let r = l[2] / (beta.cos() * l[5]) - 1.0;
            println!(
                "dihedral {deg} beta {beta}: CY {:.6e} CY_ff {:.6e} k-1 {r:.6e}",
                l[2], l[5]
            );
            assert!(l[2] < 0.0 && l[5] < 0.0, "{deg} beta {beta}");
            assert!((r - k).abs() < 1e-6, "{deg} beta {beta}: {r}");
        }
    }
}
