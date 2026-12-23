//! T1360: `volar polars --critical-mach --wave-drag KAPPA` adds a column
//! `cdw` after `mcr`, each row's Lock wave drag.
//!
//! - test.avl with test.polars beside it at Mach 0.7, `--alpha 0,4`: the
//!   header ends `,mcr,cdw`; each cdw is `WaveDrag::at` of the row's cl
//!   and Mach number bit for bit, the row's cd less the cd without the
//!   rule to 1e-12, and some rows are past their critical Mach number;
//!   kappa 0.95 gives a smaller cdw on every row past it.
//! - At Mach 0.3 every cdw is exactly 0.
//! - `--json` holds each strip's `cdw` (the CSV's value, bit for bit);
//!   `--critical-mach` alone gives no `cdw` column or key (json_schema.rs
//!   checks the key against polars.schema.json).

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_aero::compress::{
    critical_mach, lock_wave_drag, quarter_chord_sweep, strip_thickness_ratios,
};
use volar_aero::polar::WaveDrag;
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, workspace_root};

fn folder(name: &str, mach: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-polars-cdw-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    for f in ["test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(
            workspace_root().join("tests/data/polars").join(f),
            dir.join(f),
        )
        .unwrap();
    }
    let run = std::fs::read_to_string(workspace_root().join("tests/data/polars/test.run")).unwrap();
    let old = " Mach      =   0.00000";
    assert!(run.contains(old));
    let run = run.replace(old, &format!(" Mach      =   {mach}"));
    std::fs::write(dir.join("test.run"), run).unwrap();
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

const BASE: [&str; 6] = [
    "polars",
    "test.avl",
    "--alpha",
    "0,4",
    "-q",
    "--critical-mach",
];

fn rows(csv: &str) -> Vec<Vec<f64>> {
    csv.lines()
        .skip(1)
        .map(|l| {
            // A strip without a section table has empty table_cd and
            // table_cm (read here as NaN; this test does not use them).
            l.split(',')
                .map(|x| {
                    if x.is_empty() {
                        f64::NAN
                    } else {
                        x.parse().unwrap()
                    }
                })
                .collect()
        })
        .collect()
}

#[test]
fn cdw_is_the_rule_at_each_row() {
    let dir = folder("csv", "0.70000");
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let plain = stdout(&dir, &BASE);
    let mut by_kappa = Vec::new();
    for kappa in ["0.87", "0.95"] {
        let with = stdout(&dir, &[&BASE[..], &["--wave-drag", kappa]].concat());
        assert_eq!(
            with.lines().next().unwrap(),
            format!("{},cdw", plain.lines().next().unwrap())
        );
        let w = WaveDrag::new(&file, &mesh, &dir, kappa.parse().unwrap()).unwrap();
        let (p, r) = (rows(&plain), rows(&with));
        assert_eq!(p.len(), r.len());
        assert!(p.len() > 2);
        let mut past = 0;
        for (a, b) in p.iter().zip(&r) {
            assert_eq!(b.len(), 11);
            let j = b[0] as usize - 1;
            let (want, _) = w.at(j, b[4], b[2]);
            assert_eq!(b[10].to_bits(), want.to_bits(), "{b:?}");
            assert!((b[5] - a[5] - b[10]).abs() <= 1e-12, "{a:?} {b:?}");
            if b[10] > 0.0 {
                past += 1;
            }
        }
        assert!(past > 0, "kappa {kappa}");
        by_kappa.push(r);
    }
    for (a, b) in by_kappa[0].iter().zip(&by_kappa[1]) {
        if a[10] > 0.0 {
            assert!(b[10] < a[10], "{a:?} {b:?}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn low_mach_has_no_wave_drag() {
    let dir = folder("low", "0.30000");
    let with = stdout(&dir, &[&BASE[..], &["--wave-drag", "0.87"]].concat());
    let r = rows(&with);
    assert!(!r.is_empty());
    for b in &r {
        assert_eq!(b[10].to_bits(), 0.0f64.to_bits(), "{b:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn json_strips_hold_cdw() {
    let dir = folder("json", "0.70000");
    let args = [&BASE[..], &["--wave-drag", "0.87"]].concat();
    let csv = stdout(&dir, &args);
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &[&args[..], &["--json"]].concat())).unwrap();
    let r = rows(&csv);
    let n = v["alphas"][0]["strips"].as_array().unwrap().len();
    assert_eq!(r.len(), 2 * n);
    for (k, row) in r.iter().enumerate() {
        let s = &v["alphas"][k % 2]["strips"][k / 2];
        assert_eq!(s["strip"].as_u64().unwrap() as usize, k / 2 + 1);
        assert_eq!(s["cdw"].as_f64().unwrap().to_bits(), row[10].to_bits());
    }
    let alone: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &[&BASE[..], &["--json"]].concat())).unwrap();
    assert!(alone["alphas"][0]["strips"][0].get("cdw").is_none());
    assert!(!stdout(&dir, &BASE).lines().next().unwrap().ends_with("cdw"));
    std::fs::remove_dir_all(dir).unwrap();
}

/// T1361: the numbers docs/cli-recipes.md quotes for the cdw recipe
/// (test.avl with test.polars, alpha 4, `--mach 0.7`): the rows with a
/// nonzero cdw are strips 1-24, 28 and 34, the last two below 1e-9, and
/// strip 1 has the largest, 0.0422; (T1429) the JSON's alpha share
/// 0.02954.
#[test]
fn recipe_numbers() {
    let dir = folder("recipe", "0.00000");
    let csv = stdout(
        &dir,
        &[
            "polars",
            "test.avl",
            "--alpha",
            "4",
            "--mach",
            "0.7",
            "--critical-mach",
            "--wave-drag",
            "0.87",
            "-q",
        ],
    );
    let r = rows(&csv);
    let past: Vec<usize> = r
        .iter()
        .filter(|b| b[10] > 0.0)
        .map(|b| b[0] as usize)
        .collect();
    let want: Vec<usize> = (1..=24).chain([28, 34]).collect();
    assert_eq!(past, want);
    for b in r.iter().filter(|b| b[0] == 28.0 || b[0] == 34.0) {
        assert!(b[10] < 1e-9 && b[10] > 5e-10, "{b:?}");
    }
    let top = r.iter().map(|b| b[10]).fold(0.0, f64::max);
    // Strip 1 and its mirror strip tie: bit for bit with glibc, to the
    // approved 1e-12 of the peak off it (macOS put the mirror 11 ulps
    // higher).
    match volar_testdata::exact_match_tol() {
        None => assert_eq!(top.to_bits(), r[0][10].to_bits()),
        Some(tol) => assert!((top - r[0][10]).abs() <= tol * top, "{top} {}", r[0][10]),
    }
    assert_eq!(r[0][0], 1.0);
    assert_eq!(format!("{top:.4}"), "0.0422");
    // T1429: the alpha's share in the JSON, as the recipe quotes it.
    let v: serde_json::Value = serde_json::from_str(&stdout(
        &dir,
        &[
            "polars",
            "test.avl",
            "--alpha",
            "4",
            "--mach",
            "0.7",
            "--wave-drag",
            "0.87",
            "--json",
            "-q",
        ],
    ))
    .unwrap();
    let cdw = v["alphas"][0]["cdw"].as_f64().unwrap();
    assert_eq!(format!("{cdw:.5}"), "0.02954");
    let page = std::fs::read_to_string(workspace_root().join("docs/cli-recipes.md"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(page.contains("the wave drag's share of CD at that state: 0.02954."));
    std::fs::remove_dir_all(dir).unwrap();
}

/// T1362: with `--wave-drag 0.95` the mcr column uses kappa 0.95 and each
/// cdw is `lock_wave_drag` of the row's own mcr, bit for bit; without the
/// switch mcr is the conventional kappa's (polars_critical_mach.rs).
#[test]
fn mcr_uses_the_wave_kappa() {
    let dir = folder("kappa", "0.70000");
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let t = strip_thickness_ratios(&file, &dir).unwrap();
    let plain = rows(&stdout(&dir, &BASE));
    let r = rows(&stdout(
        &dir,
        &[&BASE[..], &["--wave-drag", "0.95"]].concat(),
    ));
    let mut lower = 0;
    for (a, b) in plain.iter().zip(&r) {
        let j = b[0] as usize - 1;
        let l = quarter_chord_sweep(&mesh.strips[j]);
        let mcr = critical_mach(b[4], t[j], l, 0.95);
        assert_eq!(b[9].to_bits(), mcr.to_bits(), "{b:?}");
        assert_eq!(
            b[10].to_bits(),
            lock_wave_drag(b[2], mcr).to_bits(),
            "{b:?}"
        );
        let conventional = critical_mach(a[4], t[j], l, 0.87);
        assert_eq!(a[9].to_bits(), conventional.to_bits(), "{a:?}");
        if b[9] > a[9] {
            lower += 1;
        }
    }
    assert_eq!(lower, r.len());
    std::fs::remove_dir_all(dir).unwrap();
}

/// T1377: `volar polars --json --critical-mach` holds `kappa`, the factor
/// the mcr values use: 0.87 alone, 0.95 with `--wave-drag 0.95`; no key
/// without `--critical-mach`.
#[test]
fn json_names_the_kappa() {
    let dir = folder("kappa-json", "0.70000");
    let get = |extra: &[&str]| -> serde_json::Value {
        let base = ["polars", "test.avl", "--alpha", "0,4", "-q", "--json"];
        serde_json::from_str(&stdout(&dir, &[&base[..], extra].concat())).unwrap()
    };
    assert_eq!(get(&["--critical-mach"])["kappa"], serde_json::json!(0.87));
    assert_eq!(
        get(&["--critical-mach", "--wave-drag", "0.95"])["kappa"],
        serde_json::json!(0.95)
    );
    assert!(get(&[]).get("kappa").is_none());
    assert!(get(&["--wave-drag", "0.95"]).get("kappa").is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

/// T1378: `--kappa 0.95` sets the mcr column's factor without
/// `--wave-drag` (each mcr `critical_mach(.., 0.95)` bit for bit, JSON
/// `kappa` 0.95); with `--wave-drag` it is refused (exit 2, clap's
/// message), and without `--critical-mach` too.
#[test]
fn kappa_option() {
    let dir = folder("kappa-option", "0.70000");
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let t = strip_thickness_ratios(&file, &dir).unwrap();
    let r = rows(&stdout(&dir, &[&BASE[..], &["--kappa", "0.95"]].concat()));
    assert!(!r.is_empty());
    for b in &r {
        assert_eq!(b.len(), 10, "{b:?}");
        let j = b[0] as usize - 1;
        let want = critical_mach(b[4], t[j], quarter_chord_sweep(&mesh.strips[j]), 0.95);
        assert_eq!(b[9].to_bits(), want.to_bits(), "{b:?}");
    }
    let v: serde_json::Value = serde_json::from_str(&stdout(
        &dir,
        &[&BASE[..], &["--kappa", "0.95", "--json"]].concat(),
    ))
    .unwrap();
    assert_eq!(v["kappa"], serde_json::json!(0.95));
    let refused = |args: &[&str]| -> String {
        let out = Command::cargo_bin("volar")
            .unwrap()
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        String::from_utf8(out.stderr).unwrap()
    };
    let e = refused(&[&BASE[..], &["--kappa", "0.9", "--wave-drag", "0.95"]].concat());
    assert!(
        e.starts_with(
            "error: the argument '--kappa <KAPPA>' cannot be used with '--wave-drag <KAPPA>'"
        ),
        "{e}"
    );
    let e = refused(&[
        "polars", "test.avl", "--alpha", "0", "-q", "--kappa", "0.95",
    ]);
    assert!(e.contains("--critical-mach"), "{e}");
    std::fs::remove_dir_all(dir).unwrap();
}
