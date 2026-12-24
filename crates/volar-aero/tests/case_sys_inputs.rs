//! T983: run case parameters and SYSMAT's inputs for a loaded case, also
//! without a `.run` file. plane copied without its `.run` file: the one
//! RUNINI case's parameters (after MASGET, no MASPUT) print as AVL's `M`
//! listing of the recorded session tests/data/norunparams byte for byte;
//! `NoSuchCase` exactly past the cases read; with the `.run` file the
//! parameters are the run tables' and `case_sys_inputs` equals
//! `sys_inputs` of them bit for bit.

mod common;

use common::load_case;
use volar_aero::exec::DirectError;
use volar_aero::{
    AxisOptions, Session, TRIM_ITERATIONS, case_constraints, case_parameters, case_sys_inputs,
    sys_inputs,
};
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, load};
use volar_io::run::tables::{RunCase, UNNAMED, UnitNames};
use volar_testdata::{sample_path, workspace_root};

fn plane_without_run(tag: &str) -> (volar_io::case::Case, Mesh) {
    let d = std::env::temp_dir().join(format!("volar-norun-{}-{tag}", volar_testdata::test_id()));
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

#[test]
fn parameters_without_a_run_file_are_avls() {
    let (case, mesh) = plane_without_run("t1");
    let parval = case_parameters(&case, 0).unwrap();
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let ours = volar_dyn::parmod::parameter_listing(1, 1, Some(UNNAMED), &parval, &units);
    let log =
        std::fs::read_to_string(workspace_root().join("tests/data/norunparams/plane-norun.log"))
            .unwrap()
            .replace("\r\n", "\n");
    let start = log.find("     Parameters of run case").expect("M listing");
    let end = start + log[start..].find("MU dCM_u").unwrap();
    let end = end + log[end..].find('\n').unwrap() + 1;
    assert_eq!(ours, format!("\n{}", &log[start..end]));
    // The listing's digits do not show everything: the mass file's values
    // themselves, and the CG at the reference point.
    let m = volar_io::run::mass::MassValues::from_file(case.mass.as_ref());
    let p = |k: volar_io::run::tables::Parameter| parval[k as usize].to_bits();
    use volar_io::run::tables::Parameter as P;
    assert_eq!(p(P::Mass), m.mass.to_bits());
    assert_eq!(p(P::Ixx), m.inertia[0][0].to_bits());
    assert_eq!(p(P::Ixy), m.inertia[0][1].to_bits());
    assert_eq!(p(P::Density), m.density.to_bits());
    assert_eq!(p(P::Gravity), m.gravity.to_bits());
    let h = &case.avl.header;
    assert_eq!(p(P::XCg), h.xyz_ref[0].to_bits());
    assert_eq!(p(P::Mach), h.mach.to_bits());
    assert_eq!(
        parval,
        RunCase::initial(
            mesh.n_controls,
            &volar_io::run::tables::CaseDefaults {
                mach: h.mach,
                xyz_ref: h.xyz_ref,
                cd_ref: h.cdp_used(),
                gravity: m.gravity,
                density: m.density,
                mass: m.mass,
                inertia: m.inertia,
                visc: [0.0; 4],
            }
        )
        .parameters
    );
    assert_eq!(
        case_parameters(&case, 1),
        Err(DirectError::NoSuchCase { case: 1, nrun: 1 })
    );
    // SYSMAT's inputs of the default case's solution.
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let t = Session::new()
        .exec(
            &case.avl,
            &mesh,
            &run,
            &vec![0.0; mesh.n_designs],
            TRIM_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap();
    let unitl = case.mass.as_ref().unwrap().length_unit.value;
    let want = sys_inputs(&case.avl, &mesh, parval, unitl, &t.solution);
    assert_eq!(case_sys_inputs(&case, &mesh, 0, &t.solution).unwrap(), want);
    assert_eq!(
        case_sys_inputs(&case, &mesh, 1, &t.solution),
        Err(DirectError::NoSuchCase { case: 1, nrun: 1 })
    );
}

#[test]
fn parameters_with_a_run_file_are_the_tables() {
    for name in ["plane", "b737", "supra"] {
        let (case, mesh) = load_case(name);
        let RunFile::Read { tables, .. } = &case.run else {
            panic!("{name} has a .run file");
        };
        for (ir, want) in tables.parval[..tables.nrun].iter().enumerate() {
            let got = case_parameters(&case, ir).unwrap();
            let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&got), bits(want), "{name} {ir}");
        }
        assert_eq!(
            case_parameters(&case, tables.nrun),
            Err(DirectError::NoSuchCase {
                case: tables.nrun,
                nrun: tables.nrun
            }),
            "{name}"
        );
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        let t = Session::new()
            .exec(
                &case.avl,
                &mesh,
                &run,
                &vec![0.0; mesh.n_designs],
                TRIM_ITERATIONS,
                AxisOptions::default(),
            )
            .unwrap();
        let unitl = case.mass.as_ref().map_or(1.0, |m| m.length_unit.value);
        let want = sys_inputs(&case.avl, &mesh, tables.parval[0], unitl, &t.solution);
        assert_eq!(
            case_sys_inputs(&case, &mesh, 0, &t.solution).unwrap(),
            want,
            "{name}"
        );
    }
}

/// T1148: AVL's `MSET 0` on plane without its `.run` file: the start-up
/// tables (`startup_tables`) with the mass file applied (`put_mass` over
/// `mset_cases(0, 1)`) print as OPER's `M` listing of the recorded session
/// tests/data/norunparams/plane-mset byte for byte; the CG is the mass
/// file's in Lunit bit for bit and the other parameters are unchanged.
#[test]
fn mset_without_a_run_file_is_avls() {
    use volar_io::run::mass::{MassValues, mset_cases, put_mass};
    use volar_io::run::tables::Parameter as P;
    let (case, mesh) = plane_without_run("t2");
    let before = volar_aero::startup_tables(&case, mesh.n_controls);
    let mut tables = before.clone();
    let m = MassValues::from_file(case.mass.as_ref());
    let cases = mset_cases(0, tables.nrun).unwrap();
    put_mass(&mut tables, cases, &m);
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let ours = volar_dyn::parmod::parameter_listing(
        1,
        1,
        tables.titles[0].as_deref(),
        &tables.parval[0],
        &units,
    );
    let log =
        std::fs::read_to_string(workspace_root().join("tests/data/norunparams/plane-mset.log"))
            .unwrap()
            .replace("\r\n", "\n");
    let start = log.find("     Parameters of run case").expect("M listing");
    let end = start + log[start..].find("MU dCM_u").unwrap();
    let end = end + log[end..].find('\n').unwrap() + 1;
    assert_eq!(ours, format!("\n{}", &log[start..end]));
    let p = &tables.parval[0];
    for (k, par) in [P::XCg, P::YCg, P::ZCg].into_iter().enumerate() {
        assert_eq!(
            p[par as usize].to_bits(),
            (m.cg[k] / m.length_unit).to_bits()
        );
    }
    assert_ne!(p[P::XCg as usize], before.parval[0][P::XCg as usize]);
    for (k, (a, b)) in p.iter().zip(&before.parval[0]).enumerate() {
        if ![P::XCg, P::YCg, P::ZCg].iter().any(|&q| q as usize == k) {
            assert_eq!(a.to_bits(), b.to_bits(), "parameter {k}");
        }
    }
}

/// T1149: plane with a `.run` file AVL gives up on (tests/data/norunparams/
/// plane-bad.run: `zero` as beta's constraint value): `RunFile::ReadError`,
/// and `startup_tables` holds RUNINI's one case with the mass file's
/// values, whose `M` listing equals the recorded session
/// (plane-badrun.log, "Internal run case defaults used") byte for byte.
#[test]
fn startup_after_a_run_file_read_error_is_avls() {
    let data = workspace_root().join("tests/data/norunparams");
    let d = std::env::temp_dir().join(format!("volar-badrun-{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&d).unwrap();
    for ext in ["avl", "mass"] {
        std::fs::copy(
            sample_path(&format!("plane.{ext}")),
            d.join(format!("plane.{ext}")),
        )
        .unwrap();
    }
    std::fs::copy(data.join("plane-bad.run"), d.join("plane.run")).unwrap();
    let path = d.join("plane.avl");
    let case = load(&path).unwrap();
    let RunFile::ReadError { report, .. } = &case.run else {
        panic!("plane-bad.run is a read error: {:?}", case.run);
    };
    assert!(report.error.is_some());
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &d, latin1).unwrap();
    let tables = volar_aero::startup_tables(&case, mesh.n_controls);
    assert_eq!(tables.nrun, 1);
    let (clean, _) = plane_without_run("t3");
    assert_eq!(tables, volar_aero::startup_tables(&clean, mesh.n_controls));
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let ours = volar_dyn::parmod::parameter_listing(
        1,
        1,
        tables.titles[0].as_deref(),
        &tables.parval[0],
        &units,
    );
    let log = std::fs::read_to_string(data.join("plane-badrun.log"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(log.contains(" Internal run case defaults used\n"));
    let start = log.find("     Parameters of run case").expect("M listing");
    let end = start + log[start..].find("MU dCM_u").unwrap();
    let end = end + log[end..].find('\n').unwrap() + 1;
    assert_eq!(ours, format!("\n{}", &log[start..end]));
    assert_eq!(
        case_parameters(&case, 1),
        Err(DirectError::NoSuchCase { case: 1, nrun: 1 })
    );
    assert_eq!(case_parameters(&case, 0).unwrap(), tables.parval[0]);
}
