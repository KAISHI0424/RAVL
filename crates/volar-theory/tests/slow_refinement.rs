//! T409: the slow theory checks, built only with the `theory-slow` feature
//! and run by the nightly workflow (`.github/workflows/theory-nightly.yml`)
//! in release mode:
//!
//! ```text
//! cargo test --release -p volar-theory --features theory-slow --test slow_refinement
//! ```
//!
//! 1. Mesh refinement of the elliptic wing (theory plan, limits with mesh
//!    refinement): sections and strips doubled from 8 to 256. The Trefftz
//!    span efficiency tends to 1 (Munk's minimum induced drag) and the lift
//!    slope converges, each at least first order.
//! 2. The control-surface quadratic-load check of `controls.rs` on the two
//!    big samples (b737, supra), which take minutes in a debug build.
#![cfg(feature = "theory-slow")]

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_geom::placement::DTR;
use volar_io::avl::{AvlFile, parse_avl};
use volar_theory::wings::EllipticWing;

fn solve_at(file: &AvlFile, mesh: &Mesh, alpha: f64, delcon: Vec<f64>) -> volar_aero::Solution {
    let p = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon,
        mach: 0.0,
        xyz_ref: file.header.xyz_ref,
        cdref: 0.0,
    };
    solve(file, mesh, &p, &vec![0.0; mesh.n_designs]).unwrap()
}

/// (span efficiency, lift slope per radian) of the AR 8 elliptic wing with
/// `n` sections intervals, one strip each, 4 chordwise vortices.
fn elliptic(n: usize) -> (f64, f64) {
    let w = EllipticWing {
        intervals: n,
        n_span: 1,
        n_chord: 4,
        ..Default::default()
    };
    let file = parse_avl(&w.avl_text().unwrap()).unwrap();
    let mesh = Mesh::from_avl(&file, Path::new("."), false).unwrap();
    let alpha = 0.05;
    let s = solve_at(&file, &mesh, alpha, Vec::new());
    (s.far_field.value.spanef, s.totals.loads.cl / alpha)
}

/// The Trefftz-plane span efficiency of the elliptic wing comes down to 1
/// as the mesh is refined: 1.081 at 8 intervals, 1.0010 at 256, each
/// doubling at least halving the excess. Values above 1 break Munk's
/// bound (no planar wake of span b has less induced drag than the elliptic
/// load): they are discretization error of the lattice's Trefftz sum, which
/// VOLAR shares with AVL (`atpforc.f` TPFORC is ported bit for bit). The
/// lift slope converges too: each doubling at least shrinks its change by
/// a quarter.
#[test]
fn elliptic_wing_refinement_tends_to_munk_and_a_converged_slope() {
    let ns = [8, 16, 32, 64, 128, 256];
    let r: Vec<(f64, f64)> = ns.iter().map(|&n| elliptic(n)).collect();
    for (k, w) in r.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let (ea, eb) = (a.0 - 1.0, b.0 - 1.0);
        assert!(eb > 0.0 && eb < ea, "n {}: e {} then {}", ns[k], a.0, b.0);
        let ratio = eb / ea;
        assert!(
            (0.2..0.5).contains(&ratio),
            "n {} -> {}: excess ratio {ratio}",
            ns[k],
            ns[k + 1]
        );
    }
    let last = r[r.len() - 1].0 - 1.0;
    assert!(last < 1.1e-3, "e at 256 intervals: {}", 1.0 + last);
    let d: Vec<f64> = r.windows(2).map(|w| w[1].1 - w[0].1).collect();
    for w in d.windows(2) {
        assert!(
            w[1] < 0.0 && w[0] < 0.0,
            "slope falls with refinement: {d:?}"
        );
        assert!(w[1].abs() < 0.75 * w[0].abs(), "slope converges: {d:?}");
    }
}

/// `controls.rs`'s `loads_are_quadratic_in_deflection` on b737 and supra.
#[test]
fn loads_are_quadratic_in_deflection_on_the_big_samples() {
    for case in ["b737", "supra"] {
        let path = volar_testdata::sample_path(&format!("{case}.avl"));
        let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
        let file = parse_avl(&text).unwrap();
        let mesh = Mesh::from_avl(&file, path.parent().unwrap(), false).unwrap();
        for n in 0..mesh.n_controls {
            let l: Vec<[f64; 4]> = [0.0, 10.0, 20.0, 30.0]
                .iter()
                .map(|&deg| {
                    let mut d = vec![0.0; mesh.n_controls];
                    d[n] = deg;
                    let t = solve_at(&file, &mesh, 3.0 * DTR, d).totals.loads;
                    [t.cl, t.cy, t.cm.x, t.cm.y]
                })
                .collect();
            for k in 0..4 {
                let third = l[3][k] - 3.0 * l[2][k] + 3.0 * l[1][k] - l[0][k];
                let scale = l.iter().map(|r| r[k].abs()).fold(1e-3, f64::max);
                assert!(
                    third.abs() <= 1e-12 * scale,
                    "{case} control {n} total {k}: third difference {third:e} of {scale:e}"
                );
            }
        }
    }
}
