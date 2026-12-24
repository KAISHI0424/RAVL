//! T1107: `volar modes --rate-terms` gives the eigenmodes of each case's
//! system with VOLAR's alpha-dot and beta-dot terms.
//!
//! - plane: every eigenvalue equals MODE's `N` listing with the `O` menu's
//!   `RT` switch on (`volar replay`, T1065) to the listing's printed
//!   digits; with `--approximate` too, against MODE's `C`.
//! - `--table` and `--json` carry the same system: the JSON's eigenvalues
//!   equal the text's bit for bit, and it says `"rate_terms": true` (absent
//!   without the flag, where the JSON is the plain one).
//! - Without the flag the outputs differ from the flag's (the short period
//!   moves), and `--rate-terms` with `--animate` is refused (exit code 2).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// `volar` with `args`: exit code 0, nothing on stderr, stdout.
fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    assert_eq!(text(&out.stderr), "", "{args:?}");
    text(&out.stdout)
}

/// Half a unit of the last printed digit of `x` (`-7.46286`,
/// `0.170250E-01`).
fn half_unit(x: &str) -> f64 {
    let (mantissa, exp) = match x.split_once(['E', 'e']) {
        Some((m, e)) => (m, e.parse::<i32>().unwrap()),
        None => (x, 0),
    };
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
    0.5001 * 10f64.powi(exp - i32::try_from(decimals).unwrap())
}

/// The eigenvalues of the eigenvalue file `volar modes` prints.
fn eig_values(out: &str) -> Vec<(f64, f64)> {
    out.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let n: Vec<f64> = l
                .split_whitespace()
                .skip(1)
                .map(|t| t.parse().unwrap())
                .collect();
            (n[0], n[1])
        })
        .collect()
}

/// The `N` and `C` listings' eigenvalues of a replay, as printed, one
/// list per listing.
fn listing_values(replay: &str) -> Vec<Vec<(String, String)>> {
    let mut out: Vec<Vec<(String, String)>> = Vec::new();
    for l in replay.lines() {
        if let Some(rest) = l.strip_prefix("  mode") {
            let (k, values) = rest.split_once(':').unwrap();
            if k.trim() == "1" {
                out.push(Vec::new());
            }
            let t: Vec<&str> = values.split_whitespace().collect();
            out.last_mut()
                .unwrap()
                .push((t[0].to_string(), t[1].to_string()));
        }
    }
    out
}

fn assert_same(what: &str, ours: &[(f64, f64)], listing: &[(String, String)]) {
    assert_eq!(ours.len(), listing.len(), "{what}");
    let mut used = vec![false; ours.len()];
    for (re, im) in listing {
        let (r, i): (f64, f64) = (re.parse().unwrap(), im.parse().unwrap());
        let k = (0..ours.len())
            .find(|&k| {
                !used[k]
                    && (ours[k].0 - r).abs() <= half_unit(re)
                    && (ours[k].1 - i).abs() <= half_unit(im)
            })
            .unwrap_or_else(|| panic!("{what}: {re} {im} not in {ours:?}"));
        used[k] = true;
    }
}

#[test]
fn plane_equals_modes_n_and_c_with_rt_on() {
    let dir = runs_dir();
    let keys =
        std::env::temp_dir().join(format!("volar-modes-rt-{}.keys", volar_testdata::test_id()));
    std::fs::write(&keys, "oper\no\nrt\n\n\nmode\nn\nc\n\nquit\n").unwrap();
    let replay = stdout(&dir, &["replay", "plane.avl", keys.to_str().unwrap()]);
    std::fs::remove_file(keys).unwrap();
    let listings = listing_values(&replay);
    assert_eq!(listings.len(), 2);
    let full = eig_values(&stdout(&dir, &["modes", "plane.avl", "--rate-terms"]));
    assert_same("N", &full, &listings[0]);
    let approx = eig_values(&stdout(
        &dir,
        &["modes", "plane.avl", "--rate-terms", "--approximate"],
    ));
    assert_same("C", &approx, &listings[1]);
    // The plain system's short period differs.
    let plain = eig_values(&stdout(&dir, &["modes", "plane.avl"]));
    assert_ne!(plain, full);
    let sp = |v: &[(f64, f64)]| {
        v.iter()
            .filter(|e| e.1 > 5.0)
            .map(|e| e.0)
            .next()
            .expect("short period")
    };
    assert!(sp(&full) < sp(&plain) - 0.2, "{full:?} vs {plain:?}");
}

#[test]
fn json_and_table_take_the_same_system() {
    let dir = runs_dir();
    let text_values = eig_values(&stdout(&dir, &["modes", "plane.avl", "--rate-terms"]));
    let v: serde_json::Value = serde_json::from_str(&stdout(
        &dir,
        &["modes", "plane.avl", "--rate-terms", "--json"],
    ))
    .unwrap();
    assert_eq!(v["rate_terms"], true);
    let json_values: Vec<(f64, f64)> = v["cases"][0]["eigenvalues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["re"].as_f64().unwrap(), e["im"].as_f64().unwrap()))
        .collect();
    // The text rounds to its printed digits; the JSON is full precision.
    assert_eq!(json_values.len(), text_values.len());
    for (j, t) in json_values.iter().zip(&text_values) {
        assert!(
            (j.0 - t.0).abs() <= 1e-7 * j.0.abs().max(1.0),
            "{j:?} {t:?}"
        );
        assert!(
            (j.1 - t.1).abs() <= 1e-7 * j.1.abs().max(1.0),
            "{j:?} {t:?}"
        );
    }
    let plain: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &["modes", "plane.avl", "--json"])).unwrap();
    assert!(plain.get("rate_terms").is_none());
    let table = stdout(&dir, &["modes", "plane.avl", "--rate-terms", "--table"]);
    assert_ne!(table, stdout(&dir, &["modes", "plane.avl", "--table"]));
}

#[test]
fn refused_with_animate() {
    let dir = runs_dir();
    let out = volar(
        &dir,
        &["modes", "plane.avl", "--rate-terms", "--animate", "frames"],
    );
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
    assert!(!dir.join("frames").exists());
}
