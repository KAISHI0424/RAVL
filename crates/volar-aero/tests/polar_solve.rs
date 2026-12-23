//! T1078: a solve with span polars in one call. On a temp case with a
//! `.polars` side file, `solve_with_span_polars` at the run case's
//! Reynolds numbers equals `polar_drag` and `polar_moment` handed to
//! `Prepared::solve_with_polar_moments` by hand, bit for bit; without
//! polars it equals `Prepared::solve` bit for bit; a Reynolds list of the
//! wrong length is refused with the exact message.

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::polar::{
    PolarSolveError, case_polars, isa, polar_drag, polar_moment, solve_with_span_polars,
    strip_reynolds, strip_weights,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::load;

const AVL: &str = "Side\n0.0\n0 0 0.0\n6.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
                   SURFACE\nWing\n4 1.0 8 1.0\nYDUPLICATE\n0.0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0.2 2 0 0.7 0\nSECTION\n0.5 4 0 0.4 0\n";
const ROOT: &str = "re,mach,alpha,cl,cd,cm\n\
                    5e5,0,-4,-0.3,0.011,-0.02\n5e5,0,8,0.9,0.016,-0.05\n\
                    2e6,0,-4,-0.32,0.008,-0.025\n2e6,0,8,0.95,0.012,-0.055\n";
const TIP: &str = "re,mach,alpha,cl,cd,cm\n1e6,0,-4,-0.2,0.010,0.01\n1e6,0,8,0.7,0.020,-0.01\n";

fn folder(test: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-polar-solve-{}-{test}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("wing.avl"), AVL).unwrap();
    std::fs::write(d.join("root.csv"), ROOT).unwrap();
    std::fs::write(d.join("tip.csv"), TIP).unwrap();
    d
}

fn at(alpha: f64) -> OperatingPoint {
    OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: [0.25, 0.0, 0.0],
        cdref: 0.0,
    }
}

#[test]
fn one_call_equals_the_pieces() {
    let d = folder("pieces");
    std::fs::write(
        d.join("wing.polars"),
        "Wing, 1, root.csv\nWing, 2, root.csv\nWing, 3, tip.csv\n",
    )
    .unwrap();
    let case = load(&d.join("wing.avl")).unwrap();
    let polars = case_polars(&case).unwrap().expect("side file");
    let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&case.avl, &mesh, 0.0, xyz, xyz).unwrap();
    let re = strip_reynolds(&mesh, 30.0, 1.0, &isa(1000.0).unwrap());
    assert!(re.iter().all(|&r| r > 5e5 && r < 3e6), "{re:?}");
    let weights = strip_weights(&case.avl).unwrap();
    for alpha in [0.0, 0.05, 0.12] {
        let point = at(alpha);
        let drag = polar_drag(&polars, &weights, &re, point.mach);
        let moment = polar_moment(&polars, &weights, &re, point.mach);
        let want = p
            .solve_with_polar_moments(&case.avl, &mesh, &point, &[], &drag, &moment)
            .unwrap();
        let got =
            solve_with_span_polars(&p, &case.avl, &mesh, &point, &[], Some(&polars), &re).unwrap();
        assert_eq!(got, want, "alpha {alpha}");
        // The polars change the answer (not a vacuous comparison).
        let plain = p.solve(&case.avl, &mesh, &point, &[]).unwrap();
        assert!(got.totals.cdv > plain.totals.cdv + 1e-4, "alpha {alpha}");
        assert_ne!(got.totals.loads.cm.y, plain.totals.loads.cm.y);
    }
}

#[test]
fn no_polars_equals_solve() {
    let d = folder("none");
    let case = load(&d.join("wing.avl")).unwrap();
    assert_eq!(case_polars(&case).unwrap(), None);
    let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&case.avl, &mesh, 0.0, xyz, xyz).unwrap();
    for alpha in [0.0, 0.08] {
        let want = p.solve(&case.avl, &mesh, &at(alpha), &[]).unwrap();
        let got = solve_with_span_polars(&p, &case.avl, &mesh, &at(alpha), &[], None, &[]).unwrap();
        assert_eq!(got, want);
    }
}

#[test]
fn wrong_reynolds_count_is_refused() {
    let d = folder("count");
    std::fs::write(d.join("wing.polars"), "Wing, 1, root.csv\n").unwrap();
    let case = load(&d.join("wing.avl")).unwrap();
    let polars = case_polars(&case).unwrap().unwrap();
    let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&case.avl, &mesh, 0.0, xyz, xyz).unwrap();
    let err = solve_with_span_polars(&p, &case.avl, &mesh, &at(0.0), &[], Some(&polars), &[1e6])
        .unwrap_err();
    assert_eq!(
        err,
        PolarSolveError::StripCount {
            strips: 16,
            reynolds: 1
        }
    );
    assert_eq!(
        err.to_string(),
        "1 Reynolds numbers for 16 strips: give one per strip"
    );
}

/// T1089: a `PolarSetup` built once gives every state exactly what
/// `solve_with_span_polars` gives it; a setup of another configuration
/// (another strip count) is refused.
#[test]
fn polar_setup_equals_the_one_call() {
    use volar_aero::polar::{PolarSetup, solve_with_polar_setup};
    let d = folder("setup");
    std::fs::write(
        d.join("wing.polars"),
        "Wing, 1, root.csv\nWing, 2, root.csv\nWing, 3, tip.csv\n",
    )
    .unwrap();
    let case = load(&d.join("wing.avl")).unwrap();
    let polars = case_polars(&case).unwrap().unwrap();
    let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&case.avl, &mesh, 0.0, xyz, xyz).unwrap();
    let re = strip_reynolds(&mesh, 30.0, 1.0, &isa(1000.0).unwrap());
    let setup = PolarSetup::new(&polars, &case.avl).unwrap();
    assert_eq!(setup.weights, strip_weights(&case.avl).unwrap());
    for alpha in [-0.1, 0.0, 0.05, 0.12, 0.3] {
        let want =
            solve_with_span_polars(&p, &case.avl, &mesh, &at(alpha), &[], Some(&polars), &re);
        let got = solve_with_polar_setup(&p, &case.avl, &mesh, &at(alpha), &[], Some(&setup), &re);
        assert_eq!(got, want, "alpha {alpha}");
    }
    let none = solve_with_polar_setup(&p, &case.avl, &mesh, &at(0.1), &[], None, &[]).unwrap();
    assert_eq!(none, p.solve(&case.avl, &mesh, &at(0.1), &[]).unwrap());
    let mut short = setup.clone();
    short.weights.pop();
    assert_eq!(
        solve_with_polar_setup(&p, &case.avl, &mesh, &at(0.1), &[], Some(&short), &re),
        Err(PolarSolveError::StripCount {
            strips: 16,
            reynolds: 16
        })
    );
}

/// T1095: strip conditions. Every strip at the point's Mach number equals
/// `solve_with_polar_setup` bit for bit; one strip at Mach 0.5 equals a
/// solve whose polar closures look that strip (only) up at 0.5.
#[test]
fn strip_conditions_set_each_strips_mach() {
    use volar_aero::polar::{
        PolarSetup, SpanPolars, StripConditions, solve_with_conditions, solve_with_polar_setup,
        strip_lookup,
    };
    use volar_io::polar::read_polar_csv;
    let d = folder("conditions");
    let case = load(&d.join("wing.avl")).unwrap();
    let mesh = Mesh::from_avl(&case.avl, &d, false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&case.avl, &mesh, 0.0, xyz, xyz).unwrap();
    let table = read_polar_csv(
        "re,mach,alpha,cl,cd,cm\n\
         1e6,0,-4,-0.3,0.009,-0.02\n1e6,0,8,0.9,0.013,-0.05\n\
         1e6,0.6,-4,-0.36,0.012,-0.03\n1e6,0.6,8,1.1,0.019,-0.08\n",
    )
    .unwrap();
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![table],
        sections: vec![vec![Some(0); 3]],
    };
    let setup = PolarSetup::new(&polars, &case.avl).unwrap();
    let n = mesh.strips.len();
    let re = vec![1e6; n];
    let same = StripConditions {
        reynolds: re.clone(),
        mach: vec![0.0; n],
    };
    for alpha in [0.0, 0.07] {
        let want = solve_with_polar_setup(&p, &case.avl, &mesh, &at(alpha), &[], Some(&setup), &re);
        let got = solve_with_conditions(&p, &case.avl, &mesh, &at(alpha), &[], &setup, &same);
        assert_eq!(got, want, "alpha {alpha}");
    }
    let k = 5;
    let mut one = same.clone();
    one.mach[k] = 0.5;
    let mach = |j: usize| if j == k { 0.5 } else { 0.0 };
    let w = &setup.weights;
    let drag = |j: usize, cl: f64| {
        strip_lookup(&polars, &w[j], cl, 1e6, mach(j)).map(|s| (s.cd, s.dcd_dcl))
    };
    let moment = |j: usize, cl: f64| {
        strip_lookup(&polars, &w[j], cl, 1e6, mach(j)).map(|s| (s.cm, s.dcm_dcl))
    };
    let want = p
        .solve_with_polar_moments(&case.avl, &mesh, &at(0.07), &[], &drag, &moment)
        .unwrap();
    let got = solve_with_conditions(&p, &case.avl, &mesh, &at(0.07), &[], &setup, &one).unwrap();
    assert_eq!(got, want);
    let base = solve_with_conditions(&p, &case.avl, &mesh, &at(0.07), &[], &setup, &same).unwrap();
    assert!(
        got.totals.cdv > base.totals.cdv,
        "Mach 0.5 raises that strip's cd"
    );
    let mut short = same;
    short.mach.pop();
    assert!(matches!(
        solve_with_conditions(&p, &case.avl, &mesh, &at(0.0), &[], &setup, &short),
        Err(PolarSolveError::MachCount {
            strips: 16,
            mach: 15
        })
    ));
}
