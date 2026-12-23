//! T058: applying the mass file to run cases (`MSET i`, AVL's `MASPUT`).
//! For every sample with a `.mass` and a `.run` file, and the scenarios in
//! `tests/data/mset/cases` (unit scales, multipliers and products of
//! inertia; masses that add up to zero; a mass file without items; no mass
//! file; every parameter line given twice, of which AVL keeps the last),
//! the reference AVL 3.52 ran `MSET i` right after start-up and
//! saved its run cases (`tests/data/mset/run.sh`). VOLAR loads the same
//! case, applies `MSET i` and writes the cases (T059's writer): the bytes
//! equal AVL's.

use proptest::prelude::*;
use volar_io::case::{RunFile, load};
use volar_io::run::mass::{MassValues, mset_cases, put_mass};
use volar_io::run::read::RunTables;
use volar_io::run::tables::{IPTOT, Parameter, UnitNames};
use volar_io::run::write::write_run;
use volar_testdata::workspace_root;

/// The parameters `MASPUT` sets.
const MASS_PARAMETERS: [Parameter; 12] = [
    Parameter::Mass,
    Parameter::Ixx,
    Parameter::Iyy,
    Parameter::Izz,
    Parameter::Ixy,
    Parameter::Iyz,
    Parameter::Izx,
    Parameter::Gravity,
    Parameter::Density,
    Parameter::XCg,
    Parameter::YCg,
    Parameter::ZCg,
];

#[test]
fn mset_then_save_equals_avls_file() {
    let dir = workspace_root().join("tests/data/mset");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".run").map(str::to_string))
        .collect();
    names.sort();
    let (mut files, mut changed, mut refused, mut no_mass, mut zero_mass) = (0, 0, 0, 0, 0);
    for full in &names {
        let mut parts = full.split("__");
        let (folder, name, index) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap().parse::<i64>().unwrap(),
        );
        let case_dir = match folder {
            "runs" => workspace_root().join("reference/avl-3.52/runs"),
            _ => dir.join("cases"),
        };
        let case = load(&case_dir.join(format!("{name}.avl"))).unwrap();
        let RunFile::Read { mut tables, report } = case.run else {
            panic!("{full}: {:?}", case.run)
        };
        let controls = case.avl.control_name_bytes();
        let units = case
            .mass
            .as_ref()
            .map_or_else(UnitNames::default, UnitNames::from_mass);
        let before = tables.clone();
        let m = MassValues::from_file(case.mass.as_ref());
        no_mass += usize::from(case.mass.is_none());
        zero_mass += usize::from(m.mass == 0.0);
        match mset_cases(index, tables.nrun) {
            Some(cases) => {
                put_mass(&mut tables, cases.clone(), &m);
                changed += cases.count();
            }
            None => refused += 1,
        }
        let got = write_run(&tables, &controls, &units, report.latin1);
        let want: Vec<u8> = std::fs::read(dir.join(format!("{full}.run")))
            .unwrap()
            .into_iter()
            .filter(|&b| b != b'\r')
            .collect();
        assert!(
            got == want,
            "{full}:\n{}\nAVL:\n{}",
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(&want)
        );
        // MSET changes only the mass parameters of the cases it names.
        for ir in 0..tables.nrun {
            assert_eq!(tables.titles[ir], before.titles[ir], "{full}");
            assert_eq!(tables.icon[ir], before.icon[ir], "{full}");
            assert_eq!(tables.conval[ir], before.conval[ir], "{full}");
            for k in Parameter::ALL {
                if !MASS_PARAMETERS.contains(&k) {
                    let (a, b) = (tables.parval[ir][k as usize], before.parval[ir][k as usize]);
                    assert_eq!(a.to_bits(), b.to_bits(), "{full} case {} {k:?}", ir + 1);
                }
            }
        }
        files += 1;
    }
    // 9 samples with MSET 0, 6 of them with MSET 3, 5 scenarios times 3
    // (m05: every parameter line given twice, T656).
    assert_eq!((files, refused, no_mass, zero_mass), (30, 5, 3, 6));
    // MSET 0 on the samples' 39 cases, MSET 3 on 6 samples, MSET 0 and 2
    // on the scenarios' 5 cases (MSET 9 is refused).
    assert_eq!(changed, 39 + 6 + 5 * (5 + 1));
}

fn tables_with(nrun: usize, seed: f64) -> RunTables {
    let mut t = RunTables::zeroed(2);
    t.nrun = nrun;
    for (ir, p) in t.parval.iter_mut().enumerate().take(nrun) {
        for (k, v) in p.iter_mut().enumerate() {
            *v = seed + (ir * IPTOT + k) as f64;
        }
    }
    t
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// MSET sets exactly AVL's twelve parameters of the cases it names, is
    /// idempotent, and stores the CG in `Lunit`.
    #[test]
    fn mset_sets_only_mass_parameters(
        nrun in 0usize..8,
        index in -2i64..10,
        mass in -1e3f64..1e3,
        cg in prop::array::uniform3(-1e3f64..1e3),
        unitl in 1e-3f64..1e3,
        diag in prop::array::uniform3(0f64..1e3),
        prod in prop::array::uniform3(-1e2f64..1e2),
        gravity in 0.1f64..100.0,
        density in 1e-4f64..10.0,
        seed in -1e3f64..1e3,
    ) {
        let m = MassValues {
            mass,
            inertia: [
                [diag[0], -prod[0], -prod[1]],
                [-prod[0], diag[1], -prod[2]],
                [-prod[1], -prod[2], diag[2]],
            ],
            cg: cg.map(|c| c * unitl),
            length_unit: unitl,
            gravity,
            density,
        };
        let before = tables_with(nrun, seed);
        let mut t = before.clone();
        let cases = mset_cases(index, nrun);
        prop_assert_eq!(
            cases.is_some(),
            (index == 0 && nrun > 0) || (1..=nrun as i64).contains(&index)
        );
        if let Some(c) = cases.clone() {
            put_mass(&mut t, c, &m);
        }
        let once = t.clone();
        if let Some(c) = cases.clone() {
            put_mass(&mut t, c, &m);
        }
        prop_assert_eq!(&t, &once);
        for ir in 0..t.parval.len() {
            let named = cases.as_ref().is_some_and(|c| c.contains(&(ir + 1)));
            for k in Parameter::ALL {
                let (a, b) = (t.parval[ir][k as usize], before.parval[ir][k as usize]);
                if !(named && MASS_PARAMETERS.contains(&k)) {
                    prop_assert_eq!(a.to_bits(), b.to_bits());
                }
            }
            if named {
                let p = |k: Parameter| t.parval[ir][k as usize];
                prop_assert_eq!(p(Parameter::Mass), mass);
                prop_assert_eq!(p(Parameter::Ixx), diag[0]);
                prop_assert_eq!(p(Parameter::Izz), diag[2]);
                prop_assert_eq!(p(Parameter::Ixy), -prod[0]);
                prop_assert_eq!(p(Parameter::Izx), -prod[1]);
                prop_assert_eq!(p(Parameter::Iyz), -prod[2]);
                prop_assert_eq!(p(Parameter::Gravity), gravity);
                prop_assert_eq!(p(Parameter::Density), density);
                for (k, c) in [Parameter::XCg, Parameter::YCg, Parameter::ZCg].into_iter().zip(cg) {
                    prop_assert!((p(k) - c).abs() <= 1e-12 * c.abs().max(1.0));
                }
            }
        }
    }
}
