//! T441: wing-body lift interference. A rectangular wing (AR 8, span 2)
//! with an AVL `BODY` (an ogive-cylinder of length 6, radius r = 0.1,
//! 0.2, 0.3, so τ = r/s = r; axis in the wing plane) against slender-body
//! theory: the wing-body lift is `(1 + τ)²` times the lift of the exposed
//! panels joined together, of which the wing panels carry `K_W(B)`
//! ([`wing_body_kw`]) and the body `K_B(W)`.
//!
//! AVL models a body as a source and doublet line (slender-body theory)
//! that only changes the velocity the surfaces see; the body itself
//! carries no lift (a closed body has none in slender-body theory) and
//! does not stop the wing panels shedding vorticity at its side.
//!
//! Findings (8 chordwise vortices, 20 strips per half wing, 24 body nodes):
//! - The body alone has no lift; with a wing, the totals are the wing's
//!   own: the body carries no `K_B(W)`.
//! - Exposed panels stopping at the body side: the body's upwash raises
//!   their lift by 6%, 13%, 19%, less than `K_W(B)` (1.08, 1.16, 1.25),
//!   but the panels shed a root vortex at the body side, so the
//!   combination has only 0.86 to 0.89 of the joined panels' lift,
//!   against slender theory's 1.21 to 1.69.
//! - The wing continued through the body with the body present: 1.33,
//!   1.73, 2.24 times the joined panels, 10% to 33% above slender theory:
//!   the panels inside the body see the doublet line's interior field.
//! - The wing continued through the body without a body (a common
//!   practice): 5.5% to 7.5% below slender theory, within the row's 10%.
//!   Slender theory itself overestimates for a high-AR wing.

use std::path::{Path, PathBuf};

use volar_aero::{OperatingPoint, Solution, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::wing_body_kw;

const RADII: [f64; 3] = [0.1, 0.2, 0.3];
const HEADER: &str = "W\n0.0\n1 0 0.0\n0.5 0.25 2.0\n0.0 0.0 0.0\n";

/// A directory of its own for the body files.
fn work_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar_wing_body_{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes an ogive-cylinder body of radius `r` (x from −2 to 4, ogive
/// nose and tail 1.5 long) and returns its file name.
fn body_file(dir: &Path, r: f64) -> String {
    let n = 60;
    let outline: Vec<(f64, f64)> = (0..=n)
        .map(|k| {
            let x = 6.0 * f64::from(k) / f64::from(n);
            let rr = if x < 1.5 {
                r * (1.0 - (1.0 - x / 1.5).powi(2))
            } else if x > 4.5 {
                r * (1.0 - ((x - 4.5) / 1.5).powi(2))
            } else {
                r
            };
            (x - 2.0, rr)
        })
        .collect();
    let mut s = String::from("ogive cylinder\n");
    for (x, z) in outline.iter().rev() {
        s += &format!("{x} {z}\n");
    }
    for (x, z) in outline.iter().skip(1) {
        s += &format!("{x} {}\n", -z);
    }
    let name = format!("body{}.dat", (r * 1000.0).round());
    std::fs::write(dir.join(&name), s).unwrap();
    name
}

/// Half wing (y symmetry) of chord 0.25 from `y_root` to `y_tip`.
fn wing(y_root: f64, y_tip: f64) -> String {
    format!(
        "SURFACE\nWing\n8 1.0 20 1.0\nSECTION\n0.0 {y_root} 0.0 0.25 0.0\n\
         SECTION\n0.0 {y_tip} 0.0 0.25 0.0\n"
    )
}

fn body(name: &str) -> String {
    format!("BODY\nFuse\n24 1.0\nBFIL\n{name}\n")
}

/// Solutions at α = ±0.02.
fn solve_pm(text: &str, dir: &Path) -> (Solution, Solution) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, dir, false).unwrap();
    let at = |alpha: f64| {
        let op = OperatingPoint {
            alpha,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap()
    };
    (at(0.02), at(-0.02))
}

/// Total lift slope; checks that the body adds nothing to the totals.
fn slope(text: &str, dir: &Path) -> f64 {
    let (p, m) = solve_pm(text, dir);
    for s in [&p, &m] {
        let surfaces: f64 = s.surfaces.iter().map(|x| x.cl).sum::<f64>() * 2.0;
        let total = s.totals.loads.cl;
        assert!(
            (total - surfaces).abs() <= 1e-12 * total.abs().max(1e-300),
            "{total} {surfaces}"
        );
    }
    (p.totals.loads.cl - m.totals.loads.cl) / 0.04
}

#[test]
fn wing_body_against_slender_body_theory() {
    let dir = work_dir();
    let mut last_upwash = 1.0;
    for r in RADII {
        let name = body_file(&dir, r);
        // The body alone: no lift.
        let (p, m) = solve_pm(&format!("{HEADER}{}", body(&name)), &dir);
        assert!(p.surfaces.is_empty());
        assert!(p.totals.loads.cl.abs() < 1e-12 && m.totals.loads.cl.abs() < 1e-12);
        let joined = slope(&format!("{HEADER}{}", wing(0.0, 1.0 - r)), &dir);
        let exposed = slope(&format!("{HEADER}{}", wing(r, 1.0)), &dir);
        let exposed_body = slope(&format!("{HEADER}{}{}", wing(r, 1.0), body(&name)), &dir);
        let through_body = slope(&format!("{HEADER}{}{}", wing(0.0, 1.0), body(&name)), &dir);
        let through = slope(&format!("{HEADER}{}", wing(0.0, 1.0)), &dir);
        let slender = (1.0 + r) * (1.0 + r);
        let kw = wing_body_kw(r);
        // The body's upwash raises the exposed panels' lift, by less than
        // K_W(B), more for a bigger body.
        let upwash = exposed_body / exposed;
        assert!(upwash > last_upwash && upwash < kw, "r {r}: {upwash} {kw}");
        last_upwash = upwash;
        // ... but the combination falls far short of slender theory.
        assert!(
            exposed_body / joined < 0.9,
            "r {r}: {}",
            exposed_body / joined
        );
        // Through the body with the body: above slender theory.
        let over = through_body / joined / slender - 1.0;
        assert!(over > 0.05 && over < 0.4, "r {r}: {over}");
        // Through the body without it: within 10% below slender theory.
        let under = through / joined / slender - 1.0;
        assert!(under < 0.0 && under > -0.1, "r {r}: {under}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
