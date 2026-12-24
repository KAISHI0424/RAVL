//! T2775: the ground-height sweep of `docs/ground-effect.md`: `Zsym` as a
//! sweep path gives AVL's recorded forces of bd at two heights (T1597), and
//! is refused on a model without a ground plane.

use std::path::Path;
use std::process::{Command, Output};

use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_volar"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

/// The page's TOML block.
fn sweep_file() -> String {
    let page = std::fs::read_to_string(workspace_root().join("docs/ground-effect.md")).unwrap();
    let page = page.replace("\r\n", "\n");
    let blocks: Vec<&str> = page.split("```toml\n").skip(1).collect();
    assert_eq!(blocks.len(), 1);
    blocks[0].split("```").next().unwrap().to_string()
}

/// A number of AVL's `mrf-ft.txt` (every digit) by the names on its line.
fn avl_value(folder: &str, names: &str, k: usize) -> f64 {
    let path = workspace_root().join(format!("tests/data/ground-effect/{folder}/mrf-ft.txt"));
    let text = std::fs::read_to_string(path).unwrap();
    let line = text
        .lines()
        .find(|l| l.trim_end().ends_with(names))
        .unwrap();
    line.split_whitespace().nth(k).unwrap().parse().unwrap()
}

#[test]
fn heights_equal_avls() {
    let dir =
        std::env::temp_dir().join(format!("volar-ground-sweep-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let path = e.unwrap().path();
        if path.extension().is_some_and(|x| x == "dat") {
            std::fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
        }
    }
    let model = workspace_root().join("tests/data/ground-effect/bd-z15/bd-z15.avl");
    std::fs::copy(model, dir.join("bd-z15.avl")).unwrap();
    std::fs::write(dir.join("ground.toml"), sweep_file()).unwrap();
    let out = volar(&dir, &["sweep", "ground.toml", "--no-summary"]);
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{err}");
    let csv = String::from_utf8(out.stdout).unwrap();
    let rows: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(rows[0], ["alpha", "Zsym", "CL", "CD", "Cm", "error"]);
    assert_eq!(rows.len(), 3);
    for (row, (folder, zsym)) in rows[1..].iter().zip([("bd-z15", "-15"), ("bd-z30", "-30")]) {
        assert_eq!((row[0], row[1], row[5]), ("4", zsym, ""));
        for (column, names, k) in [
            (2, "| CLtot", 0),
            (3, "| CDtot", 0),
            (4, "| CYtot, Cmtot", 1),
        ] {
            let (got, avl) = (
                row[column].parse::<f64>().unwrap(),
                avl_value(folder, names, k),
            );
            assert!(
                (got - avl).abs() < 1e-10 * avl.abs(),
                "{folder} {names}: {got} {avl}"
            );
        }
    }

    // bd itself has no ground plane.
    let text = std::fs::read_to_string(runs_dir().join("bd.avl")).unwrap();
    std::fs::write(dir.join("bd-z15.avl"), text).unwrap();
    let out = volar(&dir, &["sweep", "ground.toml", "--no-summary"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "volar sweep: line 8: `Zsym`: the file has no ground plane (its iZsym is 0)\n"
    );
    let _ = std::fs::remove_dir_all(dir);
}
