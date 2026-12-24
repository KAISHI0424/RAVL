//! T652: `volar_io::case::load` never panics on a random `.avl`/`.mass`/`.run`
//! trio in a folder, and every error and warning it reports names its file
//! and a line inside it. Each of the three files is a sample's own file, a
//! sample file with lines deleted, duplicated, swapped, replaced or
//! inserted, random bytes, or (for `.mass` and `.run`) missing. All of
//! AVL's sample airfoil and body files sit in the same folder, so `AFILE`
//! and `BFILE` lines find them.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use proptest::prelude::*;
use volar_io::case::{LoadError, RunFile, load};
use volar_testdata::runs_dir;

/// The shared folder, with every sample `.dat` file copied in.
fn folder() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let d =
            std::env::temp_dir().join(format!("volar-case-no-panic-{}", volar_testdata::test_id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for e in std::fs::read_dir(runs_dir()).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "dat") {
                std::fs::copy(&p, d.join(p.file_name().unwrap())).unwrap();
            }
        }
        d
    })
}

/// Sample files of one kind (`avl`, `mass`, `run`), as lines of bytes.
fn samples(ext: &str) -> &'static [Vec<Vec<u8>>] {
    static AVL: OnceLock<Vec<Vec<Vec<u8>>>> = OnceLock::new();
    static MASS: OnceLock<Vec<Vec<Vec<u8>>>> = OnceLock::new();
    static RUN: OnceLock<Vec<Vec<Vec<u8>>>> = OnceLock::new();
    let cell = match ext {
        "avl" => &AVL,
        "mass" => &MASS,
        _ => &RUN,
    };
    cell.get_or_init(|| {
        let mut names: Vec<PathBuf> = std::fs::read_dir(runs_dir())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == ext))
            .collect();
        names.sort();
        names
            .iter()
            .map(|p| {
                std::fs::read(p)
                    .unwrap()
                    .split(|&b| b == b'\n')
                    .map(<[u8]>::to_vec)
                    .collect()
            })
            .collect()
    })
}

#[derive(Debug, Clone)]
enum Edit {
    Delete(usize),
    Duplicate(usize),
    Swap(usize, usize),
    Replace(usize, Vec<u8>),
    Insert(usize, Vec<u8>),
}

#[derive(Debug, Clone)]
enum Source {
    Missing,
    Sample(usize, Vec<Edit>),
    Bytes(Vec<u8>),
}

fn line_bytes() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        proptest::collection::vec(any::<u8>(), 0..40),
        "[ -~\t]{0,60}".prop_map(String::into_bytes),
        prop::sample::select(vec![
            "SURFACE",
            "BODY",
            "SECTION",
            "AFILE",
            "BFILE",
            "NACA",
            "AIRFOIL",
            "CONTROL",
            "DESIGN",
            "YDUPLICATE",
            "SCALE",
            "TRANSLATE",
            "ANGLE",
            "NOWAKE",
            "COMPONENT",
            " Run case  1:  x",
            " Run case 26:",
            " alpha -> CL = 1",
            " Mach = 0.9",
            "Lunit = 0.0254 m",
            "* 1 1 1",
            "+ 0 0 0",
            "1 2 3 4 5 6 7 8 9 10 11",
            "",
            "   ",
            ":",
            "->",
            "=",
            "1e999",
            "NaN",
            "-0",
            "0 0 0 0 0",
        ])
        .prop_map(|s| s.as_bytes().to_vec()),
    ]
}

fn edit() -> impl Strategy<Value = Edit> {
    let i = 0usize..400;
    prop_oneof![
        i.clone().prop_map(Edit::Delete),
        i.clone().prop_map(Edit::Duplicate),
        (i.clone(), i.clone()).prop_map(|(a, b)| Edit::Swap(a, b)),
        (i.clone(), line_bytes()).prop_map(|(a, l)| Edit::Replace(a, l)),
        (i, line_bytes()).prop_map(|(a, l)| Edit::Insert(a, l)),
    ]
}

fn source(missing: bool) -> impl Strategy<Value = Source> {
    let sample = (0usize..1000, proptest::collection::vec(edit(), 0..6))
        .prop_map(|(k, e)| Source::Sample(k, e));
    let bytes = proptest::collection::vec(any::<u8>(), 0..600).prop_map(Source::Bytes);
    if missing {
        prop_oneof![1 => Just(Source::Missing), 6 => sample, 1 => bytes].boxed()
    } else {
        prop_oneof![6 => sample, 1 => bytes].boxed()
    }
}

/// The file's bytes, or `None` for a missing file.
fn build(src: &Source, ext: &str) -> Option<Vec<u8>> {
    match src {
        Source::Missing => None,
        Source::Bytes(b) => Some(b.clone()),
        Source::Sample(k, edits) => {
            let all = samples(ext);
            let mut lines = all[k % all.len()].clone();
            for e in edits {
                let n = lines.len().max(1);
                match e {
                    Edit::Delete(i) if !lines.is_empty() => {
                        lines.remove(i % n);
                    }
                    Edit::Duplicate(i) if !lines.is_empty() => {
                        let l = lines[i % n].clone();
                        lines.insert(i % n, l);
                    }
                    Edit::Swap(a, b) if !lines.is_empty() => lines.swap(a % n, b % n),
                    Edit::Replace(i, l) if !lines.is_empty() => lines[i % n] = l.clone(),
                    Edit::Insert(i, l) => {
                        let at = i % (lines.len() + 1);
                        lines.insert(at, l.clone());
                    }
                    _ => {}
                }
            }
            Some(lines.join(&b'\n'))
        }
    }
}

/// Lines a reader can count in `bytes`: every LF and CR may end one.
fn max_line(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| b == b'\n' || b == b'\r').count() + 1
}

fn check(avl: &Source, mass: &Source, run: &Source) -> Result<(), TestCaseError> {
    static N: AtomicUsize = AtomicUsize::new(0);
    let stem = format!("c{}", N.fetch_add(1, Ordering::Relaxed));
    let dir = folder();
    let avl_path = dir.join(format!("{stem}.avl"));
    let mass_path = dir.join(format!("{stem}.mass"));
    let run_path = dir.join(format!("{stem}.run"));
    let avl_bytes = build(avl, "avl").unwrap();
    std::fs::write(&avl_path, &avl_bytes).unwrap();
    let mass_bytes = build(mass, "mass");
    let run_bytes = build(run, "run");
    for (p, b) in [(&mass_path, &mass_bytes), (&run_path, &run_bytes)] {
        if let Some(b) = b {
            std::fs::write(p, b).unwrap();
        }
    }
    let result = load(&avl_path);
    for p in [&avl_path, &mass_path, &run_path] {
        let _ = std::fs::remove_file(p);
    }
    match result {
        Ok(case) => {
            prop_assert_eq!(&case.mass_path, &mass_path);
            prop_assert_eq!(&case.run_path, &run_path);
            let n = max_line(&avl_bytes);
            for w in &case.avl.warnings {
                prop_assert!((1..=n).contains(&w.line), "avl warning {:?} of {}", w, n);
            }
            match (&case.mass, &mass_bytes) {
                (Some(m), Some(b)) => {
                    let n = max_line(b);
                    for w in &m.warnings {
                        prop_assert!((1..=n).contains(&w.line), "mass warning {:?} of {}", w, n);
                    }
                }
                (None, None) => {}
                (m, b) => prop_assert!(false, "mass {:?} for file {:?}", m.is_some(), b.is_some()),
            }
            match (&case.run, &run_bytes) {
                (RunFile::Missing, None) => {}
                (RunFile::Read { report, .. } | RunFile::ReadError { report, .. }, Some(b)) => {
                    let n = max_line(b);
                    for w in &report.warnings {
                        prop_assert!((1..=n).contains(&w.line), "run warning {:?} of {}", w, n);
                    }
                    let prefix = format!("{}:", run_path.display());
                    for t in case.run_warnings() {
                        prop_assert!(t.starts_with(&prefix), "{}", t);
                    }
                }
                (r, b) => prop_assert!(false, "run {:?} for file {:?}", r, b.is_some()),
            }
        }
        Err(LoadError::Avl { path, error }) => {
            prop_assert_eq!(&path, &avl_path);
            let n = max_line(&avl_bytes);
            prop_assert!((1..=n).contains(&error.line), "{} of {}", error, n);
            prop_assert!(error.column >= 1, "{}", error);
            prop_assert!(!error.message.is_empty());
            let text = LoadError::Avl { path, error }.to_string();
            prop_assert!(
                text.starts_with(&format!("{}: ", avl_path.display())),
                "{}",
                text
            );
        }
        Err(LoadError::RunCrash { path, line }) => {
            prop_assert_eq!(&path, &run_path);
            let n = max_line(run_bytes.as_deref().unwrap_or_default());
            prop_assert!((1..=n).contains(&line), "line {} of {}", line, n);
        }
        Err(e @ LoadError::Open { .. }) => prop_assert!(false, "{}", e),
    }
    Ok(())
}

#[test]
fn every_sample_trio_loads() {
    // Each sample .avl with its own .mass and .run where they exist.
    let dir = folder();
    let runs = runs_dir();
    let mut names: Vec<PathBuf> = std::fs::read_dir(&runs)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .collect();
    names.sort();
    let (mut ok, mut refused) = (0, 0);
    for p in &names {
        let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
        let target = dir.join(format!("s-{stem}.avl"));
        std::fs::copy(p, &target).unwrap();
        for ext in ["mass", "run"] {
            let from = p.with_extension(ext);
            let to = target.with_extension(ext);
            if from.exists() {
                std::fs::copy(&from, &to).unwrap();
            }
        }
        match load(&target) {
            Ok(_) => ok += 1,
            Err(LoadError::Avl { .. }) => refused += 1,
            Err(e) => panic!("{}: {e}", p.display()),
        }
    }
    assert_eq!(ok + refused, names.len());
    assert!(ok > 40, "{ok} loaded, {refused} refused");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]
    #[test]
    fn random_trios_never_panic(
        avl in source(false),
        mass in source(true),
        run in source(true),
    ) {
        check(&avl, &mass, &run)?;
    }
}
