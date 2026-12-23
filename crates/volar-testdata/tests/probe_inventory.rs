//! T142: every Fortran probe has a committed output and every output has a
//! probe; every probe input has its generator script and is read by a probe;
//! and every output is read by some Rust test.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use volar_testdata::workspace_root;

/// File stems in `dir` with one of `exts`, as `stem -> file name`.
fn stems(dir: &Path, exts: &[&str]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| exts.iter().any(|e| x == *e)))
        .map(|p| {
            (
                p.file_stem().unwrap().to_string_lossy().into_owned(),
                p.file_name().unwrap().to_string_lossy().into_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

/// Everything the inventory looks at.
struct Tree {
    /// Probe sources (`tools/probes/src/*.f90`, `*.f`): stem, file name, text.
    probes: Vec<(String, String, String)>,
    /// Committed outputs (`tests/data/probes/*.txt`): stem.
    outputs: Vec<String>,
    /// Probe inputs (`tools/probes/data/*.txt`): stem.
    inputs: Vec<String>,
    /// Generator scripts (`tools/probes/data/gen_*.py`): stem without `gen_`.
    generators: Vec<String>,
    /// The text of every Rust file under `crates/`, except this test.
    rust: Vec<String>,
}

/// Every inconsistency, as a message naming the file.
fn problems(t: &Tree) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (stem, file, _) in &t.probes {
        if !seen.insert(stem.clone()) {
            out.push(format!(
                "tools/probes/src/{file}: a second probe named '{stem}'"
            ));
        }
        if !t.outputs.contains(stem) {
            out.push(format!(
                "tools/probes/src/{file}: no output tests/data/probes/{stem}.txt (run tools/probes/run.sh)"
            ));
        }
    }
    for stem in &t.outputs {
        if !t.probes.iter().any(|(s, _, _)| s == stem) {
            out.push(format!(
                "tests/data/probes/{stem}.txt: no probe tools/probes/src/{stem}.f90 or .f"
            ));
        }
        let quoted = format!("\"{stem}\"");
        let path = format!("probes/{stem}.txt");
        if !t
            .rust
            .iter()
            .any(|r| r.contains(&quoted) || r.contains(&path))
        {
            out.push(format!(
                "tests/data/probes/{stem}.txt: no Rust test reads it"
            ));
        }
    }
    for stem in &t.inputs {
        if !t.generators.contains(stem) {
            out.push(format!(
                "tools/probes/data/{stem}.txt: no generator tools/probes/data/gen_{stem}.py"
            ));
        }
        let path = format!("tools/probes/data/{stem}.txt");
        if !t.probes.iter().any(|(_, _, text)| text.contains(&path)) {
            out.push(format!("tools/probes/data/{stem}.txt: no probe reads it"));
        }
    }
    for stem in &t.generators {
        if !t.inputs.contains(stem) {
            out.push(format!("tools/probes/data/gen_{stem}.py: its output tools/probes/data/{stem}.txt is missing"));
        }
    }
    out
}

fn rust_files(dir: &Path, out: &mut Vec<String>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "target") {
                rust_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("probe_inventory.rs") {
            out.push(fs::read_to_string(&p).unwrap());
        }
    }
}

fn tree() -> Tree {
    let root = workspace_root();
    let src = root.join("tools/probes/src");
    let probes = stems(&src, &["f90", "f"])
        .into_iter()
        .map(|(s, f)| {
            let text = fs::read_to_string(src.join(&f)).unwrap();
            (s, f, text)
        })
        .collect();
    let data = root.join("tools/probes/data");
    let mut rust = Vec::new();
    rust_files(&root.join("crates"), &mut rust);
    Tree {
        probes,
        outputs: stems(&root.join("tests/data/probes"), &["txt"])
            .into_iter()
            .map(|(s, _)| s)
            .collect(),
        inputs: stems(&data, &["txt"]).into_iter().map(|(s, _)| s).collect(),
        generators: stems(&data, &["py"])
            .into_iter()
            .filter_map(|(s, _)| s.strip_prefix("gen_").map(str::to_string))
            .collect(),
        rust,
    }
}

#[test]
fn every_probe_output_input_and_test_matches_up() {
    let t = tree();
    assert!(t.probes.len() >= 20, "{} probes", t.probes.len());
    assert_eq!(problems(&t), Vec::<String>::new());
}

#[test]
fn each_kind_of_gap_is_reported_naming_the_file() {
    let base = || Tree {
        probes: vec![
            (
                "a".into(),
                "a.f90".into(),
                "open 'tools/probes/data/in.txt'".into(),
            ),
            ("b".into(), "b.f".into(), String::new()),
        ],
        outputs: vec!["a".into(), "b".into()],
        inputs: vec!["in".into()],
        generators: vec!["in".into()],
        rust: vec![
            "probe_rows(\"a\")".into(),
            "read(\"tests/data/probes/b.txt\")".into(),
        ],
    };
    assert_eq!(problems(&base()), Vec::<String>::new());

    let mut t = base();
    t.outputs.retain(|s| s != "b");
    assert_eq!(
        problems(&t),
        ["tools/probes/src/b.f: no output tests/data/probes/b.txt (run tools/probes/run.sh)"]
    );

    let mut t = base();
    t.outputs.push("c".into());
    t.rust.push("\"c\"".into());
    assert_eq!(
        problems(&t),
        ["tests/data/probes/c.txt: no probe tools/probes/src/c.f90 or .f"]
    );

    let mut t = base();
    t.rust.remove(0);
    assert_eq!(
        problems(&t),
        ["tests/data/probes/a.txt: no Rust test reads it"]
    );

    let mut t = base();
    t.probes.push(("a".into(), "a.f".into(), String::new()));
    assert_eq!(
        problems(&t),
        ["tools/probes/src/a.f: a second probe named 'a'"]
    );

    let mut t = base();
    t.generators.clear();
    assert_eq!(
        problems(&t),
        ["tools/probes/data/in.txt: no generator tools/probes/data/gen_in.py"]
    );

    let mut t = base();
    t.probes[0].2.clear();
    assert_eq!(
        problems(&t),
        ["tools/probes/data/in.txt: no probe reads it"]
    );

    let mut t = base();
    t.inputs.clear();
    assert_eq!(
        problems(&t),
        ["tools/probes/data/gen_in.py: its output tools/probes/data/in.txt is missing"]
    );
}
