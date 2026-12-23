//! T494: the direction of AVL's induced force at sideslip. A flat AR 6
//! rectangle (span 2, chord 1/3, 4 chordwise vortices, 24 strips per
//! side, `YDUPLICATE`, no symmetry plane) at α = 0.1 rad with β from
//! −0.2 to 0.4 rad.
//!
//! Findings:
//! - The circulation is `A sin α cos β` (the free stream's normal part):
//!   the Trefftz CL scales with cos β and CD_ff with cos² β, to 1e-12.
//! - A flat planar wing has no side force: near-field and Trefftz CY are
//!   zero (below 1e-30 on Linux, checked to 1e-15) at every β.
//! - The induced force still points along body x: AVL's CD (a stability-
//!   axis force, rotated by α only, so the wind-axis drag is CD cos β)
//!   equals `CD_ff cos α` times the β = 0 near/Trefftz ratio
//!   (1 + 3.7e-5, T491) at every β, to 1e-9.
//! - The lift is where the two differ. The near field's free-stream
//!   Kutta-Joukowski force on a bound leg across the span is `Γ cos β`
//!   per unit span (only the free stream's part normal to the leg acts),
//!   so `CL_near + CD tan α = cos β · CL_ff` to 1e-12. AVL's Trefftz
//!   plane is normal to body x, not to the free stream, so its CL counts
//!   the whole span and is high by 1/cos β: 0.5% at β = 0.1, 2.0% at 0.2,
//!   8.6% at 0.4. A Trefftz plane normal to the free stream would see the
//!   span shortened by cos β and agree with the near field, and its drag
//!   would not change (spacing and induced velocity scale inversely), as
//!   the drag check shows. Logged as AVL behaviour: AVL's documentation
//!   recommends the Trefftz drag, and the near-field CL is the one AVL
//!   prints as CLtot.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const WING: &str = "W\n0.0\n0 0 0.0\n0.6667 0.3333 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
4 1.0 24 1.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 0.3333333333333333 0.0\n\
SECTION\n0.0 1.0 0.0 0.3333333333333333 0.0\n";

const ALPHA: f64 = 0.1;
const BETAS: [f64; 6] = [0.0, 0.05, 0.1, 0.2, -0.2, 0.4];

/// `(CL, CD, CY, CL_ff, CD_ff, CY_ff)` at α = 0.1 and `beta`.
fn loads(beta: f64) -> [f64; 6] {
    let f = parse_avl(WING).unwrap();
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

#[test]
fn circulation_scales_with_cos_beta_and_no_side_force() {
    let base = loads(0.0);
    for beta in BETAS {
        let [_, _, cy, clff, cdff, cyff] = loads(beta);
        let cb = beta.cos();
        assert!((clff / (base[3] * cb) - 1.0).abs() < 1e-12, "beta {beta}");
        assert!(
            (cdff / (base[4] * cb * cb) - 1.0).abs() < 1e-12,
            "beta {beta}"
        );
        assert!(
            cy.abs() < 1e-15 && cyff.abs() < 1e-15,
            "beta {beta}: {cy} {cyff}"
        );
    }
}

#[test]
fn induced_drag_points_along_body_x_at_every_sideslip() {
    let ratio = |[_, cd, _, _, cdff, _]: [f64; 6]| cd / (cdff * ALPHA.cos());
    let r0 = ratio(loads(0.0));
    assert!((r0 - 1.0 - 3.704e-5).abs() < 1e-8, "{r0}");
    for beta in BETAS {
        let r = ratio(loads(beta));
        assert!((r - r0).abs() < 1e-9, "beta {beta}: {r} vs {r0}");
    }
}

#[test]
fn trefftz_lift_is_high_by_one_over_cos_beta() {
    for beta in BETAS {
        let [cl, cd, _, clff, _, _] = loads(beta);
        let free_stream = cl + cd * ALPHA.tan();
        let rel = free_stream / (beta.cos() * clff) - 1.0;
        let high = clff / free_stream - 1.0;
        println!("beta {beta}: CL {cl:.9} CL_ff {clff:.9}, Trefftz high by {high:.4e}");
        assert!(rel.abs() < 1e-12, "beta {beta}: {rel}");
        assert!(
            (high - (1.0 / beta.cos() - 1.0)).abs() < 1e-12,
            "beta {beta}"
        );
    }
}
