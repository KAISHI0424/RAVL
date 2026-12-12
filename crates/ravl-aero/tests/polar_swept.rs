//! T1121: sweep-corrected section coefficients (simple sweep theory,
//! `PolarSetup::swept`). On an unswept rectangular wing the swept setup
//! solves bit for bit as the plain one (every cosine is 1); on a wing of
//! 30 degrees quarter-chord sweep each strip's cd and cm are the polar's
//! at `cl / cos^2` times `cos^2`, checked against the lookups by hand
//! (bit for bit through `solve_with_polar_moments`, and each asked cd to
//! 1e-12 of the hand formula), and the solve differs from the plain one.
//! T1130: `PolarSession::swept` switches it on with the swept Mach numbers.
//! T1133: `PolarSession::strip_polars` labels each strip with its conditions.
//! T1134: `PolarSession::strip_polar_with_table` pairs it with the lookups.

use ravl_aero::exec::{OperatingPoint, Prepared};
use ravl_aero::polar::{
    PolarSetup, SpanPolars, lookup, quarter_chord_sweep_cos, solve_with_polar_setup, strip_lookup,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;
use ravl_io::polar::read_polar_csv;

const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   1e6,0,-6,-0.5,0.012,-0.02\n1e6,0,0,0.1,0.008,-0.04\n\
                   1e6,0,6,0.7,0.011,-0.05\n1e6,0,14,1.3,0.030,-0.06\n";

fn wing(x_tip: f64) -> String {
    format!(
        "Swept\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n4 1.0 10 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n{x_tip} 4 0 1 0\n"
    )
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

fn polars() -> SpanPolars {
    SpanPolars {
        tables: vec![read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0); 2]],
    }
}

#[test]
fn unswept_wing_is_unchanged() {
    let file = parse_avl(&wing(0.0)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let polars = polars();
    let plain = PolarSetup::new(&polars, &file).unwrap();
    let swept = PolarSetup::new(&polars, &file).unwrap().swept(&mesh);
    assert!(swept.sweep_cos.as_ref().unwrap().iter().all(|&c| c == 1.0));
    let re = vec![1e6; mesh.strips.len()];
    for alpha in [0.0, 0.05, 0.12] {
        let a = solve_with_polar_setup(&p, &file, &mesh, &at(alpha), &[], Some(&plain), &re);
        let b = solve_with_polar_setup(&p, &file, &mesh, &at(alpha), &[], Some(&swept), &re);
        assert_eq!(a, b, "alpha {alpha}");
    }
}

#[test]
fn swept_wing_uses_the_normal_section_coefficients() {
    // Quarter-chord line at 30 degrees: tip leading edge 4 tan 30 aft.
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let polars = polars();
    let plain = PolarSetup::new(&polars, &file).unwrap();
    let swept = PolarSetup::new(&polars, &file).unwrap().swept(&mesh);
    let cos = swept.sweep_cos.clone().unwrap();
    let cos30 = 30f64.to_radians().cos();
    for (j, &c) in cos.iter().enumerate() {
        assert!((c - cos30).abs() < 1e-12, "strip {j}: {c}");
        assert_eq!(c, quarter_chord_sweep_cos(&mesh.strips[j]));
    }
    let n = mesh.strips.len();
    let re = vec![1e6; n];
    let w = &plain.weights;
    let asked = std::cell::RefCell::new(vec![None; n]);
    let hand = |j: usize, cl: f64| {
        let c2 = cos[j] * cos[j];
        strip_lookup(&polars, &w[j], cl / c2, 1e6, 0.0).map(|s| (s.cd * c2, s.cm * c2, s))
    };
    let drag = |j: usize, cl: f64| {
        let r = hand(j, cl);
        asked.borrow_mut()[j] = r.map(|(cd, _, _)| (cl, cd));
        r.map(|(cd, _, s)| (cd, s.dcd_dcl))
    };
    let moment = |j: usize, cl: f64| hand(j, cl).map(|(_, cm, s)| (cm, s.dcm_dcl));
    for alpha in [0.02, 0.1] {
        let want = p
            .solve_with_polar_moments(&file, &mesh, &at(alpha), &[], &drag, &moment)
            .unwrap();
        let got =
            solve_with_polar_setup(&p, &file, &mesh, &at(alpha), &[], Some(&swept), &re).unwrap();
        assert_eq!(got, want, "alpha {alpha}");
        // Each strip's last asked cd against the formula from `lookup`
        // (both sections share the table: no blending).
        for (j, a) in asked.borrow().iter().enumerate() {
            let (cl, cd) = a.expect("every strip has a polar");
            let c2 = cos[j] * cos[j];
            let formula = lookup(&polars.tables[0], cl / c2, 1e6, 0.0).cd * c2;
            assert!((cd - formula).abs() <= 1e-12 * formula.abs(), "strip {j}");
        }
        let base =
            solve_with_polar_setup(&p, &file, &mesh, &at(alpha), &[], Some(&plain), &re).unwrap();
        assert_ne!(got.totals.cdv, base.totals.cdv, "alpha {alpha}");
    }
}

#[test]
#[should_panic(expected = "one sweep cosine per strip")]
fn a_short_cosine_list_panics() {
    let file = parse_avl(&wing(0.0)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let polars = polars();
    let mut setup = PolarSetup::new(&polars, &file).unwrap();
    setup.sweep_cos = Some(vec![1.0; 3]);
    let re = vec![1e6; mesh.strips.len()];
    let _ = solve_with_polar_setup(&p, &file, &mesh, &at(0.0), &[], Some(&setup), &re);
}

/// T1130: a polar session with sweep theory switched on solves as
/// `solve_with_conditions` with a swept setup and swept strip Mach numbers
/// (`strip_conditions_swept`), bit for bit; switched off it is unchanged;
/// switching on twice changes nothing more.
#[test]
fn swept_polar_session() {
    use ravl_aero::polar::{
        PolarSession, StripConditions, solve_with_conditions, strip_conditions_swept,
    };
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let mut parval = [0.0; ravl_dyn::sysmat::ip::TOT];
    parval[ravl_dyn::sysmat::ip::VEE] = 30.0;
    parval[ravl_dyn::sysmat::ip::RHO] = 1.225;
    parval[ravl_io::run::tables::Parameter::Mach as usize] = 0.4;
    let swept_conditions = strip_conditions_swept(&mesh, &parval, 1.0).unwrap();
    let plain_conditions = StripConditions {
        mach: vec![0.4; mesh.strips.len()],
        ..swept_conditions.clone()
    };
    let p = Prepared::new(&file, &mesh, 0.4, xyz, xyz).unwrap();
    let plain = PolarSession::new(polars(), &file, &mesh, plain_conditions.clone()).unwrap();
    let swept = plain.clone().swept(&mesh);
    assert_eq!(swept.conditions, swept_conditions);
    assert_eq!(swept.clone().swept(&mesh), swept);
    let polars = polars();
    let setup = PolarSetup::new(&polars, &file).unwrap();
    let swept_setup = PolarSetup::new(&polars, &file).unwrap().swept(&mesh);
    let point = OperatingPoint {
        mach: 0.4,
        ..at(0.08)
    };
    assert_eq!(
        swept.solve(&p, &file, &mesh, &point, &[]),
        solve_with_conditions(
            &p,
            &file,
            &mesh,
            &point,
            &[],
            &swept_setup,
            &swept_conditions
        )
    );
    assert_eq!(
        plain.solve(&p, &file, &mesh, &point, &[]),
        solve_with_conditions(&p, &file, &mesh, &point, &[], &setup, &plain_conditions)
    );
    assert_ne!(
        swept
            .solve(&p, &file, &mesh, &point, &[])
            .unwrap()
            .totals
            .cdv,
        plain
            .solve(&p, &file, &mesh, &point, &[])
            .unwrap()
            .totals
            .cdv
    );
}

/// T1133: a session's strip polars over a 5-state alpha sweep solved
/// through it equal `strip_polars` at the session's Reynolds numbers bit
/// for bit, each set carrying its strip's Mach number (the swept one when
/// sweep theory is on).
#[test]
fn session_strip_polars() {
    use ravl_aero::polar::{PolarSession, strip_conditions_swept, strip_polars};
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let mut parval = [0.0; ravl_dyn::sysmat::ip::TOT];
    parval[ravl_dyn::sysmat::ip::VEE] = 30.0;
    parval[ravl_dyn::sysmat::ip::RHO] = 1.225;
    parval[ravl_io::run::tables::Parameter::Mach as usize] = 0.3;
    let swept_conditions = strip_conditions_swept(&mesh, &parval, 1.0).unwrap();
    let n = mesh.strips.len();
    let plain_conditions = ravl_aero::polar::StripConditions {
        mach: vec![0.3; n],
        ..swept_conditions.clone()
    };
    let p = Prepared::new(&file, &mesh, 0.3, xyz, xyz).unwrap();
    let plain = PolarSession::new(polars(), &file, &mesh, plain_conditions).unwrap();
    let swept = plain.clone().swept(&mesh);
    let points: Vec<OperatingPoint> = (0..5)
        .map(|i| OperatingPoint {
            mach: 0.3,
            ..at(f64::from(i).mul_add(0.03, -0.02))
        })
        .collect();
    for (session, machs) in [
        (&plain, vec![0.3; n]),
        (&swept, swept_conditions.mach.clone()),
    ] {
        let sols: Vec<_> = session
            .sweep(&p, &file, &mesh, &points, &[])
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let got = session.strip_polars(&mesh, &points, &sols).unwrap();
        let mut want = strip_polars(&mesh, &points, &sols, &session.conditions.reynolds).unwrap();
        for (j, set) in want.iter_mut().enumerate() {
            assert_eq!(set.mach, 0.3);
            set.mach = machs[j];
        }
        assert_eq!(got, want);
    }
    // Errors pass through.
    assert_eq!(
        plain.strip_polars(&mesh, &[], &[]).unwrap_err().to_string(),
        "no states"
    );
}

/// T1134: a strip's sweep polar beside its section table: each row's cd
/// and cm equal the strip's lookup at the row's cl bit for bit (swept:
/// at cl / cos^2, scaled by cos^2); a strip without a polar gives `None`.
#[test]
fn strip_polar_beside_its_table() {
    use ravl_aero::polar::{PolarSession, StripConditions};
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let n = mesh.strips.len();
    let conditions = StripConditions {
        reynolds: (0..n).map(|j| 8e5 + 1e4 * j as f64).collect(),
        mach: vec![0.0; n],
    };
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let plain = PolarSession::new(polars(), &file, &mesh, conditions).unwrap();
    let swept = plain.clone().swept(&mesh);
    let points: Vec<OperatingPoint> = (0..4).map(|i| at(0.03 * f64::from(i))).collect();
    for session in [&plain, &swept] {
        let sols: Vec<_> = session
            .sweep(&p, &file, &mesh, &points, &[])
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let sets = session.strip_polars(&mesh, &points, &sols).unwrap();
        for (j, set) in sets.iter().enumerate() {
            let got = session.strip_polar_with_table(j, set).unwrap();
            assert_eq!(got.len(), set.cl.len());
            let c2 = session.sweep_cos.as_ref().map_or(1.0, |c| c[j] * c[j]);
            for (row, &cl) in got.iter().zip(&set.cl) {
                let w = strip_lookup(
                    &session.polars,
                    &session.weights[j],
                    cl / c2,
                    session.conditions.reynolds[j],
                    0.0,
                )
                .unwrap();
                let want = if session.sweep_cos.is_some() {
                    (w.cd * c2, w.cm * c2)
                } else {
                    (w.cd, w.cm)
                };
                assert_eq!(row.0.to_bits(), want.0.to_bits(), "strip {j}");
                assert_eq!(row.1.to_bits(), want.1.to_bits(), "strip {j}");
            }
        }
    }
    // No polar on the wing: `None`.
    let mut bare = plain.clone();
    bare.polars.sections = vec![vec![None, None]];
    let set = &bare
        .strip_polars(
            &mesh,
            &points[..1],
            &[p.solve(&file, &mesh, &points[0], &[]).unwrap()],
        )
        .unwrap()[0];
    assert_eq!(bare.strip_polar_with_table(0, set), None);
}
