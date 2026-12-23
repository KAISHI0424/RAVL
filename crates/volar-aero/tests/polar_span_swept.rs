//! T1455: simple sweep theory carried with the polars
//! (`SpanPolars::swept`, `SpanPolars::sweep_cos`), so every solve, trim
//! and lookup made through the polars alone (the command line's
//! `--polars` paths) sweeps as `PolarSession::swept` does. On b737 run
//! case 1: the solve, the trim, the wave drag share and a solve with
//! Lock's wave drag equal the swept session's bit for bit; `polar_drag`
//! and `polar_moment` give the swept lookup; unswept polars solve
//! differently; sweeping twice panics.

use volar_aero::polar::{
    PolarSession, PolarSetup, SpanPolars, StripConditions, WaveDrag, polar_drag, polar_moment,
    quarter_chord_sweep_cos, solve_with_polar_setup, solve_with_span_polars,
    strip_conditions_in_units, strip_lookup, strip_weights, trim_with_polar_setup, unit_scales,
    wave_drag_share,
};
use volar_aero::{AxisOptions, OperatingPoint, Prepared, TRIM_ITERATIONS, TrimOptions};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, load};
use volar_io::polar::read_polar_csv;

const TABLE: &str = "re,mach,alpha,cl,cd,cm\n\
     1e6,0,-8,-0.6,0.0105,-0.045\n1e6,0,0,0.25,0.0062,-0.05\n1e6,0,12,1.45,0.017,-0.05\n\
     1e8,0,-8,-0.6,0.007,-0.045\n1e8,0,0,0.25,0.004,-0.05\n1e8,0,12,1.45,0.011,-0.05\n";

struct B737 {
    case: volar_io::case::Case,
    mesh: Mesh,
    polars: SpanPolars,
    conditions: StripConditions,
    prepared: Prepared,
    run: volar_aero::exec::RunConstraints,
    point: OperatingPoint,
}

fn b737() -> B737 {
    let path = volar_testdata::sample_path("b737.avl");
    let case = load(&path).unwrap();
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, path.parent().unwrap(), latin1).unwrap();
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("b737 has a .run file");
    };
    let conditions = strip_conditions_in_units(
        &mesh,
        &tables.parval[0],
        unit_scales(case.mass.as_ref()).unwrap(),
    )
    .unwrap();
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(TABLE).unwrap()],
        sections: case
            .avl
            .surfaces
            .iter()
            .map(|s| vec![Some(0); s.sections.len()])
            .collect(),
    };
    let run =
        volar_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let prepared = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    let point = OperatingPoint {
        alpha: 2f64.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: run.mach,
        xyz_ref: run.xyz_ref,
        cdref: run.cdref,
    };
    B737 {
        case,
        mesh,
        polars,
        conditions,
        prepared,
        run,
        point,
    }
}

fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn swept_polars_solve_and_trim_as_the_swept_session() {
    let b = b737();
    let (file, mesh) = (&b.case.avl, &b.mesh);
    assert!(b.point.mach > 0.5, "b737 runs at a high Mach number");
    assert!(
        b.conditions.mach.iter().all(|&m| m == b.point.mach),
        "the run case's Mach number on every strip"
    );
    let session = PolarSession::new(b.polars.clone(), file, mesh, b.conditions.clone())
        .unwrap()
        .swept(mesh);
    let span = b.polars.clone().swept(mesh);
    let cos: Vec<f64> = mesh.strips.iter().map(quarter_chord_sweep_cos).collect();
    assert_eq!(span.sweep_cos.as_deref(), Some(&cos[..]));
    assert_eq!(session.sweep_cos.as_deref(), Some(&cos[..]));
    assert!(cos.iter().any(|&c| c < 0.85), "b737's wing is swept");
    let deldes = vec![0.0; mesh.n_designs];
    let re = &b.conditions.reynolds;

    let want = session
        .solve(&b.prepared, file, mesh, &b.point, &deldes)
        .unwrap();
    let got = solve_with_span_polars(&b.prepared, file, mesh, &b.point, &deldes, Some(&span), re)
        .unwrap();
    assert_eq!(got, want);
    assert_eq!(bits(&got.strip_cdv), bits(&want.strip_cdv));
    let setup = PolarSetup::new(&span, file).unwrap();
    let via_setup =
        solve_with_polar_setup(&b.prepared, file, mesh, &b.point, &deldes, Some(&setup), re)
            .unwrap();
    assert_eq!(via_setup, want);
    let plain = solve_with_span_polars(
        &b.prepared,
        file,
        mesh,
        &b.point,
        &deldes,
        Some(&b.polars),
        re,
    )
    .unwrap();
    assert!((plain.totals.cdv - want.totals.cdv).abs() > 1e-5 * want.totals.cdv);

    let start = OperatingPoint {
        alpha: 0.0,
        ..b.point.clone()
    };
    let trim = |s: &PolarSetup<'_>| {
        trim_with_polar_setup(
            &b.prepared,
            file,
            mesh,
            &b.run.icon,
            &b.run.conval,
            &start,
            &deldes,
            TRIM_ITERATIONS,
            AxisOptions::default(),
            TrimOptions::default(),
            s,
            re,
        )
        .unwrap()
    };
    let session_trim = session
        .trim(
            &b.prepared,
            file,
            mesh,
            &b.run.icon,
            &b.run.conval,
            &start,
            &deldes,
            TRIM_ITERATIONS,
            AxisOptions::default(),
            TrimOptions::default(),
        )
        .unwrap();
    assert_eq!(trim(&setup), session_trim);
}

#[test]
fn swept_polars_add_the_wave_drag_as_the_swept_session() {
    let b = b737();
    let (file, mesh) = (&b.case.avl, &b.mesh);
    let dir = volar_testdata::sample_path("b737.avl")
        .parent()
        .unwrap()
        .to_path_buf();
    let mut polars = b.polars.clone();
    polars.wave_drag = Some(WaveDrag::new(file, mesh, &dir, 0.87).unwrap());
    let session = PolarSession::new(polars.clone(), file, mesh, b.conditions.clone())
        .unwrap()
        .swept(mesh);
    let span = polars.swept(mesh);
    let deldes = vec![0.0; mesh.n_designs];
    let re = &b.conditions.reynolds;
    let point = OperatingPoint {
        alpha: 4f64.to_radians(),
        ..b.point.clone()
    };
    let want = session
        .solve(&b.prepared, file, mesh, &point, &deldes)
        .unwrap();
    let got =
        solve_with_span_polars(&b.prepared, file, mesh, &point, &deldes, Some(&span), re).unwrap();
    assert_eq!(got, want);
    let share = session
        .wave_drag_share(&b.prepared, file, mesh, &point, &deldes)
        .unwrap();
    assert!(share > 0.0, "b737 at Mach {} has wave drag", point.mach);
    let got_share =
        wave_drag_share(&b.prepared, file, mesh, &point, &deldes, Some(&span), re).unwrap();
    assert_eq!(got_share.to_bits(), share.to_bits());
}

#[test]
fn polar_drag_and_moment_sweep_each_strip() {
    let b = b737();
    let mesh = &b.mesh;
    let span = b.polars.clone().swept(mesh);
    let w = strip_weights(&b.case.avl).unwrap();
    let re = &b.conditions.reynolds;
    let mach = b.point.mach;
    let drag = polar_drag(&span, &w, re, mach);
    let moment = polar_moment(&span, &w, re, mach);
    let cos = span.sweep_cos.clone().unwrap();
    for j in 0..mesh.strips.len() {
        for cl in [-0.3, 0.0, 0.4, 0.9] {
            let c2 = cos[j] * cos[j];
            let p = strip_lookup(&b.polars, &w[j], cl / c2, re[j], mach * cos[j]).unwrap();
            assert_eq!(drag(j, cl), Some((p.cd * c2, p.dcd_dcl)), "strip {j}");
            assert_eq!(moment(j, cl), Some((p.cm * c2, p.dcm_dcl)), "strip {j}");
        }
    }
}

#[test]
#[should_panic(expected = "simple sweep theory switched on twice")]
fn sweeping_twice_panics() {
    let b = b737();
    let (file, mesh) = (&b.case.avl, &b.mesh);
    let span = b.polars.clone().swept(mesh);
    let setup = PolarSetup::new(&span, file).unwrap().swept(mesh);
    let deldes = vec![0.0; mesh.n_designs];
    let _ = solve_with_polar_setup(
        &b.prepared,
        file,
        mesh,
        &b.point,
        &deldes,
        Some(&setup),
        &b.conditions.reynolds,
    );
}

/// T1464: a session made from polars already swept equals the plain
/// polars' session switched on with `PolarSession::swept`, and solves
/// bit for bit as it (the sweep is not applied twice).
#[test]
fn session_from_swept_polars_is_the_swept_session() {
    let b = b737();
    let (file, mesh) = (&b.case.avl, &b.mesh);
    let from_swept = PolarSession::new(
        b.polars.clone().swept(mesh),
        file,
        mesh,
        b.conditions.clone(),
    )
    .unwrap();
    let switched = PolarSession::new(b.polars.clone(), file, mesh, b.conditions.clone())
        .unwrap()
        .swept(mesh);
    assert_eq!(from_swept, switched);
    assert_eq!(from_swept.polars.sweep_cos, None);
    assert_eq!(from_swept.clone().swept(mesh), switched);
    let deldes = vec![0.0; mesh.n_designs];
    let solve = |s: &PolarSession| s.solve(&b.prepared, file, mesh, &b.point, &deldes).unwrap();
    assert_eq!(solve(&from_swept), solve(&switched));
}

/// T1465: polars or a setup swept on a mesh of another strip count are
/// refused with `PolarSolveError::SweepCount` (solve, batch, conditions
/// solve and `PolarSession::new`), not a panic.
#[test]
fn sweep_from_another_mesh_is_refused() {
    use volar_aero::polar::{PolarSolveError, solve_batch_with_polars, solve_with_conditions};
    let b = b737();
    let (file, mesh) = (&b.case.avl, &b.mesh);
    let n = mesh.strips.len();
    let mut short = b.polars.clone();
    short.sweep_cos = Some(vec![1.0; 3]);
    let want = PolarSolveError::SweepCount {
        strips: n,
        cosines: 3,
    };
    assert_eq!(
        want.to_string(),
        format!("3 sweep cosines for {n} strips: the polars were swept on another mesh")
    );
    let deldes = vec![0.0; mesh.n_designs];
    let re = &b.conditions.reynolds;
    let got = solve_with_span_polars(&b.prepared, file, mesh, &b.point, &deldes, Some(&short), re);
    assert_eq!(got.unwrap_err(), want);
    let batch = solve_batch_with_polars(
        &b.prepared,
        file,
        mesh,
        std::slice::from_ref(&b.point),
        &deldes,
        Some(&short),
        re,
    );
    assert_eq!(batch, vec![Err(want.clone())]);
    let setup = PolarSetup::new(&short, file).unwrap();
    let got = solve_with_polar_setup(&b.prepared, file, mesh, &b.point, &deldes, Some(&setup), re);
    assert_eq!(got.unwrap_err(), want);
    let mut plain_setup = PolarSetup::new(&b.polars, file).unwrap();
    plain_setup.sweep_cos = Some(vec![1.0; 3]);
    let got = solve_with_conditions(
        &b.prepared,
        file,
        mesh,
        &b.point,
        &deldes,
        &plain_setup,
        &b.conditions,
    );
    assert_eq!(got.unwrap_err(), want);
    let got = PolarSession::new(short, file, mesh, b.conditions.clone());
    assert_eq!(got.unwrap_err(), want);
}

/// T1466: a polar trim with a sweep list of another strip count panics
/// with the solves' `SweepCount` message (the trims' documented panic, as
/// for a short Reynolds list).
#[test]
#[should_panic(expected = "3 sweep cosines for")]
fn trim_with_a_sweep_from_another_mesh_panics_with_the_message() {
    let b = b737();
    let (file, mesh) = (&b.case.avl, &b.mesh);
    let mut short = b.polars.clone();
    short.sweep_cos = Some(vec![1.0; 3]);
    let setup = PolarSetup::new(&short, file).unwrap();
    let _ = trim_with_polar_setup(
        &b.prepared,
        file,
        mesh,
        &b.run.icon,
        &b.run.conval,
        &b.point,
        &vec![0.0; mesh.n_designs],
        TRIM_ITERATIONS,
        AxisOptions::default(),
        TrimOptions::default(),
        &setup,
        &b.conditions.reynolds,
    );
}
