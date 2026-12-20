//! T1257: docs/sweep.md's documented example runs end to end. The page's
//! first TOML block (b737 with its mass and run files, alpha and beta as
//! run-case parameters, `Wing.section2.chord` as a model path) is written
//! beside copies of b737's files and goes through `run_sweep_file`, so the
//! page cannot drift from what the runner accepts. b737's run case 1
//! trims the elevator to Cm = 0 (`elevator -> Cm pitchmom`) and alpha is
//! a parameter, so every point is trimmed in the elevator alone (T1553).

use ravl_aero::AxisOptions;
use ravl_aero::sweep::{read_sweep_file_csv, run_sweep_file};
use ravl_testdata::{runs_dir, workspace_root};

/// The first ```toml block of docs/sweep.md, without its `samples` and
/// `seed` lines (they go with `sampling = "lhs"`, which the example
/// names only in a comment; ravl-io's sweep_write.rs drops them the same
/// way).
fn example() -> String {
    let page = std::fs::read_to_string(workspace_root().join("docs/sweep.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = page.find("```toml\n").expect("a TOML block") + "```toml\n".len();
    let len = page[start..].find("```").expect("its end");
    page[start..start + len]
        .lines()
        .filter(|l| !l.starts_with("samples") && !l.starts_with("seed"))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn the_documented_example_solves() {
    let text = example();
    let sweep = ravl_io::sweep::parse_sweep(&text).unwrap();
    let count = sweep.point_count().unwrap();
    assert_eq!(count, 3 * 5 * 5);
    let dir = std::env::temp_dir().join(format!("ravl-sweep-doc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in std::fs::read_dir(runs_dir()).unwrap() {
        let p = f.unwrap().path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        // b737's own files and its airfoils.
        if name.starts_with("b737") || name.ends_with(".dat") {
            std::fs::copy(&p, dir.join(&name)).unwrap();
        }
    }
    std::fs::write(dir.join("sweep.toml"), &text).unwrap();
    let csv = run_sweep_file(&dir.join("sweep.toml"), AxisOptions::default(), None).unwrap();
    let table = read_sweep_file_csv(&csv).unwrap();
    assert_eq!(table.parameters, ["alpha", "beta", "Wing.section2.chord"]);
    assert_eq!(
        table.outputs,
        ["CL", "CD", "Cm", "iterations", "trim(elevator)"]
    );
    assert_eq!(table.rows.len(), count);
    for r in &table.rows {
        // Every point trims (even at chord 0, a pointed section), and the
        // elevator holds Cm at zero.
        let v = r
            .result
            .as_ref()
            .unwrap_or_else(|e| panic!("{:?}: {e}", r.values));
        assert!(v[2].abs() < 1e-9, "{r:?}");
    }
    // The chord moves the geometry: at alpha 4, beta 0 each of the five
    // chords gives its own CL.
    let mut cl: Vec<u64> = table
        .rows
        .iter()
        .filter(|r| r.values[0] == 4.0 && r.values[1] == 0.0)
        .map(|r| r.result.as_ref().unwrap()[0].to_bits())
        .collect();
    cl.sort_unstable();
    cl.dedup();
    assert_eq!(cl.len(), 5);
    let _ = std::fs::remove_dir_all(&dir);
}
