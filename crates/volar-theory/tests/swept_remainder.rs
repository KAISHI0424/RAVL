//! T492: the near-field lift remainder on T470's 30° swept constant-chord
//! wing (half span 1, chord 0.35, 32 strips).
//!
//! Findings:
//! - The free stream's Kutta-Joukowski force on a swept bound leg has a
//!   lift part `Γ Δy` exactly, so the near field and the Trefftz plane
//!   share `A sin α` (Trefftz CL over sin α constant to 1e-15).
//! - The rest of the near-field lift is the induced force, which points
//!   along body x: the remainder `CL − A sin α` equals `−CD_near tan α`
//!   to 1e-12 for nc 1, 2, 4, 8 and α up to 0.3 (`tan`, not `sin`: the
//!   near-field drag already carries the `cos α` of T470).
//! - Against the Trefftz estimate `−CD_ff sin α` the remainder is short
//!   by exactly T470's planform gap: 6.97%, 3.80%, 2.12%, 1.36% for nc 1,
//!   2, 4, 8, the same at every α (to 1e-9).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

fn swept(nc: u32) -> String {
    format!(
        "W\n0.0\n1 0 0.0\n0.7 0.35 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n{nc} 1.0 32 0.0\n\
         SECTION\n0.0 0.0 0.0 0.35 0.0\nSECTION\n0.5774 1.0 0.0 0.35 0.0\n"
    )
}

/// `(CL_near, CD_near, CL_ff, CD_ff)` at `alpha` (radians).
fn loads(text: &str, alpha: f64) -> (f64, f64, f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    (t.cl, t.cd, ff.cl, ff.cd)
}

const ALPHAS: [f64; 4] = [0.05, 0.1, 0.2, 0.3];

/// `A` from the Trefftz CL at the first α.
fn slope(text: &str) -> f64 {
    let (_, _, cl0, _) = loads(text, ALPHAS[0]);
    cl0 / ALPHAS[0].sin()
}

#[test]
fn remainder_is_the_near_field_drag_tilted_by_alpha() {
    for nc in [1, 2, 4, 8] {
        let text = swept(nc);
        let a = slope(&text);
        for alpha in ALPHAS {
            let (cl, cd, clff, _) = loads(&text, alpha);
            let ff = clff / (a * alpha.sin()) - 1.0;
            assert!(ff.abs() < 1e-12, "nc {nc} alpha {alpha}: Trefftz {ff}");
            let r = cl - a * alpha.sin();
            let rel = r / (-cd * alpha.tan()) - 1.0;
            println!("nc {nc} alpha {alpha}: remainder {r:.4e} vs -CD tan: {rel:.2e}");
            assert!(r < 0.0 && rel.abs() < 1e-10, "nc {nc} alpha {alpha}: {rel}");
        }
    }
}

#[test]
fn trefftz_estimate_misses_the_planform_gap() {
    let expected = [(1, 0.0697), (2, 0.0380), (4, 0.0212), (8, 0.0136)];
    for (nc, want) in expected {
        let text = swept(nc);
        let a = slope(&text);
        let mut first = None;
        for alpha in ALPHAS {
            let (cl, cd, _, cdff) = loads(&text, alpha);
            let short = 1.0 - (cl - a * alpha.sin()) / (-cdff * alpha.sin());
            let gap = 1.0 - cd / (cdff * alpha.cos());
            println!("nc {nc} alpha {alpha}: short {short:.4e} gap {gap:.4e}");
            assert!((short - gap).abs() < 1e-9, "nc {nc} alpha {alpha}");
            assert!((short / want - 1.0).abs() < 0.01, "nc {nc}: {short}");
            let s0: f64 = *first.get_or_insert(short);
            assert!(
                (short - s0).abs() < 1e-9,
                "nc {nc} alpha {alpha}: {short} vs {s0}"
            );
        }
    }
}
