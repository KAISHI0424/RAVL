//! T1021 (plan A3): the alpha-dot circulation from the lagged upstream
//! normalwash, one back-substitution with the setup's own LU. Linear in
//! the lag; it answers its right-hand side; the tail's added lift is
//! positive (the tail sees the wing's downwash late, so less of it while
//! alpha rises); a wing alone gives zero circulation exactly.

use volar_aero::exec::Prepared;
use volar_aero::lag::{LagPair, lag_distances, lag_gamma, lag_normalwash, normalwash};
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::runs_dir;

/// The z freestream unit (alpha at alpha 0).
const UNIT_Z: usize = 2;

fn model(tail: bool) -> (AvlFile, Mesh) {
    let mut src = String::from(
        "Wing and tail\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n6 1.0 10 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0.1 4 0 0.7 0\n",
    );
    if tail {
        src += "SURFACE\nTail\n4 1.0 6 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
                SECTION\n4 0 0.3 0.5 0\nSECTION\n4.2 1.5 0.3 0.35 0\n";
    }
    let avl = parse_avl(&src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

fn peak(v: &[f64]) -> f64 {
    v.iter().fold(0.0f64, |m, x| m.max(x.abs()))
}

#[test]
fn linear_in_the_lag_and_answers_its_rhs() {
    let (avl, mesh) = model(true);
    let p = Prepared::new(&avl, &mesh, 0.0, [0.25, 0.0, 0.0], [0.25, 0.0, 0.0]).unwrap();
    let gam = p.unit_gamma(UNIT_Z);
    let pairs = lag_distances(&mesh);
    assert_eq!(pairs.len(), 4);
    let vinf = 1.0;
    let g1 = lag_gamma(&mesh, p.aic(), p.lu(), gam, &pairs, vinf).unwrap();
    let twice: Vec<LagPair> = pairs
        .iter()
        .map(|q| LagPair {
            distance: q.distance.iter().map(|d| 2.0 * d).collect(),
            ..q.clone()
        })
        .collect();
    let g2 = lag_gamma(&mesh, p.aic(), p.lu(), gam, &twice, vinf).unwrap();
    let pk = peak(&g1);
    assert!(pk > 1e-3, "{pk}");
    for (a, b) in g1.iter().zip(&g2) {
        assert!((b - 2.0 * a).abs() <= 1e-12 * pk, "{a} {b}");
    }
    // Speed: the lag time is lag / V.
    let g3 = lag_gamma(&mesh, p.aic(), p.lu(), gam, &pairs, 4.0).unwrap();
    for (a, c) in g1.iter().zip(&g3) {
        assert!((4.0 * c - a).abs() <= 1e-12 * pk);
    }
    // AIC g1 cancels the added normalwash.
    let dw = lag_normalwash(&mesh, p.aic(), gam, &pairs, vinf);
    let w = normalwash(p.aic(), &g1);
    for (x, y) in w.iter().zip(&dw) {
        assert!((x + y).abs() <= 1e-12 * peak(&dw), "{x} {y}");
    }
    // Only the tail's control points get a right-hand side.
    let wing_n: usize = mesh.surfaces[..2]
        .iter()
        .map(|s| s.n_span * s.n_chord)
        .sum();
    assert!(dw[..wing_n].iter().all(|x| *x == 0.0));
    assert!(dw[wing_n..].iter().any(|x| *x != 0.0));
    // The tail's added circulation is positive (lift up).
    let tail: f64 = g1[wing_n..].iter().sum();
    assert!(tail > 0.0, "{tail}");
}

#[test]
fn a_wing_alone_gives_zero() {
    let (avl, mesh) = model(false);
    let p = Prepared::new(&avl, &mesh, 0.0, [0.25, 0.0, 0.0], [0.25, 0.0, 0.0]).unwrap();
    let pairs = lag_distances(&mesh);
    assert!(pairs.is_empty());
    let g = lag_gamma(&mesh, p.aic(), p.lu(), p.unit_gamma(UNIT_Z), &pairs, 1.0).unwrap();
    assert!(g.iter().all(|x| *x == 0.0));
}
