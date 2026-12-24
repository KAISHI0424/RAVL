//! T2680: the `past_mcr` column of a sweep file, how many strips are past
//! their critical Mach number at each point.
//!
//! - a NACA 0012 wing swept from 0 to 35 degrees at Mach 0.74 and 0.7: each
//!   row's count is `volar grid --critical-mach`'s for that geometry, CL too
//!   (1e-12), the count falls as the sweep grows and with `kappa = 0.95`;
//! - it stands after the `trim(...)` columns and before the mode columns,
//!   and leaves every other column of a trimmed sweep as it was, byte for
//!   byte;
//! - a point that can't be solved has an empty count;
//! - `--dry-run`, `--summary` and `--rerun-failed` read such a file.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_testdata::runs_dir;

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-sweep-mcr-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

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

/// A table's column by name.
fn column(csv: &str, name: &str) -> Vec<String> {
    let mut lines = csv.lines();
    let k = lines
        .next()
        .unwrap()
        .split(',')
        .position(|c| c == name)
        .unwrap_or_else(|| panic!("{name}"));
    lines
        .map(|l| l.split(',').nth(k).unwrap().to_string())
        .collect()
}

/// A wing of half span 5 and chord 1 at Mach `mach`, its tip leading edge
/// at `xle`.
fn wing(mach: f64, xle: f64) -> String {
    format!(
        "Swept wing\n{mach}\n0 0 0\n10 1 10\n0.25 0 0\n\
         SURFACE\nWING\n6 1.0 20 1.0\nYDUPLICATE\n0\n\
         SECTION\n0 0 0 1 0\nNACA\n0012\n\
         SECTION\n{xle} 5 0 1 0\nNACA\n0012\n"
    )
}

#[test]
fn a_sweep_over_wing_sweep_equals_the_grids() {
    let d = scratch("wing");
    let xles: Vec<f64> = [0.0f64, 10.0, 20.0, 30.0, 35.0]
        .iter()
        .map(|a| 5.0 * a.to_radians().tan())
        .collect();
    let list: Vec<String> = xles.iter().map(f64::to_string).collect();
    let mut totals = Vec::new();
    for (mach, kappa) in [(0.74, None), (0.7, None), (0.7, Some("0.95"))] {
        std::fs::write(d.join("w.avl"), wing(mach, 0.0)).unwrap();
        let key = kappa.map_or(String::new(), |k| format!("kappa = {k}\n"));
        std::fs::write(
            d.join("s.toml"),
            format!(
                "[sweep]\nmodel = \"w.avl\"\nsampling = \"factorial\"\n\n[[parameter]]\n\
                 path = \"WING.section2.xle\"\nvalues = [{}]\n\n[[parameter]]\npath = \"alpha\"\n\
                 values = [1.0, 4.0]\n\n[output]\ncolumns = [\"CL\", \"past_mcr\"]\n{key}",
                list.join(", ")
            ),
        )
        .unwrap();
        let csv = volar(&d, &["sweep", "s.toml"], 0);
        assert_eq!(
            csv.lines().next().unwrap(),
            "WING.section2.xle,alpha,CL,iterations,past_mcr,error"
        );
        let (cl, past) = (column(&csv, "CL"), column(&csv, "past_mcr"));
        assert_eq!(past.len(), 2 * xles.len());
        for (k, &xle) in xles.iter().enumerate() {
            let file = format!("w{k}.avl");
            std::fs::write(d.join(&file), wing(mach, xle)).unwrap();
            let mut args = vec!["grid", &file, "-q", "--vary", "alpha=1:4:2"];
            args.push("--critical-mach");
            if let Some(k) = kappa {
                args.extend(["--kappa", k]);
            }
            let grid = volar(&d, &args, 0);
            assert_eq!(past[2 * k..2 * k + 2], column(&grid, "past_mcr"), "{xle}");
            for (a, b) in cl[2 * k..2 * k + 2].iter().zip(column(&grid, "CL")) {
                let (a, b): (f64, f64) = (a.parse().unwrap(), b.parse().unwrap());
                assert!((a - b).abs() <= 1e-12 * b.abs(), "{xle}: {a} {b}");
            }
        }
        let n: Vec<usize> = past.iter().map(|p| p.parse().unwrap()).collect();
        for alpha in 0..2 {
            let row: Vec<usize> = n.iter().skip(alpha).step_by(2).copied().collect();
            assert!(row.is_sorted_by(|a, b| a >= b), "{mach} {kappa:?} {row:?}");
        }
        println!("Mach {mach}, kappa {kappa:?}: {n:?}");
        totals.push(n.iter().sum::<usize>());
    }
    assert!(totals[0] > totals[1] && totals[1] > totals[2], "{totals:?}");
    assert!(totals[1] > 0);
    let _ = std::fs::remove_dir_all(&d);
}

/// b737's run case trims alpha to a lift: the column comes after the trims,
/// before the modes, and changes nothing else.
#[test]
fn the_other_columns_stay_and_a_failed_point_is_empty() {
    let d = scratch("b737");
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        if name.starts_with("b737") || name.ends_with(".dat") {
            std::fs::copy(&p, d.join(name)).unwrap();
        }
    }
    let toml = |columns: &str| {
        format!(
            "[sweep]\nmodel = \"b737.avl\"\n\n[[parameter]]\npath = \"Mach\"\n\
             values = [0.6, 0.78, 1.2]\n\n[output]\ncolumns = [{columns}]\ncsv = \"out.csv\"\n"
        )
    };
    let file = |name: &str, columns: &str| std::fs::write(d.join(name), toml(columns)).unwrap();
    file("with.toml", "\"CL\", \"past_mcr\", \"roll.re\", \"CD\"");
    file("without.toml", "\"CL\", \"roll.re\", \"CD\"");
    let run = |name: &str| {
        let _ = volar(&d, &["sweep", name, "--output", "t.csv", "--force"], 0);
        std::fs::read_to_string(d.join("t.csv")).unwrap()
    };
    let (without, with) = (run("without.toml"), run("with.toml"));
    let head: Vec<&str> = with.lines().next().unwrap().split(',').collect();
    let at = head.iter().position(|c| *c == "past_mcr").unwrap();
    assert!(head[at - 1].starts_with("trim("), "{head:?}");
    assert_eq!(head[at + 1], "roll.re");
    let stripped: String = with
        .lines()
        .map(|l| {
            let mut cells: Vec<&str> = l.splitn(head.len(), ',').collect();
            cells.remove(at);
            cells.join(",") + "\n"
        })
        .collect();
    assert_eq!(stripped, without);
    let past = column(&with, "past_mcr");
    let n: Vec<usize> = past[..2].iter().map(|p| p.parse().unwrap()).collect();
    assert!(n[0] < n[1], "{n:?}");
    assert_eq!(past[2], "");
    assert!(with.lines().last().unwrap().contains("Mach"), "{with}");

    // The other modes of `volar sweep` read the file and its table.
    let _ = volar(&d, &["sweep", "with.toml", "--dry-run"], 0);
    let summary = volar(&d, &["sweep", "--summary", "t.csv"], 0);
    assert!(summary.contains("past_mcr"), "{summary}");
    std::fs::copy(d.join("t.csv"), d.join("out.csv")).unwrap();
    let _ = volar(
        &d,
        &["sweep", "with.toml", "--rerun-failed", "t.csv", "--force"],
        0,
    );
    let _ = std::fs::remove_dir_all(&d);
}
