//! T2678: `volar grid --critical-mach` counts the strips past their
//! critical Mach number at every state of a sweep.
//!
//! - b737 over Mach 0.6 to 0.8 and two angles: each row's count, in the
//!   CSV and the JSON, is the one `volar solve --critical-mach` gives at
//!   the row's state, set directly, and the JSON's lists are its lists;
//! - the count grows with the Mach number and shrinks with `--kappa 0.95`;
//! - `--fast` gives the same table's counts, and every other column is as
//!   without the option, byte for byte;
//! - with `--polars --karman-tsien` the lists are as without it;
//! - a state that can't be solved (Mach 1.2) has an empty count;
//! - `--states` reads the table back, and `--parquet` holds the column.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::{runs_dir, workspace_root};

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-past-mcr-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        if name == "test.avl" || name.starts_with("b737") || name.ends_with(".dat") {
            std::fs::copy(&p, d.join(name)).unwrap();
        }
    }
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

/// Standard output of `volar ARGS`, whose exit code must be `code`.
fn volar(dir: &Path, args: &[&str], code: i32) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(code), "{args:?}: {err}");
    String::from_utf8(out.stdout).unwrap()
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The `past_mcr` cells of a table, which must be the column before
/// `error`, and the table without that column.
fn counts(csv: &str) -> (Vec<String>, String) {
    let mut cells = Vec::new();
    let mut rest = String::new();
    for (k, line) in csv.lines().enumerate() {
        let mut f: Vec<&str> = line.split(',').collect();
        let cell = f.remove(f.len() - 2);
        if k == 0 {
            assert_eq!((cell, f[f.len() - 1]), ("past_mcr", "error"));
        } else {
            cells.push(cell.to_string());
        }
        rest += &(f.join(",") + "\n");
    }
    (cells, rest)
}

const B737: [&str; 7] = [
    "grid",
    "b737.avl",
    "-q",
    "--vary",
    "alpha=0:3:2",
    "--vary",
    "mach=0.6:0.8:3",
];

#[test]
fn counts_are_solves_at_each_state() {
    let d = scratch("solve");
    let mut totals = Vec::new();
    for extra in [&[][..], &["--kappa", "0.95"]] {
        let args = [&B737[..], &["--critical-mach"], extra].concat();
        let csv = volar(&d, &args, 0);
        let (cells, rest) = counts(&csv);
        assert_eq!(rest, volar(&d, &B737, 0));
        let v = json(&volar(&d, &[&args[..], &["--json"]].concat(), 0));
        assert_eq!(v["kappa"], if extra.is_empty() { 0.87 } else { 0.95 });
        let controls = v["controls"].as_array().unwrap();
        let rows = v["rows"].as_array().unwrap();
        assert_eq!((cells.len(), rows.len()), (6, 6));
        let mut table = Vec::new();
        for (cell, row) in cells.iter().zip(rows) {
            // The state, set directly.
            let deg = |k: &str| row[k].as_f64().unwrap().to_degrees();
            let mut solve: Vec<String> = [
                "solve",
                "b737.avl",
                "-q",
                "--json",
                "--critical-mach",
                &format!("--alpha={}", deg("alpha")),
                &format!("--beta={}", deg("beta")),
                &format!("--mach={}", row["mach"]),
            ]
            .map(ToString::to_string)
            .to_vec();
            for (name, x) in controls.iter().zip(row["delcon"].as_array().unwrap()) {
                solve.push(format!("--control={}={x}", name.as_str().unwrap()));
            }
            solve.extend(extra.iter().map(ToString::to_string));
            let solve: Vec<&str> = solve.iter().map(String::as_str).collect();
            let one = json(&volar(&d, &solve, 0));
            let case = &one["cases"][0];
            for key in ["critical_mach_strips", "near_critical_strips"] {
                assert_eq!(row[key], case[key], "{key} at {}", row["mach"]);
            }
            let n = case["critical_mach_strips"].as_array().unwrap().len();
            assert_eq!(cell, &n.to_string());
            assert_eq!(row["past_mcr"], n);
            table.push(n);
        }
        println!("{extra:?}: {table:?}");
        for m in table.chunks(3) {
            assert!(m[0] <= m[1] && m[1] < m[2], "{table:?}");
        }
        totals.push(table);
    }
    let sum = |k: usize| totals[k].iter().sum::<usize>();
    assert!(totals[0].iter().zip(&totals[1]).all(|(a, b)| a >= b));
    assert!(sum(1) < sum(0));
    // --fast counts the same strips.
    let fast = volar(&d, &[&B737[..], &["--critical-mach", "--fast"]].concat(), 0);
    let want: Vec<String> = totals[0].iter().map(ToString::to_string).collect();
    assert_eq!(counts(&fast).0, want);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn other_outputs_and_a_failed_state() {
    let d = scratch("more");
    let args = [
        "grid",
        "b737.avl",
        "-q",
        "--vary",
        "mach=0.7:1.2:2",
        "--critical-mach",
        "--derivatives",
        "--printed-moments",
    ];
    // Mach 1.2 can't be solved: its count is empty, null in JSON.
    let csv = volar(&d, &args, 1);
    let (cells, _) = counts(&csv);
    assert_eq!(cells[1], "");
    let n: usize = cells[0].parse().unwrap();
    assert!(n > 0);
    let v = json(&volar(&d, &[&args[..], &["--json"]].concat(), 1));
    assert_eq!(v["rows"][0]["past_mcr"], n);
    assert_eq!(v["rows"][1]["past_mcr"], Value::Null);
    assert_eq!(v["rows"][1]["critical_mach_strips"], serde_json::json!([]));
    // Its table read back with --states: the same states, so the same counts.
    let table = volar(&d, &[&B737[..], &["--critical-mach"]].concat(), 0);
    std::fs::write(d.join("table.csv"), &table).unwrap();
    let again = [
        "grid",
        "b737.avl",
        "-q",
        "--states",
        "table.csv",
        "--critical-mach",
    ];
    let parquet = [&again[..], &["--parquet", "t.parquet"]].concat();
    let again = volar(&d, &parquet, 0);
    assert_eq!(counts(&again).0, counts(&table).0);
    let bytes = std::fs::read(d.join("t.parquet")).unwrap();
    assert!(bytes.windows(8).any(|w| w == b"past_mcr"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn with_section_polars() {
    let d = scratch("polars");
    let base = [
        "grid",
        "test.avl",
        "-q",
        "--json",
        "--vary",
        "mach=0.3:0.8:6",
        "--polars",
        "test.polars",
        "--karman-tsien",
    ];
    let plain = json(&volar(&d, &base, 0));
    let mut with = json(&volar(&d, &[&base[..], &["--critical-mach"]].concat(), 0));
    assert_eq!(with["kappa"], 0.87);
    with.as_object_mut().unwrap().remove("kappa");
    let mut most = 0;
    for row in with["rows"].as_array_mut().unwrap() {
        let row = row.as_object_mut().unwrap();
        let n = row.remove("past_mcr").unwrap().as_u64().unwrap();
        let named = row["critical_mach_strips"].as_array().unwrap().len();
        assert_eq!(n as usize, named);
        most = most.max(named);
    }
    assert!(most > 0);
    assert_eq!(with, plain);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn kappa_needs_a_critical_mach_option() {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .args(["grid", "x.avl", "--vary", "mach=0:1:2", "--kappa", "0.9"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("--karman-tsien") && err.contains("--critical-mach"),
        "{err}"
    );
}
