//! T061: every AVL 3.52 sample loads as a case (`volar_io::case::load`),
//! with all its airfoil and body files, its `.mass` file and its `.run`
//! file where one is beside it. Only `suprabad`, whose body file is
//! missing for AVL too, loses something: its body.

use volar_io::avl::Airfoil;
use volar_io::case::{RunFile, companion_path, load};
use volar_testdata::workspace_root;

#[test]
fn every_sample_loads_with_its_files() {
    let runs = workspace_root().join("reference/avl-3.52/runs");
    let mut names: Vec<_> = std::fs::read_dir(&runs)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "avl"))
        .collect();
    names.sort();
    let (mut cases, mut with_mass, mut with_run, mut run_cases) = (0, 0, 0, 0);
    let (mut afiles, mut bfiles) = (0, 0);
    let mut file_warnings = Vec::new();
    for path in &names {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let case = load(path).unwrap_or_else(|e| panic!("{e}"));
        cases += 1;
        // Every shape file the file names was found and used.
        for w in &case.avl.warnings {
            let m = &w.message;
            if m.contains("can't read") || m.contains("dropped") || m.contains("No such file") {
                file_warnings.push(format!("{name}: {m}"));
            }
        }
        for s in &case.avl.surfaces {
            for sec in &s.sections {
                if let Some(a) = &sec.airfoil
                    && matches!(a.shape, Airfoil::File(_))
                {
                    afiles += 1;
                }
            }
        }
        bfiles += case
            .avl
            .bodies
            .iter()
            .filter(|b| b.file().is_some())
            .count();
        // The mass and run files are there exactly when AVL would find them.
        assert_eq!(
            case.mass.is_some(),
            companion_path(path, "mass").is_file(),
            "{name}"
        );
        with_mass += usize::from(case.mass.is_some());
        match &case.run {
            RunFile::Missing => assert!(!companion_path(path, "run").exists(), "{name}"),
            RunFile::Read { tables, report } => {
                with_run += 1;
                run_cases += tables.nrun;
                assert!(tables.nrun >= 1, "{name}");
                // Every name in the sample run files is known.
                assert!(report.messages.is_empty(), "{name}: {:?}", report.messages);
            }
            RunFile::ReadError { report, .. } => panic!("{name}: {:?}", report.error),
        }
    }
    println!(
        "{cases} samples, {with_mass} with .mass, {with_run} with .run ({run_cases} run cases), \
         {afiles} AFILE sections, {bfiles} bodies from files"
    );
    assert_eq!(cases, 55);
    assert_eq!((with_mass, with_run, run_cases), (10, 16, 50));
    assert_eq!((afiles, bfiles), (180, 9));
    // The operating system's message follows (it differs on Windows).
    assert_eq!(file_warnings.len(), 1, "{file_warnings:?}");
    assert!(
        file_warnings[0].starts_with(
            "suprabad: body \"Fuse pod\" dropped, as AVL 3.52 drops it: can't read fuseSuprax.dat: "
        ),
        "{file_warnings:?}"
    );
}
