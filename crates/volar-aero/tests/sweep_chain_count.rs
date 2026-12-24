//! T1606: a geometry sweep whose rows share one Mach number and reference
//! point assembles the AIC matrix in full once (the first group's setup;
//! later groups update it, `Prepared::into_moved` and `into_moved_fast`),
//! exact and fast; with the Mach number swept too, the groups are solved
//! apart and each setup assembles in full. One test in its own binary, as
//! the count is per process.

use volar_aero::exec::{AxisOptions, case_values};
use volar_aero::full_assemblies;
use volar_aero::sweep::sweep_file_csv_models_with;
use volar_geom::mesh::Mesh;
use volar_io::avl::model_value;
use volar_io::sweep::parse_sweep;
use volar_testdata::runs_dir;

#[test]
fn a_chained_sweep_assembles_once() {
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-chain-count-{}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs_dir().join("b737.avl"), dir.join("b737.avl")).unwrap();
    let case = volar_io::case::load(&dir.join("b737.avl")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let mesh = Mesh::from_avl(&case.avl, &runs_dir(), false).unwrap();
    let base = case_values(
        &case.run,
        &case.avl.header,
        case.avl.control_names().len(),
        0,
    )
    .unwrap();
    let deldes = vec![0.0; case.avl.design_names().len()];
    let x0 = model_value(&case.avl, "Fin.translate_x").unwrap();
    let fins: Vec<String> = (0..4)
        .map(|k| format!("{}", x0 + 0.3 * f64::from(k)))
        .collect();
    let count = |mach: &str, fast: bool| {
        let s = parse_sweep(&format!(
            "[sweep]\nmodel = \"b737.avl\"\n[[parameter]]\npath = \"Fin.translate_x\"\n\
             values = [{}]\n[[parameter]]\npath = \"alpha\"\nvalues = [0, 2, 4, 6, 8]\n\
             [[parameter]]\npath = \"Mach\"\nvalues = [{mach}]\n",
            fins.join(", ")
        ))
        .unwrap();
        let before = full_assemblies();
        let csv = sweep_file_csv_models_with(
            &s,
            &case.avl,
            &mesh,
            &runs_dir(),
            false,
            &base,
            &deldes,
            AxisOptions::default(),
            fast,
            &mut |_, _| {},
        )
        .unwrap();
        assert!(csv.lines().skip(1).all(|r| r.ends_with(',')), "{csv}");
        full_assemblies() - before
    };
    assert_eq!(count("0.3", false), 1);
    assert_eq!(count("0.3", true), 1);
    // Two Mach numbers: every group (4 fin positions) solved on its own,
    // one setup per Mach number.
    let apart = count("0.2, 0.3", false);
    assert_eq!(apart, 8);
}
