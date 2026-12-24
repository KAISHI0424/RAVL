//! T1150: OPER's `X` and `FT` on a case without a `.run` file. plane
//! copied without plane.run: OPER's session starts from `startup_tables`
//! (RUNINI's one case with the mass file's values), `M` sets V 20, `X`
//! solves the all-zero default case through OPER's solver, `FT` lists it.
//! The text equals the recorded AVL session (tests/data/opernorun) apart
//! from round-off numbers, and the FT listing's CLtot and CDtot are AVL's
//! printed digits. T1152: `OperSolver::for_case` gives the solver with
//! `startup_tables`' run cases (plane, b737, plane without its `.run`
//! file).

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_aero::startup_tables;
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, load};
use volar_io::run::tables::UnitNames;
use volar_testdata::{sample_path, workspace_root};

fn plane_without_run(tag: &str) -> (volar_io::case::Case, Mesh) {
    let d = std::env::temp_dir().join(format!(
        "volar-oper-norun-{}-{tag}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&d).unwrap();
    for ext in ["avl", "mass"] {
        std::fs::copy(
            sample_path(&format!("plane.{ext}")),
            d.join(format!("plane.{ext}")),
        )
        .unwrap();
    }
    let path = d.join("plane.avl");
    let case = load(&path).unwrap();
    assert!(matches!(case.run, RunFile::Missing));
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &d, latin1).unwrap();
    (case, mesh)
}

/// The value printed after `name =` on the first line holding it.
fn printed<'a>(text: &'a str, name: &str) -> &'a str {
    let at = text
        .find(&format!("{name} ="))
        .unwrap_or_else(|| panic!("{name}"));
    text[at + name.len() + 2..]
        .split_whitespace()
        .next()
        .unwrap()
}

#[test]
fn oper_x_without_a_run_file_is_avls() {
    let dir = workspace_root().join("tests/data/opernorun");
    let keys = std::fs::read_to_string(dir.join("plane-norun-x.keys")).unwrap();
    let log = std::fs::read(dir.join("plane-norun-x.log")).unwrap();
    let (case, mesh) = plane_without_run("t1");
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let (mut irun, mut irune) = (1, 0);
    // T1152: the solver and its start-up tables in one call.
    let (mut solver, mut tables) = OperSolver::for_case(case.clone(), mesh);
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: None,
            mass: None,
            options: None,
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let noise = common::compare_replay(&log, &text);
    eprintln!("{noise} round-off numbers differ");
    let text = String::from_utf8(text).unwrap();
    let log = String::from_utf8_lossy(&log).replace("\r\n", "\n");
    // Two listings: X's own and FT's.
    assert_eq!(
        text.matches(" Vortex Lattice Output -- Total Forces")
            .count(),
        2
    );
    let ft = &text[text
        .rfind(" Vortex Lattice Output -- Total Forces")
        .unwrap()..];
    let avl_ft = &log[log.rfind(" Vortex Lattice Output -- Total Forces").unwrap()..];
    for name in ["CLtot", "CDtot", "Cmtot", "CDind"] {
        assert_eq!(printed(ft, name), printed(avl_ft, name), "{name}");
    }
    // The solution is the default case's: alpha 0 at V 20.
    let (last, _) = solver.last.as_ref().expect("a solution");
    assert_eq!(last.point.alpha, 0.0);
    assert!(last.solution.totals.loads.cl > 0.39);
}

#[test]
fn for_case_gives_the_startup_tables() {
    let (norun, norun_mesh) = plane_without_run("t2");
    let mut cases = vec![(norun, norun_mesh)];
    for name in ["plane", "b737"] {
        cases.push(common::load_case(name));
    }
    for (case, mesh) in cases {
        let want = startup_tables(&case, mesh.n_controls);
        let (solver, tables) = OperSolver::for_case(case.clone(), mesh.clone());
        assert_eq!(tables, want);
        assert_eq!(solver.case, case);
        assert_eq!(solver.mesh, mesh);
        assert!(solver.last.is_none());
        assert_eq!(solver.deldes, vec![0.0; mesh.n_designs]);
    }
}
