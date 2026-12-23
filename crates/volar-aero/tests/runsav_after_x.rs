//! T750: what a converged EXEC stores in its run case. AVL executed every
//! run case of each sample in order and saved the run cases
//! (`tests/data/runsav-x/run.sh`): alpha, beta, the rates and CL of each
//! case are the converged ones. VOLAR replays the session (`Session::exec`),
//! stores each result (`store_converged`) and writes the run file
//! (`write_run`): every line equals AVL's byte for byte, except numbers
//! that are round-off on both sides (a rate of 1e-33 that the Newton loop
//! leaves; its digits are noise).

use volar_aero::{
    AxisOptions, Session, TRIM_ITERATIONS, case_constraints, references, store_converged,
};
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, load};
use volar_io::run::tables::UnitNames;
use volar_io::run::write::write_run;
use volar_testdata::{runs_dir, workspace_root};

/// A G14.6 value below this on both sides is round-off.
const NOISE: f64 = 1e-12;

/// The line's value after `=` (the first word), if it parses.
fn value(line: &str) -> Option<f64> {
    line.split_once('=')?
        .1
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

#[test]
fn saved_run_cases_after_x_are_avls() {
    let dir = workspace_root().join("tests/data/runsav-x");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".run").map(str::to_string))
        .collect();
    names.sort();
    let (mut samples, mut cases, mut lines, mut noise, mut stored) = (0, 0, 0, 0, 0);
    for name in &names {
        let path = runs_dir().join(format!("{name}.avl"));
        let case = load(&path).unwrap();
        let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
        let mesh = Mesh::from_avl(&case.avl, &runs_dir(), latin1).unwrap();
        let RunFile::Read { tables, report } = &case.run else {
            panic!("{name}: {:?}", case.run);
        };
        let before = tables.clone();
        let mut tables = tables.clone();
        let refs = references(&case.avl.header);
        let mut session = Session::new();
        for ir in 0..tables.nrun {
            let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
            let t = session
                .exec(
                    &case.avl,
                    &mesh,
                    &run,
                    &vec![0.0; mesh.n_designs],
                    TRIM_ITERATIONS,
                    AxisOptions::default(),
                )
                .unwrap_or_else(|e| panic!("{name} case {}: {e}", ir + 1));
            store_converged(&t, &refs, &mut tables.parval[ir]);
            cases += 1;
        }
        let controls = case.avl.control_name_bytes();
        let units = case
            .mass
            .as_ref()
            .map_or_else(UnitNames::default, UnitNames::from_mass);
        let ours = String::from_utf8(write_run(&tables, &controls, &units, report.latin1)).unwrap();
        // The lines the stored results change (beyond round-off): without
        // `store_converged` these would not match.
        let old = String::from_utf8(write_run(&before, &controls, &units, report.latin1)).unwrap();
        stored += ours
            .lines()
            .zip(old.lines())
            .filter(|(a, b)| {
                a != b
                    && !(value(a).unwrap_or(1.0).abs() < NOISE
                        && value(b).unwrap_or(1.0).abs() < NOISE)
            })
            .count();
        let want = std::fs::read_to_string(dir.join(format!("{name}.run")))
            .unwrap()
            .replace("\r\n", "\n");
        let (o, w): (Vec<&str>, Vec<&str>) = (ours.lines().collect(), want.lines().collect());
        assert_eq!(o.len(), w.len(), "{name}");
        for (k, (a, b)) in o.iter().zip(&w).enumerate() {
            lines += 1;
            if a == b {
                continue;
            }
            let (x, y) = (value(a), value(b));
            let tiny = |v: Option<f64>| v.is_some_and(|v| v.abs() < NOISE);
            let same_label = a.split_once('=').map(|p| p.0) == b.split_once('=').map(|p| p.0);
            assert!(
                same_label && tiny(x) && tiny(y),
                "{name} line {}: {a:?} vs {b:?}",
                k + 1
            );
            noise += 1;
        }
        samples += 1;
    }
    eprintln!(
        "{samples} samples, {cases} cases, {lines} lines ({stored} changed by the stored results), \
         {noise} differ by round-off"
    );
    assert_eq!((samples, cases, lines, stored), (16, 50, 2145, 75));
    // Which round-off digits agree depends on the math library.
    if volar_testdata::GLIBC_MATH {
        assert_eq!(noise, 127);
    }
}
