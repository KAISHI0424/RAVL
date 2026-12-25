//! T1368: `volar grid --vary mach` writes a `mach` column after `wz` (and
//! a `mach` key in each JSON row), and `--states` takes each row's Mach
//! number from a table that has it.
//!
//! - b737 with `--vary mach=0.70:0.82:7`: the column holds the 7 values
//!   (`0.7 + k 0.02`, as the grid steps them) bit for bit, in order, and
//!   the JSON rows' `mach` are the same bits;
//! - the table read back through `--states` gives the same CSV byte for
//!   byte (each state solved at its own Mach number);
//! - with `--vary alpha=0:4:3` the header has no `mach` column and the
//!   JSON rows no `mach` key, and its table read back through `--states`
//!   also gives the same CSV.
//! - `volar sweep --summary` reads the table (T2626): the best rows of a
//!   grid with failed states are those found by hand.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_testdata::runs_dir;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-grid-mach-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["b737.avl", "b737.mass", "b737.run", "a1.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    dir
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn mach_column_and_states_round_trip() {
    let dir = folder("mach");
    let base = ["grid", "b737.avl", "-q", "--vary", "mach=0.70:0.82:7"];
    let csv = stdout(&dir, &base);
    let mut lines = csv.lines();
    let head = lines.next().unwrap();
    assert!(head.starts_with("alpha,beta,wx,wy,wz,mach,d1,"), "{head}");
    let machs: Vec<f64> = lines
        .map(|l| l.split(',').nth(5).unwrap().parse().unwrap())
        .collect();
    assert_eq!(machs.len(), 7);
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &[&base[..], &["--json"]].concat())).unwrap();
    for (k, m) in machs.iter().enumerate() {
        let want = 0.7 + k as f64 * ((0.82 - 0.7) / 6.0);
        assert!((m - want).abs() <= 1e-15, "{k}: {m} {want}");
        assert_eq!(
            v["rows"][k]["mach"].as_f64().unwrap().to_bits(),
            m.to_bits()
        );
    }
    assert_eq!(machs[0], 0.7);
    assert_eq!(machs[6], 0.82);
    std::fs::write(dir.join("states.csv"), &csv).unwrap();
    let again = stdout(&dir, &["grid", "b737.avl", "-q", "--states", "states.csv"]);
    assert_eq!(again, csv);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn no_column_without_mach() {
    let dir = folder("alpha");
    let base = ["grid", "b737.avl", "-q", "--vary", "alpha=0:4:3"];
    let csv = stdout(&dir, &base);
    assert!(csv.starts_with("alpha,beta,wx,wy,wz,d1,"));
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &[&base[..], &["--json"]].concat())).unwrap();
    assert!(v["rows"][0].get("mach").is_none());
    std::fs::write(dir.join("states.csv"), &csv).unwrap();
    let again = stdout(&dir, &["grid", "b737.avl", "-q", "--states", "states.csv"]);
    assert_eq!(again, csv);
    std::fs::remove_dir_all(dir).unwrap();
}

/// T2626: `volar sweep --summary` on b737's grid of alpha, Mach and an
/// elevator, a third of whose states fail (Mach 1.1): the counts, the failed
/// lines and the rows `--best` picks are those found here from the CSV's
/// cells, line for line, for several columns with the least and the greatest
/// value, over the whole table and per angle or Mach number.
#[test]
fn the_sweeps_summary_reads_a_grids_table() {
    let dir = folder("best");
    let axes = [
        "--vary=alpha=-2:8:4",
        "--vary=mach=0.3:1.1:3",
        "--vary=elevator=-4:4:3",
    ];
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(&dir)
        .args(["grid", "b737.avl", "-q", "--derivatives", "--critical-mach"])
        .args(axes)
        .args(["-o", "g.csv"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "failed states");
    let csv = std::fs::read_to_string(dir.join("g.csv")).unwrap();
    let mut lines = csv.split_inclusive('\n');
    let head = lines.next().unwrap();
    let names: Vec<&str> = head.trim_end().split(',').collect();
    let at = |name: &str| names.iter().position(|n| *n == name).unwrap();
    let rows: Vec<&str> = lines.collect();
    assert_eq!(rows.len(), 36);
    let solved = |row: &str| row.trim_end().ends_with(',');
    let cell = |row: &str, k: usize| -> f64 { row.split(',').nth(k).unwrap().parse().unwrap() };
    let summary = |args: &[&str]| stdout(&dir, &[&["sweep", "--summary", "g.csv"], args].concat());

    let text = summary(&[]);
    assert!(
        text.starts_with("volar sweep: 36 points: 24 solved, 12 failed\n"),
        "{text}"
    );
    let failed: String = rows.iter().filter(|r| !solved(r)).copied().collect();
    assert_eq!(summary(&["--failed"]), format!("{head}{failed}"));

    let mut picked = std::collections::BTreeSet::new();
    for column in ["CL", "CD", "Cm", "e", "CLa", "Cma", "past_mcr"] {
        for greatest in [false, true] {
            for per in [None, Some("alpha"), Some("mach")] {
                // The groups in the order they first appear, each sorted by
                // the column; a stable sort keeps the first of equal rows.
                let mut groups: Vec<f64> = Vec::new();
                for row in &rows {
                    let g = per.map_or(0.0, |p| cell(row, at(p)));
                    if !groups.contains(&g) {
                        groups.push(g);
                    }
                }
                let mut want = head.to_string();
                for g in groups {
                    let mut own: Vec<&str> = rows
                        .iter()
                        .filter(|r| solved(r) && per.is_none_or(|p| cell(r, at(p)) == g))
                        .copied()
                        .collect();
                    own.sort_by(|a, b| {
                        let (a, b) = (cell(a, at(column)), cell(b, at(column)));
                        if greatest {
                            b.total_cmp(&a)
                        } else {
                            a.total_cmp(&b)
                        }
                    });
                    want += own.first().copied().unwrap_or("");
                }
                let mut args = vec!["--best", column];
                args.extend(greatest.then_some("--greatest"));
                args.extend(per.map(|p| ["--per", p]).into_iter().flatten());
                let got = summary(&args);
                assert_eq!(got, want, "{args:?}");
                picked.insert(got);
            }
        }
    }
    assert!(picked.len() > 20, "{} answers", picked.len());

    // A table of another command is refused by its header.
    std::fs::write(dir.join("strips.csv"), "strip,cl,cd\n1,0.5,0.01\n").unwrap();
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(&dir)
        .args(["sweep", "--summary", "strips.csv", "--best", "cd"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"");
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "volar sweep: strips.csv: line 1: the header's last column is not 'error'\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
