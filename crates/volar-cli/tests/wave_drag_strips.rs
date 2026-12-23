//! T1358: with `--wave-drag`, each strip's viscous drag in `volar solve
//! --json`'s strips (the FS listing's cdv) rises by Lock's wave drag at
//! that strip's lift coefficient, and the strips below their critical
//! Mach are unchanged (test.avl with test.polars at Mach 0.7 with the
//! Karman-Tsien rule, at a fixed state: alpha 4, elevator 11).
//!
//! The polar lookups take each strip's `cl` (AVL's `CL_LSTRP`, its lift,
//! unchanged by the drag); the change is checked against `WaveDrag::at`
//! there to 1e-12, and CDvis's change against the strips'
//! changes weighted with their areas over Sref to 1e-12.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_aero::compress::KAPPA_CONVENTIONAL;
use volar_aero::polar::WaveDrag;
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, workspace_root};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-wave-strips-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(
            workspace_root().join("tests/data/polars").join(f),
            dir.join(f),
        )
        .unwrap();
    }
    dir
}

fn json(dir: &Path, args: &[&str]) -> serde_json::Value {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{args:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

/// Every strip of the first case, in number order.
fn strips(v: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    for s in v["cases"][0]["surfaces"].as_array().unwrap() {
        out.extend(s["strips"].as_array().unwrap().iter().cloned());
    }
    out
}

#[test]
fn strip_cdv_rises_by_the_law() {
    let dir = folder("law");
    let base = [
        "solve",
        "test.avl",
        "--polars",
        "test.polars",
        "--karman-tsien",
        "--mach",
        "0.7",
        "--alpha",
        "4",
        "--control",
        "elevator=11",
        "--json",
    ];
    let plain = json(&dir, &base);
    let waved = json(&dir, &[&base[..], &["--wave-drag", "0.87"]].concat());
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let w = WaveDrag::new(&file, &mesh, &dir, KAPPA_CONVENTIONAL).unwrap();
    let (a, b) = (strips(&plain), strips(&waved));
    assert_eq!(a.len(), mesh.strips.len());
    let sref = plain["cases"][0]["reference"]["Sref"].as_f64().unwrap();
    let (mut past, mut below, mut sum) = (0, 0, 0.0);
    for (j, (x, y)) in a.iter().zip(&b).enumerate() {
        assert_eq!(x["number"].as_u64().unwrap() as usize, j + 1);
        // The circulation is the same: the strip's lift is unchanged to
        // round-off (its normal force, `cl_norm`, holds the drag's part).
        let (c0, c1) = (x["cl"].as_f64().unwrap(), y["cl"].as_f64().unwrap());
        assert!(
            (c1 - c0).abs() <= 1e-14 * c0.abs().max(1.0),
            "strip {}",
            j + 1
        );
        let cl = x["cl"].as_f64().unwrap();
        let rise = y["cdv"].as_f64().unwrap() - x["cdv"].as_f64().unwrap();
        let (law, _) = w.at(j, cl, 0.7);
        assert!((rise - law).abs() <= 1e-12, "strip {}: {rise} {law}", j + 1);
        if law > 0.0 {
            past += 1;
        } else {
            assert_eq!(x["cdv"], y["cdv"], "strip {}", j + 1);
            below += 1;
        }
        sum += rise * x["area"].as_f64().unwrap() / sref;
    }
    assert!(past > 0 && below > 0, "{past} {below}");
    let cdvis = |v: &serde_json::Value| v["cases"][0]["totals"]["CDvis"].as_f64().unwrap();
    let change = cdvis(&waved) - cdvis(&plain);
    assert!((change - sum).abs() <= 1e-12, "{change} {sum}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// T1363: with `--wave-drag 0.95` the strips a solve names past Korn's
/// critical Mach (its JSON `critical_mach_strips` and the stderr line) are
/// exactly the strips whose cdv the rule raised; without `--wave-drag`
/// they are the conventional kappa's, a larger set.
#[test]
fn named_strips_are_the_raised_ones() {
    let dir = folder("named");
    let base = [
        "solve",
        "test.avl",
        "--polars",
        "test.polars",
        "--karman-tsien",
        "--mach",
        "0.7",
        "--alpha",
        "4",
        "--control",
        "elevator=11",
        "--json",
    ];
    let wave = [&base[..], &["--wave-drag", "0.95"]].concat();
    let plain = json(&dir, &base);
    let waved = json(&dir, &wave);
    let raised: Vec<u64> = strips(&plain)
        .iter()
        .zip(strips(&waved))
        .filter(|(x, y)| y["cdv"].as_f64().unwrap() > x["cdv"].as_f64().unwrap())
        .map(|(x, _)| x["number"].as_u64().unwrap())
        .collect();
    let named = |v: &serde_json::Value| -> Vec<u64> {
        v["cases"][0]["critical_mach_strips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap())
            .collect()
    };
    assert!(!raised.is_empty());
    assert_eq!(named(&waved), raised);
    let conventional = named(&plain);
    assert!(conventional.len() > raised.len(), "{conventional:?}");
    assert!(raised.iter().all(|j| conventional.contains(j)));
    // The stderr line names the same strips.
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(&dir)
        .args(&wave[..wave.len()])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    let line = err
        .lines()
        .find(|l| l.contains("passes Korn's critical Mach"))
        .unwrap();
    let list = line
        .split(" on ")
        .last()
        .unwrap()
        .split(" (")
        .next()
        .unwrap();
    let mut listed = Vec::new();
    for part in list
        .trim_start_matches("strips ")
        .trim_start_matches("strip ")
        .split(", ")
    {
        match part.split_once('-') {
            Some((a, b)) => listed.extend(a.parse::<u64>().unwrap()..=b.parse::<u64>().unwrap()),
            None => listed.push(part.parse::<u64>().unwrap()),
        }
    }
    assert_eq!(listed, raised, "{line}");
    std::fs::remove_dir_all(dir).unwrap();
}
