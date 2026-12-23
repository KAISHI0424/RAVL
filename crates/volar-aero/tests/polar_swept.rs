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
//! T1135: `strip_polars_csv` writes both in one CSV, read back exactly.
//! T1137: `PolarSession::strip_polars_csv_for` does it from a sweep in one call.
//! T1224: `PolarSession::strip_polars_csv_for_with` passes design variables.

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::polar::{
    PolarSetup, SpanPolars, lookup, quarter_chord_sweep_cos, solve_with_polar_setup, strip_lookup,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_io::polar::read_polar_csv;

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
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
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

/// A cosine list that is not one per strip: refused with
/// `PolarSolveError::SweepCount` since T1465 (it panicked before).
#[test]
fn a_short_cosine_list_is_refused() {
    let file = parse_avl(&wing(0.0)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let polars = polars();
    let mut setup = PolarSetup::new(&polars, &file).unwrap();
    setup.sweep_cos = Some(vec![1.0; 3]);
    let re = vec![1e6; mesh.strips.len()];
    let got = solve_with_polar_setup(&p, &file, &mesh, &at(0.0), &[], Some(&setup), &re);
    assert_eq!(
        got.unwrap_err(),
        volar_aero::polar::PolarSolveError::SweepCount {
            strips: mesh.strips.len(),
            cosines: 3,
        }
    );
}

/// T1130: a polar session with sweep theory switched on solves as
/// `solve_with_conditions` with a swept setup and swept strip Mach numbers
/// (`strip_conditions_swept`), bit for bit; switched off it is unchanged;
/// switching on twice changes nothing more.
#[test]
fn swept_polar_session() {
    use volar_aero::polar::{
        PolarSession, StripConditions, solve_with_conditions, strip_conditions_swept,
    };
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let mut parval = [0.0; volar_dyn::sysmat::ip::TOT];
    parval[volar_dyn::sysmat::ip::VEE] = 30.0;
    parval[volar_dyn::sysmat::ip::RHO] = 1.225;
    parval[volar_io::run::tables::Parameter::Mach as usize] = 0.4;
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
    use volar_aero::polar::{PolarSession, strip_conditions_swept, strip_polars};
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let mut parval = [0.0; volar_dyn::sysmat::ip::TOT];
    parval[volar_dyn::sysmat::ip::VEE] = 30.0;
    parval[volar_dyn::sysmat::ip::RHO] = 1.225;
    parval[volar_io::run::tables::Parameter::Mach as usize] = 0.3;
    let swept_conditions = strip_conditions_swept(&mesh, &parval, 1.0).unwrap();
    let n = mesh.strips.len();
    let plain_conditions = volar_aero::polar::StripConditions {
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
    use volar_aero::polar::{PolarSession, StripConditions};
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

/// T1135: the strip polars CSV (strip polars beside their table lookups)
/// round-trips bit for bit on the 30-degree wing's swept sweep, with one
/// strip given no table; the header is exact; malformed text is refused
/// with its line.
#[test]
fn strip_polars_csv_round_trip() {
    use volar_aero::polar::{
        PolarSession, STRIP_POLARS_HEADER, StripConditions, read_strip_polars_csv, strip_polars_csv,
    };
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let n = mesh.strips.len();
    let conditions = StripConditions {
        reynolds: (0..n).map(|j| 7.5e5 + 1234.5 * j as f64).collect(),
        mach: vec![0.2; n],
    };
    let p = Prepared::new(&file, &mesh, 0.2, xyz, xyz).unwrap();
    let session = PolarSession::new(polars(), &file, &mesh, conditions)
        .unwrap()
        .swept(&mesh);
    let points: Vec<OperatingPoint> = (0..5)
        .map(|i| OperatingPoint {
            mach: 0.2,
            ..at(f64::from(i).mul_add(0.025, -0.03))
        })
        .collect();
    let sols: Vec<_> = session
        .sweep(&p, &file, &mesh, &points, &[])
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let sets = session.strip_polars(&mesh, &points, &sols).unwrap();
    let mut tables: Vec<_> = (0..n)
        .map(|j| session.strip_polar_with_table(j, &sets[j]))
        .collect();
    tables[3] = None;
    let text = strip_polars_csv(&sets, &tables).unwrap();
    assert_eq!(text.lines().next(), Some(STRIP_POLARS_HEADER));
    assert_eq!(text.lines().count(), 1 + 5 * n);
    assert!(text.lines().nth(16).unwrap().starts_with("4,"));
    assert!(text.lines().nth(16).unwrap().ends_with(",,"));
    let (back_sets, back_tables) = read_strip_polars_csv(&text).unwrap();
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(back_sets.len(), n);
    for (b, s) in back_sets.iter().zip(&sets) {
        assert_eq!(bits(&[b.reynolds, b.mach]), bits(&[s.reynolds, s.mach]));
        for (vb, vs) in [
            (&b.alpha, &s.alpha),
            (&b.cl, &s.cl),
            (&b.cd, &s.cd),
            (&b.cm, &s.cm),
        ] {
            assert_eq!(bits(vb), bits(vs));
        }
    }
    let tbits = |t: &[Option<Vec<(f64, f64)>>]| {
        t.iter()
            .map(|o| {
                o.as_ref().map(|v| {
                    v.iter()
                        .map(|r| (r.0.to_bits(), r.1.to_bits()))
                        .collect::<Vec<_>>()
                })
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(tbits(&back_tables), tbits(&tables));
    // Write refusals.
    let e = |s: &[volar_io::polar::PolarSet], t: &[Option<Vec<(f64, f64)>>]| {
        strip_polars_csv(s, t).unwrap_err().to_string()
    };
    assert_eq!(
        e(&sets, &tables[1..]),
        format!("{} table entries for {n} strip polars", n - 1)
    );
    let mut short = tables.clone();
    short[2].as_mut().unwrap().pop();
    assert_eq!(e(&sets, &short), "strip 3: the rows differ in length");
    // Read refusals.
    let r = |t: &str| read_strip_polars_csv(t).unwrap_err().to_string();
    let h = STRIP_POLARS_HEADER;
    assert_eq!(r("strip,re\n"), format!("line 1: expected the header {h}"));
    assert_eq!(
        read_strip_polars_csv(&format!("{h}\n")).unwrap(),
        (vec![], vec![])
    );
    let row = "1,1e6,0,2,0.3,0.01,-0.02,0.009,-0.02";
    for (body, line) in [
        ("2,1e6,0,2,0.3,0.01,-0.02,,".to_string(), 2),
        ("0,1e6,0,2,0.3,0.01,-0.02,,".to_string(), 2),
        ("1,1e6,0,2,0.3,0.01,-0.02,0.009,".to_string(), 2),
        ("1,1e6,0,2,0.3,0.01,-0.02,0.009".to_string(), 2),
        ("1,1e6,0,x,0.3,0.01,-0.02,,".to_string(), 2),
        (format!("{row}\n1,2e6,0,3,0.3,0.01,-0.02,0.009,-0.02"), 3),
        (format!("{row}\n1,1e6,0,3,0.3,0.01,-0.02,,"), 3),
        (format!("{row}\n3,1e6,0,3,0.3,0.01,-0.02,,"), 3),
    ] {
        assert_eq!(
            r(&format!("{h}\n{body}\n")),
            format!("line {line}: not a strip polar row"),
            "{body}"
        );
    }
}

/// T1137: `PolarSession::strip_polars_csv_for` equals the hand chain
/// (sweep, strip polars, table lookups, CSV) byte for byte; a state that
/// does not solve is refused with its number and the solver's message.
#[test]
fn strip_polars_csv_in_one_call() {
    use volar_aero::polar::{PolarSession, StripConditions, strip_polars_csv};
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let n = mesh.strips.len();
    let conditions = StripConditions {
        reynolds: vec![9e5; n],
        mach: vec![0.0; n],
    };
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let session = PolarSession::new(polars(), &file, &mesh, conditions).unwrap();
    let points: Vec<OperatingPoint> = (0..4).map(|i| at(0.04 * f64::from(i))).collect();
    let got = session
        .strip_polars_csv_for(&p, &file, &mesh, &points)
        .unwrap();
    let sols: Vec<_> = session
        .sweep(&p, &file, &mesh, &points, &[])
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let sets = session.strip_polars(&mesh, &points, &sols).unwrap();
    let tables: Vec<_> = (0..n)
        .map(|j| session.strip_polar_with_table(j, &sets[j]))
        .collect();
    assert_eq!(got, strip_polars_csv(&sets, &tables).unwrap());
    // A state with a control the wing does not have.
    let mut bad = points.clone();
    bad[2].delcon = vec![1.0];
    let why = session.solve(&p, &file, &mesh, &bad[2], &[]).unwrap_err();
    assert_eq!(
        session
            .strip_polars_csv_for(&p, &file, &mesh, &bad)
            .unwrap_err()
            .to_string(),
        format!("state 3: {why}")
    );
    let mut back = points;
    back.swap(0, 1);
    assert_eq!(
        session
            .strip_polars_csv_for(&p, &file, &mesh, &back)
            .unwrap_err()
            .to_string(),
        "state 2: alpha must increase from state to state"
    );
}

/// T1224: `PolarSession::strip_polars_csv_for_with` equals the hand chain
/// with the same design changes byte for byte; zero changes give the
/// CSV of the wing without its DESIGN line and a twist changes it; a
/// refused state keeps its number and the solver's message.
#[test]
fn strip_polars_csv_with_design_changes() {
    use volar_aero::polar::{PolarSession, StripConditions, strip_polars_csv};
    let text = format!("{}DESIGN\ntwist 1.0\n", wing(1.0));
    let file = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let n = mesh.strips.len();
    let conditions = StripConditions {
        reynolds: vec![9e5; n],
        mach: vec![0.0; n],
    };
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let session = PolarSession::new(polars(), &file, &mesh, conditions).unwrap();
    let points: Vec<OperatingPoint> = (0..4).map(|i| at(0.04 * f64::from(i))).collect();
    let csv = |deldes: &[f64]| {
        session
            .strip_polars_csv_for_with(&p, &file, &mesh, &points, deldes)
            .unwrap()
    };
    for deldes in [[2.0], [-1.5]] {
        let sols: Vec<_> = session
            .sweep(&p, &file, &mesh, &points, &deldes)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let sets = session.strip_polars(&mesh, &points, &sols).unwrap();
        let tables: Vec<_> = (0..n)
            .map(|j| session.strip_polar_with_table(j, &sets[j]))
            .collect();
        let got = csv(&deldes);
        assert_eq!(got, strip_polars_csv(&sets, &tables).unwrap());
        assert_ne!(got, csv(&[0.0]), "{deldes:?}");
    }
    // Zero changes: the same wing without its DESIGN line, through
    // `strip_polars_csv_for`, byte for byte.
    let file0 = parse_avl(&wing(1.0)).unwrap();
    let mesh0 = Mesh::from_avl(&file0, std::path::Path::new("."), false).unwrap();
    let p0 = Prepared::new(&file0, &mesh0, 0.0, xyz, xyz).unwrap();
    let conditions0 = StripConditions {
        reynolds: vec![9e5; n],
        mach: vec![0.0; n],
    };
    let session0 = PolarSession::new(polars(), &file0, &mesh0, conditions0).unwrap();
    let plain = session0
        .strip_polars_csv_for(&p0, &file0, &mesh0, &points)
        .unwrap();
    assert_eq!(csv(&[0.0]), plain);
    // Too many or no design changes: the solver's refusal for the first
    // state (`strip_polars_csv_for` passes none, so it refuses this wing).
    for deldes in [&[1.0, 2.0][..], &[]] {
        let why = session
            .solve(&p, &file, &mesh, &points[0], deldes)
            .unwrap_err();
        let want = format!("state 1: {why}");
        let got = session.strip_polars_csv_for_with(&p, &file, &mesh, &points, deldes);
        assert_eq!(got.unwrap_err().to_string(), want);
    }
    let none = session.strip_polars_csv_for(&p, &file, &mesh, &points);
    assert_eq!(
        none.unwrap_err().to_string(),
        format!(
            "state 1: {}",
            session
                .solve(&p, &file, &mesh, &points[0], &[])
                .unwrap_err()
        )
    );
}
