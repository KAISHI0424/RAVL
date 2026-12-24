//! T1146: simple sweep theory saved with a case. The side file's `swept`
//! line: written first by `write_side_file_with_sweep` (otherwise the text
//! is `write_side_file`'s), skipped by `read_side_file` (the polars read
//! back bit for bit with and without it) and found by `side_file_swept`;
//! other keywords keep the syntax error. b737 run case 1 saved with the
//! line: `PolarSession::for_case` equals the in-memory swept session and
//! its trim equals the in-memory swept trim bit for bit, as does
//! `trim_case_with_polars`.

use volar_aero::polar::{
    PolarSession, SWEPT_KEYWORD, SpanPolars, case_polars, case_polars_swept, read_side_file,
    save_case_polars_with_sweep, side_file_swept, strip_conditions_in_units, trim_case_with_polars,
    unit_scales, write_side_file, write_side_file_with_sweep,
};
use volar_aero::{AxisOptions, OperatingPoint, Prepared, TRIM_ITERATIONS, TrimOptions};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, load};
use volar_io::polar::read_polar_csv;

const AVL: &str = "Side\n0.0\n0 0 0.0\n6.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
                   SURFACE\nWing\n4 1.0 8 1.0\nYDUPLICATE\n0.0\n\
                   SECTION\n0 0 0 1 0\nSECTION\n0.5 4 0 0.4 0\n";
const CSV: &str = "re,mach,alpha,cl,cd,cm\n1e6,0,-4,-0.3,0.009,-0.01\n1e6,0,8,0.9,0.012,-0.03\n";
const TIP: &str = "re,mach,alpha,cl,cd,cm\n5e5,0,-4,-0.28,0.011,-0.01\n5e5,0,8,0.85,0.015,-0.03\n";

fn temp(test: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-swept-side-{}-{test}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn swept_line_round_trip() {
    let d = temp("round-trip");
    std::fs::write(d.join("root.csv"), CSV).unwrap();
    std::fs::write(d.join("tip.csv"), TIP).unwrap();
    let avl = volar_io::avl::parse_avl(AVL).unwrap();
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(CSV).unwrap(), read_polar_csv(TIP).unwrap()],
        sections: vec![vec![Some(0), Some(1)]],
    };
    let names = ["root.csv", "tip.csv"];
    let plain = write_side_file(&polars, &avl, &names).unwrap();
    assert_eq!(plain, "Wing, 1, root.csv\nWing, 2, tip.csv\n");
    assert_eq!(
        write_side_file_with_sweep(&polars, &avl, &names, false).unwrap(),
        plain
    );
    let swept = write_side_file_with_sweep(&polars, &avl, &names, true).unwrap();
    assert_eq!(swept, format!("{SWEPT_KEYWORD}\n{plain}"));
    assert_eq!(SWEPT_KEYWORD, "swept");
    assert!(side_file_swept(&swept));
    assert!(!side_file_swept(&plain));
    // The line may stand anywhere, with spaces around it.
    assert!(side_file_swept("# polars\nWing, 1, root.csv\n  swept \n"));
    let bits = |p: &SpanPolars| {
        p.tables
            .iter()
            .flatten()
            .flat_map(|s| {
                [s.reynolds, s.mach]
                    .into_iter()
                    .chain(
                        s.alpha
                            .iter()
                            .chain(&s.cl)
                            .chain(&s.cd)
                            .chain(&s.cm)
                            .copied(),
                    )
                    .map(f64::to_bits)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    for text in [&plain, &swept] {
        let back = read_side_file(text, &avl, &d).unwrap();
        assert_eq!(back, polars);
        assert_eq!(bits(&back), bits(&polars));
    }
    let mid = "Wing, 1, root.csv\n  swept  \nWing, 2, tip.csv\n";
    assert_eq!(read_side_file(mid, &avl, &d).unwrap(), polars);
    // Other words keep today's syntax error.
    for (text, line) in [
        ("sweep\nWing, 1, root.csv\n", 1),
        ("Wing, 1, root.csv\nSwept\n", 2),
        ("swept on\n", 1),
        ("swept, 1, root.csv\n", 1),
    ] {
        let e = read_side_file(text, &avl, &d).unwrap_err().to_string();
        let want = if text.starts_with("swept,") {
            format!("line {line}: no surface is named swept")
        } else {
            format!("line {line}: expected `surface, section, polar file`")
        };
        assert_eq!(e, want, "{text:?}");
        assert!(!side_file_swept(text), "{text:?}");
    }
}

/// The b737 sample copied into a temp folder.
fn b737_copy() -> (volar_io::case::Case, Mesh, std::path::PathBuf) {
    let d = temp("b737");
    let src = volar_testdata::sample_path("b737.avl");
    let runs = src.parent().unwrap();
    for e in std::fs::read_dir(runs).unwrap() {
        let p = e.unwrap().path();
        let n = p.file_name().unwrap().to_string_lossy().into_owned();
        if n.starts_with("b737") {
            std::fs::copy(&p, d.join(&n)).unwrap();
        }
    }
    let path = d.join("b737.avl");
    let case = load(&path).unwrap();
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &d, latin1).unwrap();
    (case, mesh, d)
}

#[test]
fn saved_swept_case_trims_like_the_swept_session() {
    let (case, mesh, d) = b737_copy();
    assert!(!case_polars_swept(&case).unwrap());
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("b737 has a .run file");
    };
    let parval = tables.parval[0];
    let table = "re,mach,alpha,cl,cd,cm\n\
                 1e6,0,-8,-0.6,0.0105,-0.045\n1e6,0,0,0.25,0.0062,-0.05\n1e6,0,12,1.45,0.017,-0.05\n\
                 1e8,0,-8,-0.6,0.007,-0.045\n1e8,0,0,0.25,0.004,-0.05\n1e8,0,12,1.45,0.011,-0.05\n";
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(table).unwrap()],
        sections: case
            .avl
            .surfaces
            .iter()
            .map(|s| vec![Some(0); s.sections.len()])
            .collect(),
    };
    let conditions =
        strip_conditions_in_units(&mesh, &parval, unit_scales(case.mass.as_ref()).unwrap())
            .unwrap();
    let memory = PolarSession::new(polars.clone(), &case.avl, &mesh, conditions)
        .unwrap()
        .swept(&mesh);
    save_case_polars_with_sweep(&case, &polars, &["section.csv"], true).unwrap();
    let text = std::fs::read_to_string(d.join("b737.polars")).unwrap();
    assert!(text.starts_with("swept\n"), "{text}");
    assert!(case_polars_swept(&case).unwrap());
    assert_eq!(case_polars(&case).unwrap().unwrap(), polars);
    let saved = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    assert!(saved.sweep_cos.is_some());
    assert_eq!(saved, memory);

    let run =
        volar_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let p = Prepared::new(&case.avl, &mesh, run.mach, run.xyz_ref, run.xyz_ref).unwrap();
    let start = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: run.mach,
        xyz_ref: run.xyz_ref,
        cdref: run.cdref,
    };
    let deldes = vec![0.0; mesh.n_designs];
    let trim = |s: &PolarSession| {
        s.trim(
            &p,
            &case.avl,
            &mesh,
            &run.icon,
            &run.conval,
            &start,
            &deldes,
            TRIM_ITERATIONS,
            AxisOptions::default(),
            TrimOptions::default(),
        )
        .unwrap()
    };
    let (a, ca) = trim(&saved);
    let (b, cb) = trim(&memory);
    assert_eq!(a, b);
    assert_eq!(ca, cb);
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&a.solution.strip_cdv), bits(&b.solution.strip_cdv));
    assert!(a.solution.totals.cdv > 0.0);
    let c = trim_case_with_polars(
        &p,
        &case,
        &mesh,
        0,
        AxisOptions::default(),
        TrimOptions::default(),
        &deldes,
        TRIM_ITERATIONS,
    )
    .unwrap();
    assert_eq!(c, b);

    // Saved again without the line: an unswept session, and a different
    // trim (the sweep matters on b737).
    save_case_polars_with_sweep(&case, &polars, &["section.csv"], false).unwrap();
    assert!(!case_polars_swept(&case).unwrap());
    let unswept = PolarSession::for_case(&case, &mesh, 0).unwrap().unwrap();
    assert_eq!(unswept.sweep_cos, None);
    let (u, _) = trim(&unswept);
    assert!((u.point.delcon[3] - a.point.delcon[3]).abs() > 0.1);
}
