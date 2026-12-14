//! T1364: Lock's wave drag on a swept sample. b737 (the wing's 7 sections
//! each with tests/data/polars' root.csv, side file
//! tests/data/polars-b737/b737.polars) at Mach 0.78 with the
//! Karman-Tsien rule, at a fixed state (alpha 2, elevator 0), with and
//! without `--wave-drag 0.95`:
//!
//! - each wing strip's cdv rises by `WaveDrag::at` of its cl (kappa 0.95,
//!   the strip's own thickness ratio and quarter-chord sweep) to 1e-12;
//!   every other strip (no section polar) keeps its cdv bit for bit;
//! - the strips that rose are the wing strips the solve names past Korn's
//!   critical Mach (JSON `critical_mach_strips`), and there are some on
//!   both wing halves;
//! - CDvis rises by the strips' rises weighted with their areas over Sref
//!   to 1e-12.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use ravl_aero::polar::WaveDrag;
use ravl_geom::mesh::Mesh;
use ravl_testdata::{runs_dir, workspace_root};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ravl-wave-b737-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["b737.avl", "b737.mass", "b737.run", "a1.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    std::fs::copy(
        workspace_root().join("tests/data/polars/root.csv"),
        dir.join("root.csv"),
    )
    .unwrap();
    std::fs::copy(
        workspace_root().join("tests/data/polars-b737/b737.polars"),
        dir.join("b737.polars"),
    )
    .unwrap();
    dir
}

fn json(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = Command::cargo_bin("ravl")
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
    serde_json::from_slice(&out.stdout).unwrap()
}

/// Every strip of the first case in number order, with its surface's name.
fn strips(v: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    let mut out = Vec::new();
    for s in v["cases"][0]["surfaces"].as_array().unwrap() {
        let name = s["name"].as_str().unwrap().to_string();
        for x in s["strips"].as_array().unwrap() {
            out.push((name.clone(), x.clone()));
        }
    }
    out
}

#[test]
fn b737_wing_rises_by_the_law() {
    let dir = folder("law");
    let base = [
        "solve",
        "b737.avl",
        "--polars",
        "b737.polars",
        "--karman-tsien",
        "--mach",
        "0.78",
        "--alpha",
        "2",
        "--control",
        "elevator=0",
        "--json",
    ];
    let plain = json(&dir, &base);
    let waved = json(&dir, &[&base[..], &["--wave-drag", "0.95"]].concat());
    let bytes = std::fs::read(dir.join("b737.avl")).unwrap();
    let file = ravl_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let w = WaveDrag::new(&file, &mesh, &dir, 0.95).unwrap();
    let (a, b) = (strips(&plain), strips(&waved));
    assert_eq!(a.len(), mesh.strips.len());
    let sref = plain["cases"][0]["reference"]["Sref"].as_f64().unwrap();
    let (mut raised, mut sum, mut wing) = (Vec::new(), 0.0, 0);
    for (j, ((name, x), (_, y))) in a.iter().zip(&b).enumerate() {
        assert_eq!(x["number"].as_u64().unwrap() as usize, j + 1);
        let rise = y["cdv"].as_f64().unwrap() - x["cdv"].as_f64().unwrap();
        if name.starts_with("Wing") {
            wing += 1;
            let cl = x["cl"].as_f64().unwrap();
            let (law, _) = w.at(j, cl, 0.78);
            assert!((rise - law).abs() <= 1e-12, "strip {}: {rise} {law}", j + 1);
            if law > 0.0 {
                raised.push(j as u64 + 1);
            }
        } else {
            assert_eq!(x["cdv"], y["cdv"], "strip {} ({name})", j + 1);
        }
        sum += rise * x["area"].as_f64().unwrap() / sref;
    }
    assert_eq!(wing, 52);
    assert!(raised.iter().any(|&j| j <= 26) && raised.iter().any(|&j| j > 26));
    assert!(raised.len() < wing, "{raised:?}");
    let named: Vec<u64> = waved["cases"][0]["critical_mach_strips"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap())
        .filter(|&j| j <= 52)
        .collect();
    assert_eq!(named, raised);
    let cdvis = |v: &serde_json::Value| v["cases"][0]["totals"]["CDvis"].as_f64().unwrap();
    let change = cdvis(&waved) - cdvis(&plain);
    assert!(change > 0.0);
    assert!((change - sum).abs() <= 1e-12, "{change} {sum}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// T1365: the numbers docs/cli-recipes.md quotes for the b737 drag-rise
/// recipe (`ravl grid --karman-tsien --vary mach=0.70:0.82:7`, with and
/// without `--wave-drag 0.95`): CD is the same bit for bit at Mach 0.70
/// and 0.72, rises by 9e-8 (to one digit) at 0.74, and by 0.00084 at 0.82,
/// 4 % of the CD without it; the rise grows with every step.
#[test]
fn recipe_numbers() {
    let dir = folder("recipe");
    let grid = |extra: &[&str]| -> Vec<f64> {
        let base = [
            "grid",
            "b737.avl",
            "--polars",
            "b737.polars",
            "--karman-tsien",
            "--vary",
            "mach=0.70:0.82:7",
            "-q",
        ];
        let out = Command::cargo_bin("ravl")
            .unwrap()
            .current_dir(&dir)
            .args([&base[..], extra].concat())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0));
        let text = String::from_utf8(out.stdout).unwrap();
        let mut lines = text.lines();
        let head: Vec<&str> = lines.next().unwrap().split(',').collect();
        let k = head.iter().position(|h| *h == "CD").unwrap();
        lines
            .map(|l| l.split(',').nth(k).unwrap().parse().unwrap())
            .collect()
    };
    let (plain, waved) = (grid(&[]), grid(&["--wave-drag", "0.95"]));
    assert_eq!(plain.len(), 7);
    let rise: Vec<f64> = waved.iter().zip(&plain).map(|(w, p)| w - p).collect();
    assert_eq!(waved[0].to_bits(), plain[0].to_bits());
    assert_eq!(waved[1].to_bits(), plain[1].to_bits());
    assert_eq!(format!("{:.0e}", rise[2]), "9e-8");
    assert!(rise[2] > 5e-8 && rise[2] < 1.5e-7, "{}", rise[2]);
    assert!(rise.windows(2).skip(1).all(|r| r[1] > r[0]), "{rise:?}");
    assert_eq!(format!("{:.5}", rise[6]), "0.00084");
    assert_eq!(format!("{:.0}", 100.0 * rise[6] / plain[6]), "4");
    std::fs::remove_dir_all(dir).unwrap();
}

/// T1369: the polar Mach grid (`--karman-tsien --wave-drag 0.95 --vary
/// mach=0.70:0.82:7`) written as a table and solved again through
/// `--states` with the same switches gives the same CSV byte for byte, and
/// each row solved alone (a one-row `--states` table) gives that row byte
/// for byte.
#[test]
fn polar_mach_grid_reads_back() {
    let dir = folder("states");
    let run = |extra: &[&str]| -> String {
        let base = [
            "grid",
            "b737.avl",
            "--polars",
            "b737.polars",
            "--karman-tsien",
            "--wave-drag",
            "0.95",
            "-q",
        ];
        let out = Command::cargo_bin("ravl")
            .unwrap()
            .current_dir(&dir)
            .args([&base[..], extra].concat())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0), "{extra:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let csv = run(&["--vary", "mach=0.70:0.82:7"]);
    assert!(csv.starts_with("alpha,beta,wx,wy,wz,mach,"));
    std::fs::write(dir.join("states.csv"), &csv).unwrap();
    assert_eq!(run(&["--states", "states.csv"]), csv);
    let mut lines = csv.lines();
    let head = lines.next().unwrap();
    let rows: Vec<&str> = lines.collect();
    assert_eq!(rows.len(), 7);
    for row in rows {
        let one = format!("{head}\n{row}\n");
        std::fs::write(dir.join("one.csv"), &one).unwrap();
        assert_eq!(run(&["--states", "one.csv"]), one);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
