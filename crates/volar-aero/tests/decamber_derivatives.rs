//! T1038: derivatives with respect to alpha at a stalled, decambered
//! state (`volar_aero::decamber::alpha_derivative`), from the converged
//! Newton system by the chain rule, against central differences of the
//! decambered solve itself (`decamber` at alpha +- h, started from the
//! converged decambering) on the rectangular wing of T1037 at three
//! angles past stall onset (16, 17 and 18 deg; onset at 16 deg). The
//! section polar is piecewise linear, so away from its rows the residual
//! is linear in alpha and the differences carry only round-off: the
//! check is 1e-6 of the largest strip derivative, per strip and for the
//! wing.

use volar_aero::decamber::{DecamberOptions, Decambered, StripSection, alpha_derivative, decamber};
use volar_aero::exec::{OperatingPoint, Prepared};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_io::polar::PolarSet;

const AVL: &str = "Wing\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
                   SURFACE\nWing\n6 1.0 12 1.0\nYDUPLICATE\n0.0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n";

fn stalling() -> PolarSet {
    let two_pi = 2.0 * std::f64::consts::PI;
    let mut rows: Vec<(f64, f64)> = (-10..=10)
        .map(f64::from)
        .map(|a| (a, two_pi * a.to_radians()))
        .collect();
    rows.extend([
        (11.0, 1.17),
        (12.0, 1.21),
        (13.0, 1.24),
        (14.0, 1.25),
        (15.0, 1.23),
        (16.0, 1.18),
        (18.0, 1.05),
        (20.0, 0.95),
        (25.0, 0.85),
        (30.0, 0.80),
        (40.0, 0.80),
    ]);
    PolarSet {
        reynolds: 1e6,
        mach: 0.0,
        alpha: rows.iter().map(|r| r.0).collect(),
        cl: rows.iter().map(|r| r.1).collect(),
        cd: vec![0.01; rows.len()],
        cm: vec![0.0; rows.len()],
    }
}

fn wing_cl(mesh: &Mesh, cl: &[f64]) -> f64 {
    let area: Vec<f64> = mesh.strips.iter().map(|s| s.chord * s.width).collect();
    cl.iter().zip(&area).map(|(c, a)| c * a).sum::<f64>() / area.iter().sum::<f64>()
}

#[test]
fn alpha_derivatives_past_stall_match_central_differences() {
    let file = parse_avl(AVL).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let r = [0.25, 0.0, 0.0];
    let prep = Prepared::new(&file, &mesh, 0.0, r, r).unwrap();
    let camber = prep.strip_camber(&mesh).unwrap();
    let sec = StripSection::new(stalling()).unwrap();
    let sections = vec![Some(sec.clone()); mesh.strips.len()];
    let deldes = vec![0.0; mesh.n_designs];
    let point = |alpha: f64| OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: r,
        cdref: 0.0,
    };
    let tight = DecamberOptions {
        tolerance: 1e-14,
        ..DecamberOptions::default()
    };
    let solve = |alpha: f64, start: &[f64]| -> Decambered {
        let p = point(alpha);
        let cl0 = prep.strip_cl0(&mesh, &p, &deldes);
        let s = camber.matrix(&mesh, volar_aero::vinfab(alpha, 0.0).v, Vec3::ZERO);
        decamber(&cl0, &s, &sections, start, tight).unwrap()
    };
    // Continuation from 0 deg in 1 deg steps.
    let mut start = vec![0.0; mesh.strips.len()];
    let h = 1e-5;
    let mut checked = 0;
    for deg in 0..=18 {
        let alpha = f64::from(deg).to_radians();
        let sol = solve(alpha, &start);
        start.clone_from(&sol.delta);
        if deg < 16 {
            continue;
        }
        // Past onset: some strip's effective angle beyond 14 deg.
        let stalled = (0..mesh.strips.len()).any(|i| {
            sec.curve
                .effective_alpha(sol.cl[i], sol.delta[i])
                .to_degrees()
                > 14.0
        });
        assert!(stalled, "{deg} deg is past onset");
        let d = alpha_derivative(&prep, &mesh, &camber, &point(alpha), &sections, &sol).unwrap();
        let up = solve(alpha + h, &sol.delta);
        let down = solve(alpha - h, &sol.delta);
        let peak = d.cl.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
        assert!(peak > 0.1, "{deg} deg: peak {peak}");
        for i in 0..mesh.strips.len() {
            let fd = (up.cl[i] - down.cl[i]) / (2.0 * h);
            assert!(
                (d.cl[i] - fd).abs() <= 1e-6 * peak,
                "{deg} deg strip {i}: chain rule {} vs differences {fd}",
                d.cl[i]
            );
            let fdd = (up.delta[i] - down.delta[i]) / (2.0 * h);
            assert!(
                (d.delta[i] - fdd).abs() <= 1e-6 * peak,
                "{deg} deg strip {i}: d delta {} vs {fdd}",
                d.delta[i]
            );
        }
        let fd_wing = (wing_cl(&mesh, &up.cl) - wing_cl(&mesh, &down.cl)) / (2.0 * h);
        assert!(
            (d.wing - fd_wing).abs() <= 1e-6 * peak,
            "{deg} deg: wing {} vs {fd_wing}",
            d.wing
        );
        assert_eq!(d.wing, wing_cl(&mesh, &d.cl));
        eprintln!("{deg} deg: dCL/dalpha {} (differences {fd_wing})", d.wing);
        checked += 1;
    }
    assert_eq!(checked, 3);
}
