//! T1348: `ravl polars --critical-mach` adds a last column `mcr`, each
//! row's Korn critical Mach number.
//!
//! - test.avl with test.polars beside it, `--alpha 0,4`: the CSV is the
//!   plain sweep's with `,mcr` on the header and every row, and each mcr
//!   is `critical_mach` of the row's cl, the strip's
//!   `strip_thickness_ratios` value and `quarter_chord_sweep`, conventional
//!   kappa, bit for bit.
//! - `--json --critical-mach` holds each strip's `mcr` (the CSV's value,
//!   bit for bit); without the switch the strips have no `mcr`
//!   (json_schema.rs checks it against polars.schema.json).

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use ravl_aero::compress::{
    KAPPA_CONVENTIONAL, critical_mach, quarter_chord_sweep, strip_thickness_ratios,
};
use ravl_geom::mesh::Mesh;
use ravl_testdata::{runs_dir, workspace_root};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ravl-polars-mcr-{name}-{}", std::process::id()));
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

fn stdout(dir: &Path, args: &[&str]) -> String {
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
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn every_row_has_its_critical_mach() {
    let dir = folder("csv");
    let base = ["polars", "test.avl", "--alpha", "0,4", "-q"];
    let plain = stdout(&dir, &base);
    let with = stdout(&dir, &[&base[..], &["--critical-mach"]].concat());
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = ravl_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let t = strip_thickness_ratios(&file, &dir).unwrap();
    let (p, w): (Vec<&str>, Vec<&str>) = (plain.lines().collect(), with.lines().collect());
    assert_eq!(p.len(), w.len());
    assert!(p.len() > 2);
    assert_eq!(w[0], format!("{},mcr", p[0]));
    for (a, b) in p.iter().zip(&w).skip(1) {
        let (row, mcr) = b.rsplit_once(',').unwrap();
        assert_eq!(row, *a);
        let f: Vec<&str> = a.split(',').collect();
        let j = f[0].parse::<usize>().unwrap() - 1;
        let cl: f64 = f[4].parse().unwrap();
        let want = critical_mach(
            cl,
            t[j],
            quarter_chord_sweep(&mesh.strips[j]),
            KAPPA_CONVENTIONAL,
        );
        assert_eq!(mcr.parse::<f64>().unwrap().to_bits(), want.to_bits(), "{b}");
        assert!(want > 0.3 && want < 0.87, "{b}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn json_strips_hold_mcr() {
    let dir = folder("json");
    let base = ["polars", "test.avl", "--alpha", "0,4", "-q"];
    let csv = stdout(&dir, &[&base[..], &["--critical-mach"]].concat());
    let v: serde_json::Value = serde_json::from_str(&stdout(
        &dir,
        &[&base[..], &["--critical-mach", "--json"]].concat(),
    ))
    .unwrap();
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    let n = v["alphas"][0]["strips"].as_array().unwrap().len();
    for (k, row) in rows.iter().enumerate() {
        let mcr: f64 = row.rsplit(',').next().unwrap().parse().unwrap();
        let s = &v["alphas"][k % 2]["strips"][k / 2];
        assert_eq!(s["strip"].as_u64().unwrap() as usize, k / 2 + 1);
        assert_eq!(s["mcr"].as_f64().unwrap().to_bits(), mcr.to_bits(), "{row}");
    }
    assert_eq!(rows.len(), 2 * n);
    let plain: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &[&base[..], &["--json"]].concat())).unwrap();
    assert!(plain["alphas"][0]["strips"][0].get("mcr").is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
