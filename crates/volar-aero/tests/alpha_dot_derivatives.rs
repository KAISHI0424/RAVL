//! T1022 (plan A4): alpha-dot force and moment derivatives from the
//! wake lag. `Prepared::circulation_coefficients` equals AVL's own unit
//! sensitivities where the base circulation vanishes (a flat wing and
//! tail at alpha 0, where only the circulation change makes force);
//! Cm per alpha-hat of a wing-tail model is within 10 % of Etkin and
//! Reid's tail-lag estimate -2 a_t V_H (l_t / c) d(epsilon)/d(alpha) with
//! a_t and d(epsilon)/d(alpha) from the same lattice; a wing alone has no
//! alpha-dot derivatives.

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::lag::{alpha_dot_derivatives, lag_distances, lag_gamma, surface_normalwash};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.25, 0.0, 0.0];

/// Rectangular wing (chord 1, half span 4) and, if `tail_x` is given, a
/// rectangular tail (chord 0.5, half span 1.5) at x `tail_x`, z 0.3.
fn model(tail_x: Option<f64>, sref: f64) -> (AvlFile, Mesh) {
    let mut src = format!(
        "Wing and tail\n0.0\n0 0 0.0\n{sref} 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n8 1.0 16 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n"
    );
    if let Some(x) = tail_x {
        src += &format!(
            "SURFACE\nTail\n6 1.0 8 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
             SECTION\n{x} 0 0.3 0.5 0\nSECTION\n{x} 1.5 0.3 0.5 0\n"
        );
    }
    let avl = parse_avl(&src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

fn tail_alone(x: f64) -> (AvlFile, Mesh) {
    let src = format!(
        "Tail\n0.0\n0 0 0.0\n1.5 0.5 3.0\n{} 0.0 0.3\n0.0\n\
         SURFACE\nTail\n6 1.0 8 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n{x} 0 0.3 0.5 0\nSECTION\n{x} 1.5 0.3 0.5 0\n",
        x + 0.125
    );
    let avl = parse_avl(&src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

fn level(xyz_ref: [f64; 3]) -> OperatingPoint {
    OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref,
        cdref: 0.0,
    }
}

#[test]
fn circulation_forces_equal_avls_unit_sensitivities_at_zero_load() {
    let (avl, mesh) = model(Some(4.0), 8.0);
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let pt = level(XREF);
    let sol = p.solve(&avl, &mesh, &pt, &[]).unwrap();
    for u in [2, 4] {
        let (cf, cm) = p
            .circulation_coefficients(&avl, &mesh, &pt, &[], p.unit_gamma(u))
            .unwrap();
        let d = &sol.totals.derivs.u[u];
        let want = [d.cf.x, d.cf.y, d.cf.z, d.cm.x, d.cm.y, d.cm.z];
        let got = [cf[0], cf[1], cf[2], cm[0], cm[1], cm[2]];
        let peak = want.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for (g, w) in got.iter().zip(&want) {
            assert!(
                (g - w).abs() <= 1e-12 * peak,
                "unit {u}: {got:?} vs {want:?}"
            );
        }
    }
}

/// Etkin and Reid's tail-lag estimate against VOLAR for one tail arm.
/// Returns (VOLAR's Cm_alphadot, Etkin's value, VOLAR with every lag set
/// to Etkin's l_t).
///
/// d(epsilon)/d(alpha) comes from the same lattice: the tail's pitching
/// moment answering the wing's normalwash per unit alpha (on the tail's
/// rows only), over its moment per unit tail angle. a_t is the isolated
/// tail's lift slope on its own area.
fn etkin_case(tail_x: f64) -> (f64, f64, f64) {
    let sref = 8.0;
    let (avl, mesh) = model(Some(tail_x), sref);
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let pt = level(XREF);
    let d = alpha_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
    assert!(d.cm[1] < 0.0 && d.cl > 0.0, "{d:?}");

    let n = mesh.vortices.len();
    let wing_n: usize = mesh.surfaces[..2]
        .iter()
        .map(|s| s.n_span * s.n_chord)
        .sum();
    // Pitching moment of the circulation that cancels normalwash `dw`.
    let cm_of = |dw: &[f64]| {
        let rhs: Vec<f64> = dw.iter().map(|x| -x).collect();
        let g = p.lu().solve(&rhs).unwrap();
        p.circulation_coefficients(&avl, &mesh, &pt, &[], &g)
            .unwrap()
            .1[1]
    };
    let parts = surface_normalwash(&mesh, p.aic(), p.unit_gamma(2));
    let wing_wash: Vec<f64> = (0..n)
        .map(|k| {
            if k >= wing_n {
                parts[0][k] + parts[1][k]
            } else {
                0.0
            }
        })
        .collect();
    let unit_angle: Vec<f64> = (0..n)
        .map(|k| if k >= wing_n { 1.0 } else { 0.0 })
        .collect();
    // Normalwash is positive up: the wing's downwash is negative.
    let deps = -cm_of(&wing_wash) / cm_of(&unit_angle);
    assert!(deps > 0.05 && deps < 0.8, "{deps}");

    let (tavl, tmesh) = tail_alone(tail_x);
    let tref = [tail_x + 0.125, 0.0, 0.3];
    let tp = Prepared::new(&tavl, &tmesh, 0.0, tref, tref).unwrap();
    let a_t = tp
        .solve(&tavl, &tmesh, &level(tref), &[])
        .unwrap()
        .totals
        .derivs
        .u[2]
        .cl;
    let (s_t, c) = (1.5, 1.0);
    let l_t = tail_x + 0.125 - XREF[0];
    let v_h = s_t * l_t / (sref * c);
    let etkin = -2.0 * a_t * v_h * (l_t / c) * deps;

    // The same lattice with every lag equal to l_t: Etkin's assumption.
    let gu = p.unit_gammas_at(&pt, &[]);
    let mut pairs = lag_distances(&mesh);
    for q in &mut pairs {
        q.distance.iter_mut().for_each(|x| *x = l_t);
    }
    let g = lag_gamma(&mesh, p.aic(), p.lu(), &gu[2], &pairs, 1.0).unwrap();
    let g: Vec<f64> = g.iter().map(|x| x * 2.0 / c).collect();
    let uniform = p
        .circulation_coefficients(&avl, &mesh, &pt, &[], &g)
        .unwrap()
        .1[1];
    eprintln!(
        "tail at x {tail_x}: deps {deps:.4}, a_t {a_t:.4}, V_H {v_h:.4}: Etkin {etkin:.4}, \
         VOLAR {:.4}, uniform lag {uniform:.4}",
        d.cm[1]
    );
    (d.cm[1], etkin, uniform)
}

#[test]
fn cm_alpha_dot_against_etkins_tail_lag() {
    let mut last_gap = f64::INFINITY;
    for tail_x in [4.0, 8.0, 16.0] {
        let (volar, etkin, uniform) = etkin_case(tail_x);
        let gap = (volar - etkin).abs() / etkin.abs();
        // Within 10 % of Etkin and Reid's formula.
        assert!(gap <= 0.10, "tail at {tail_x}: {volar} vs {etkin}");
        // With Etkin's single lag l_t the lattice gives his formula to 1 %:
        // the rest of the gap is the lags VOLAR takes per vortex (each
        // control point lies a little further behind the wing's load than
        // the tail's aerodynamic centre), so it shrinks as the arm grows.
        assert!(
            (uniform - etkin).abs() <= 0.01 * etkin.abs(),
            "tail at {tail_x}: {uniform} vs {etkin}"
        );
        assert!(volar < uniform, "longer lags give more damping");
        assert!(
            gap < last_gap,
            "tail at {tail_x}: gap {gap} not below {last_gap}"
        );
        last_gap = gap;
    }
}

#[test]
fn a_wing_alone_has_none() {
    let (avl, mesh) = model(None, 8.0);
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let d = alpha_dot_derivatives(&p, &avl, &mesh, &level(XREF), &[]).unwrap();
    assert_eq!(d.cf, [0.0; 3]);
    assert_eq!(d.cm, [0.0; 3]);
}
