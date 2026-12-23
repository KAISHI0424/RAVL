//! T1082: a trimmed run case with the case's section polars. A temp
//! wing-tail case whose run case trims CL 0.5 with alpha and Cm 0 with the
//! elevator: `trim_case_with_polars` equals the pieces by hand bit for
//! bit and meets both constraints to 1e-10; without the side file it is
//! `exec` of the run case bit for bit; a non-ISA density gives its message
//! exactly. T1085: the strips whose lookups clamped at the trimmed state
//! are exactly those a clamp-reporting solve at that state lists (at CL
//! 0.5 only tail strips, whose download runs past the table; at CL 1.2
//! wing strips too), and the trim is unchanged bit for bit. T1128: a
//! session from polars saved into the case equals the in-memory one.

use volar_aero::exec::{
    AxisOptions, OperatingPoint, Prepared, TRIM_ITERATIONS, TrimOptions, case_constraints,
    constraint_residuals, exec, exec_with_polars, references,
};
use volar_aero::polar::{
    case_polars, polar_drag, polar_moment, solve_with_span_polars_clamps,
    strip_conditions_in_units, strip_weights, trim_case_with_polars, trim_case_with_polars_clamps,
    unit_scales,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::{Case, RunFile, load};

/// 1.225 kg/m^3 (the run case's density is in the mass file's named
/// units, kg and m; Lunit = 0.5 m scales only the geometry), and 0.04
/// kg/m^3 (above 20 km) for the refusals.
const RHO: f64 = 1.225;
const THIN: f64 = 0.04;

const AVL: &str = "Plane\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.3 0.0 0.0\n0.0\n\
                   SURFACE\nWing\n6 1.0 12 1.0\nYDUPLICATE\n0.0\nANGLE\n2.0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0.1 4 0 0.8 0\n\
                   SURFACE\nTail\n4 1.0 6 1.0\nYDUPLICATE\n0.0\n\
                   SECTION\n3.5 0 0.2 0.6 0\nCONTROL\nelevator 1.0 0.0 0 0 0 1\n\
                   SECTION\n3.6 1.2 0.2 0.5 0\nCONTROL\nelevator 1.0 0.0 0 0 0 1\n";
const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   2e5,0,-4,-0.3,0.016,-0.04\n2e5,0,8,0.9,0.024,-0.07\n\
                   2e6,0,-4,-0.32,0.008,-0.045\n2e6,0,8,0.95,0.012,-0.075\n";
const MASS: &str = "Lunit = 0.5 m\nMunit = 1.0 kg\nTunit = 1.0 s\n\
                    g = 9.81\nrho = 1.225\n\
                    1.0 0.3 0.0 0.0 0.0 0.0 0.0\n";

fn run_file(rho: f64, cl: f64) -> String {
    format!(
        "\n ---------------------------------------------\n Run case  1:  trimmed\n\n\
         alpha        ->  CL          =   {cl}\n beta         ->  beta        =   0.00000\n\
         pb/2V        ->  pb/2V       =   0.00000\n qc/2V        ->  qc/2V       =   0.00000\n\
         rb/2V        ->  rb/2V       =   0.00000\n elevator     ->  Cm pitchmom =   0.00000\n\n\
         velocity  =   40.0000     m/s\n density   =   {rho}     kg/m^3\n\
         X_cg      =  0.300000     Lunit\n"
    )
}

fn folder(test: &str, rho: f64, side: bool) -> Case {
    folder_cl(test, rho, side, 0.5)
}

fn folder_cl(test: &str, rho: f64, side: bool, cl: f64) -> Case {
    let d = std::env::temp_dir().join(format!(
        "volar-case-polar-trim-{}-{test}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("plane.avl"), AVL).unwrap();
    std::fs::write(d.join("plane.mass"), MASS).unwrap();
    std::fs::write(d.join("plane.run"), run_file(rho, cl)).unwrap();
    std::fs::write(d.join("polar.csv"), CSV).unwrap();
    if side {
        std::fs::write(
            d.join("plane.polars"),
            "Wing, 1, polar.csv\nWing, 2, polar.csv\nTail, 1, polar.csv\nTail, 2, polar.csv\n",
        )
        .unwrap();
    }
    load(&d.join("plane.avl")).unwrap()
}

fn setup(case: &Case) -> (Mesh, Prepared) {
    let dir = case.avl_path.parent().unwrap();
    let mesh = Mesh::from_avl(&case.avl, dir, false).unwrap();
    let x = [0.3, 0.0, 0.0];
    let p = Prepared::new(&case.avl, &mesh, 0.0, x, x).unwrap();
    (mesh, p)
}

fn fresh(mesh: &Mesh) -> OperatingPoint {
    OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.0,
        xyz_ref: [0.3, 0.0, 0.0],
        cdref: 0.0,
    }
}

#[test]
fn one_call_equals_the_pieces() {
    let case = folder("pieces", RHO, true);
    let (mesh, p) = setup(&case);
    let (axes, opts) = (AxisOptions::default(), TrimOptions::default());
    let got = trim_case_with_polars(&p, &case, &mesh, 0, axes, opts, &[], TRIM_ITERATIONS).unwrap();
    // By hand.
    let run = case_constraints(&case.run, &case.avl.header, 1, 0).unwrap();
    assert_eq!(run.icon[0], 6, "alpha drives CL");
    assert_eq!(run.icon[5], 9, "elevator drives Cm");
    let polars = case_polars(&case).unwrap().unwrap();
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("run file read");
    };
    let re = strip_conditions_in_units(
        &mesh,
        &tables.parval[0],
        unit_scales(case.mass.as_ref()).unwrap(),
    )
    .unwrap()
    .reynolds;
    assert!(re.iter().all(|&r| r > 2e5 && r < 2e6), "{re:?}");
    let w = strip_weights(&case.avl).unwrap();
    let drag = polar_drag(&polars, &w, &re, 0.0);
    let moment = polar_moment(&polars, &w, &re, 0.0);
    let want = exec_with_polars(
        &p,
        &case.avl,
        &mesh,
        &run.icon,
        &run.conval,
        &fresh(&mesh),
        &[],
        TRIM_ITERATIONS,
        axes,
        opts,
        &drag,
        &moment,
    )
    .unwrap();
    assert_eq!(got, want);
    let refs = references(&case.avl.header);
    let res = constraint_residuals(
        &run.icon,
        &run.conval,
        &got.point,
        &got.solution.totals.loads,
        &refs,
        axes,
    )
    .unwrap();
    assert!(res.iter().all(|r| r.abs() < 1e-10), "{res:?}");
}

#[test]
fn no_side_file_is_exec() {
    let case = folder("plain", RHO, false);
    let (mesh, p) = setup(&case);
    let axes = AxisOptions::default();
    let got = trim_case_with_polars(
        &p,
        &case,
        &mesh,
        0,
        axes,
        TrimOptions::default(),
        &[],
        TRIM_ITERATIONS,
    )
    .unwrap();
    let run = case_constraints(&case.run, &case.avl.header, 1, 0).unwrap();
    let want = exec(
        &case.avl,
        &mesh,
        &run.icon,
        &run.conval,
        &fresh(&mesh),
        &[],
        TRIM_ITERATIONS,
        axes,
        [0.3, 0.0, 0.0],
    )
    .unwrap();
    assert_eq!(got, want);
}

#[test]
fn non_isa_density_is_refused() {
    let case = folder("density", THIN, true);
    let (mesh, p) = setup(&case);
    let err = trim_case_with_polars(
        &p,
        &case,
        &mesh,
        0,
        AxisOptions::default(),
        TrimOptions::default(),
        &[],
        TRIM_ITERATIONS,
    )
    .unwrap_err();
    assert_eq!(
        err.to_string(),
        "density 0.04 kg/m^3 is outside the ISA's 0.08803 to 1.47808 (20 km to -2 km)"
    );
}

#[test]
fn trimmed_state_clamps() {
    let (axes, opts) = (AxisOptions::default(), TrimOptions::default());
    for (cl, wing_clamps) in [(0.5, false), (1.2, true)] {
        let case = folder_cl(&format!("clamps-{cl}"), RHO, true, cl);
        let (mesh, p) = setup(&case);
        let (trimmed, clamps) =
            trim_case_with_polars_clamps(&p, &case, &mesh, 0, axes, opts, &[], TRIM_ITERATIONS)
                .unwrap();
        let plain =
            trim_case_with_polars(&p, &case, &mesh, 0, axes, opts, &[], TRIM_ITERATIONS).unwrap();
        assert_eq!(trimmed, plain, "CL {cl}");
        assert!((trimmed.solution.totals.loads.cl - cl).abs() < 1e-10);
        let polars = case_polars(&case).unwrap().unwrap();
        let RunFile::Read { tables, .. } = &case.run else {
            panic!("run file read");
        };
        let re = strip_conditions_in_units(
            &mesh,
            &tables.parval[0],
            unit_scales(case.mass.as_ref()).unwrap(),
        )
        .unwrap()
        .reynolds;
        let (sol, want) = solve_with_span_polars_clamps(
            &p,
            &case.avl,
            &mesh,
            &trimmed.point,
            &[],
            Some(&polars),
            &re,
        )
        .unwrap();
        assert_eq!(sol, trimmed.solution, "CL {cl}: the same state");
        assert_eq!(clamps, want, "CL {cl}");
        // The wing's 24 strips come first, then the tail's.
        let wing = |j: usize| mesh.strips[j].chord > 0.79;
        assert_eq!(mesh.strips.iter().filter(|s| s.chord > 0.79).count(), 24);
        assert!(!clamps.is_empty(), "CL {cl}");
        assert_eq!(
            clamps.iter().any(|&(j, _)| wing(j)),
            wing_clamps,
            "CL {cl}: {clamps:?}"
        );
        assert!(clamps.len() < mesh.strips.len(), "CL {cl}: not every strip");
    }
}

/// T1098: a `PolarSession` built once from the case and run case: its
/// `solve`, `trim` and `sweep` equal the free functions bit for bit (its
/// trim equals `trim_case_with_polars_clamps`); no side file gives
/// `None`; a non-ISA density and a missing run case give today's
/// messages.
#[test]
fn polar_session_equals_the_free_functions() {
    use volar_aero::polar::{PolarSession, solve_batch_with_conditions, solve_with_conditions};
    let case = folder("session", RHO, true);
    let (mesh, p) = setup(&case);
    let s = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("run file read");
    };
    assert_eq!(
        s.conditions,
        strip_conditions_in_units(
            &mesh,
            &tables.parval[0],
            unit_scales(case.mass.as_ref()).unwrap()
        )
        .unwrap()
    );
    assert_eq!(s.weights, strip_weights(&case.avl).unwrap());
    assert_eq!(s.polars, case_polars(&case).unwrap().unwrap());
    let (axes, opts) = (AxisOptions::default(), TrimOptions::default());
    let run = case_constraints(&case.run, &case.avl.header, 1, 0).unwrap();
    let got = s
        .trim(
            &p,
            &case.avl,
            &mesh,
            &run.icon,
            &run.conval,
            &fresh(&mesh),
            &[],
            TRIM_ITERATIONS,
            axes,
            opts,
        )
        .unwrap();
    let want = trim_case_with_polars_clamps(&p, &case, &mesh, 0, axes, opts, &[], TRIM_ITERATIONS)
        .unwrap();
    assert_eq!(got, want);
    let pts: Vec<OperatingPoint> = (0..4)
        .map(|k| OperatingPoint {
            alpha: 0.03 * f64::from(k),
            delcon: vec![1.0],
            ..fresh(&mesh)
        })
        .collect();
    let su = s.setup();
    for pt in &pts {
        assert_eq!(
            s.solve(&p, &case.avl, &mesh, pt, &[]),
            solve_with_conditions(&p, &case.avl, &mesh, pt, &[], &su, &s.conditions)
        );
    }
    assert_eq!(
        s.sweep(&p, &case.avl, &mesh, &pts, &[]),
        solve_batch_with_conditions(&p, &case.avl, &mesh, &pts, &[], &su, &s.conditions)
    );
    // Without a side file, a bad density, a missing run case.
    let plain = folder("session-plain", RHO, false);
    let (mesh0, _) = setup(&plain);
    assert_eq!(PolarSession::for_case(&plain, &mesh0, 0).unwrap(), None);
    let thin = folder("session-thin", THIN, true);
    assert_eq!(
        PolarSession::for_case(&thin, &mesh0, 0)
            .unwrap_err()
            .to_string(),
        "density 0.04 kg/m^3 is outside the ISA's 0.08803 to 1.47808 (20 km to -2 km)"
    );
    assert_eq!(
        PolarSession::for_case(&case, &mesh, 4)
            .unwrap_err()
            .to_string(),
        "run case 5 does not exist (1 read)"
    );
}

/// T1099: `PolarSession::new` from in-memory inputs equals `for_case` bit
/// for bit; a conditions list of the wrong length is refused exactly.
#[test]
fn polar_session_from_memory() {
    use volar_aero::polar::{PolarSession, StripConditions};
    let case = folder("session-new", RHO, true);
    let (mesh, _) = setup(&case);
    let from_files = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    let got = PolarSession::new(
        from_files.polars.clone(),
        &case.avl,
        &mesh,
        from_files.conditions.clone(),
    )
    .unwrap();
    assert_eq!(got, from_files);
    let n = mesh.strips.len();
    let short = StripConditions {
        reynolds: vec![1e6; n],
        mach: vec![0.0; n - 1],
    };
    assert_eq!(
        PolarSession::new(from_files.polars.clone(), &case.avl, &mesh, short)
            .unwrap_err()
            .to_string(),
        format!("{} Mach numbers for {n} strips: give one per strip", n - 1)
    );
}

/// T1128: polars saved with `save_case_polars` into a case without a side
/// file give, through `PolarSession::for_case` (the case not reloaded), a
/// session equal to the in-memory one, with equal solves bit for bit; a
/// refused save leaves the session as before.
#[test]
fn polar_session_from_saved_polars() {
    use volar_aero::polar::{PolarSession, SpanPolars, save_case_polars};
    use volar_io::polar::read_polar_csv;
    let case = folder("session-saved", RHO, false);
    let (mesh, p) = setup(&case);
    assert_eq!(PolarSession::for_case(&case, &mesh, 0).unwrap(), None);
    let tail = "re,mach,alpha,cl,cd,cm\n5e5,0,-6,-0.4,0.02,0.0\n5e5,0,6,0.4,0.02,0.0\n";
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(CSV).unwrap(), read_polar_csv(tail).unwrap()],
        sections: vec![vec![Some(0), Some(0)], vec![Some(1), None]],
    };
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("run file read");
    };
    let conditions = strip_conditions_in_units(
        &mesh,
        &tables.parval[0],
        unit_scales(case.mass.as_ref()).unwrap(),
    )
    .unwrap();
    let memory = PolarSession::new(polars.clone(), &case.avl, &mesh, conditions).unwrap();
    save_case_polars(&case, &polars, &["wing.csv", "tail.csv"]).unwrap();
    let saved = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    assert_eq!(saved, memory);
    let pts: Vec<OperatingPoint> = (0..3)
        .map(|k| OperatingPoint {
            alpha: 0.04 * f64::from(k),
            delcon: vec![-1.0],
            ..fresh(&mesh)
        })
        .collect();
    for pt in &pts {
        let a = saved.solve(&p, &case.avl, &mesh, pt, &[]).unwrap();
        let b = memory.solve(&p, &case.avl, &mesh, pt, &[]).unwrap();
        // The profile drag the polars give, bit for bit, then the rest.
        assert_eq!(a.totals.cdv.to_bits(), b.totals.cdv.to_bits());
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&a.strip_cdv), bits(&b.strip_cdv));
        assert!(a.totals.cdv > 0.0);
        assert_eq!(a, b);
    }
    // A refused save (a name that would replace the run file) changes
    // nothing.
    let other = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(tail).unwrap()],
        sections: vec![vec![Some(0), None], vec![None, None]],
    };
    assert_eq!(
        save_case_polars(&case, &other, &["plane.run"])
            .unwrap_err()
            .to_string(),
        "polar table 1: plane.run would replace one of the case's own files"
    );
    assert_eq!(
        PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap(),
        memory
    );
}
