//! T972: OPER's options reaching `X` on random settings: a Z plane
//! (none, ground or free surface at a random height), vortex core sizes
//! (`CC`, `CW`) and a spanwise axis (`S`) set through `O`, then `X` in
//! `oper_session` on plane. The stored run case must equal, bit for bit,
//! a fresh `Session::exec` on a header and mesh built with those options,
//! and a second `X` with the same options builds no new setup.

mod common;

use std::sync::OnceLock;

use proptest::prelude::*;
use volar_aero::exec::{
    AxisOptions, Session, TRIM_ITERATIONS, case_constraints, references, store_converged,
};
use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_aero::options::OperOptions;
use volar_geom::mesh::Mesh;
use volar_io::avl::VortexCore;
use volar_io::case::{Case, RunFile};
use volar_io::run::tables::UnitNames;
use volar_testdata::runs_dir;

fn plane() -> &'static (Case, Mesh) {
    static PLANE: OnceLock<(Case, Mesh)> = OnceLock::new();
    PLANE.get_or_init(|| common::load_case("plane"))
}

/// Runs `keys` (after `oper`) on plane; the text and run case 1's
/// `PARVAL`.
fn run(keys: &[String]) -> (String, [f64; 30]) {
    let (case, mesh) = plane();
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = UnitNames::default();
    let mut options = OperOptions::new(&case.avl);
    let (mut irun, mut irune) = (1, 0);
    let mut solver = OperSolver::new(case.clone(), mesh.clone());
    let mut lines = keys.iter().map(String::as_str);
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
            options: Some(&mut options),
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, &mut lines)
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.next(), None);
    (String::from_utf8(text).unwrap(), tables.parval[0])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn options_reach_x(
        izsym in -1i32..2,
        zsym in -8i32..-1,
        cc in 0i32..3,
        cw in 0i32..5,
        axis in 0usize..3,
    ) {
        let zsym = f64::from(zsym) / 4.0;
        let (cc, cw) = (f64::from(cc) / 4.0, f64::from(cw) / 2.0);
        let saxfr = [0.25, 0.5, 0.75][axis];
        let mut keys: Vec<String> = ["o", "z", &izsym.to_string()].map(String::from).to_vec();
        if izsym != 0 {
            keys.push(zsym.to_string());
        }
        keys.extend([format!("cc {cc}"), format!("cw {cw}"), format!("s {saxfr}"), String::new(), "x".into()]);
        let (_, parval) = run(&[keys.clone(), vec![String::new()]].concat());

        // The same solve from a fresh session on a moved header and mesh.
        let (case, _) = plane();
        let mut file = case.avl.clone();
        file.header.izsym = izsym;
        file.header.zsym = if izsym == 0 { case.avl.header.zsym } else { zsym };
        let src = file.header.core.unwrap_or_default().source_factor;
        file.header.core = Some(VortexCore { chord_factor: cc, width_factor: cw, source_factor: src });
        let mesh = Mesh::from_avl_with_span_axis(&file, &runs_dir(), false, saxfr).unwrap();
        let run_case = case_constraints(&case.run, &file.header, mesh.n_controls, 0).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        let t = Session::new()
            .exec(&file, &mesh, &run_case, &deldes, TRIM_ITERATIONS, AxisOptions::default())
            .unwrap();
        let mut fresh = match &case.run {
            RunFile::Read { tables, .. } => tables.parval[0],
            _ => unreachable!(),
        };
        store_converged(&t, &references(&file.header), &mut fresh);
        prop_assert_eq!(parval.map(f64::to_bits), fresh.map(f64::to_bits));

        // A second X with the same options keeps the setup.
        let (text, _) = run(&[keys, vec!["x".into(), String::new()]].concat());
        prop_assert_eq!(text.matches("  Building normalwash AIC matrix...\n").count(), 1);
    }
}
