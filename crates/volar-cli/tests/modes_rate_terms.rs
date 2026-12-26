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
//! - T2753: what the terms moved, under the table and in the JSON, is the
//!   difference to a run without them, for every case of plane, supra and
//!   bd; docs/dynamics.md shows plane's.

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

/// T2753: the modes of a table's text by its cases: each row's words, the
/// name in one.
fn table_rows(out: &str) -> Vec<Vec<Vec<String>>> {
    let mut cases = Vec::new();
    for l in out.lines() {
        if l.starts_with(" Run case") {
            cases.push(Vec::new());
        } else if let Some(case) = cases.last_mut().filter(|_| l.starts_with("   ")) {
            let (name, rest) = l[3..].split_at(13);
            let mut row = vec![name.trim().to_string()];
            row.extend(rest.split_whitespace().map(str::to_string));
            Vec::push(case, row);
        }
    }
    cases
}

/// T2753: before and after are the two runs' own numbers.
#[test]
fn what_the_terms_moved_is_the_two_runs_difference() {
    let dir = runs_dir();
    let (mut seen, mut overdamped, mut unmatched) = (0, 0, 0);
    for (sample, more) in [
        ("plane.avl", &[][..]),
        ("supra.avl", &[]),
        ("bd.avl", &[]),
        ("bd.avl", &["--approximate"]),
        ("plane.avl", &["--lag", "along"]),
        ("supra.avl", &["--apparent-about-cg"]),
    ] {
        let run = |form: &str, rate_terms: bool| {
            let mut args = vec!["modes", sample, form];
            let of_terms = more.contains(&"--lag");
            args.extend(more.iter().filter(|_| rate_terms || !of_terms));
            if rate_terms {
                args.push("--rate-terms");
            }
            stdout(&dir, &args)
        };
        let (with, plain) = (run("--table", true), run("--table", false));
        assert!(!plain.contains("rate terms"), "{sample}");
        let (with, plain) = (table_rows(&with), table_rows(&plain));
        assert_eq!(with.len(), plain.len());
        for (with, plain) in with.iter().zip(&plain) {
            let head = with.iter().position(|r| r[0] == "rate terms").unwrap();
            // One row a mode, or a pair: that of the positive frequency.
            let modes = |rows: &[Vec<String>]| -> Vec<Vec<String>> {
                rows[1..]
                    .iter()
                    .filter(|r| r.len() == 8 && !r[2].starts_with('-'))
                    .cloned()
                    .collect()
            };
            let (after, before) = (modes(&with[..head]), modes(plain));
            let moved = &with[head + 1..head + 1 + after.len()];
            for (row, a) in moved.iter().zip(&after) {
                let at = format!("{sample} {more:?}: {row:?}");
                // A name that more modes have with the terms (bd's banked
                // turns couple the motions): nothing to set beside it.
                if row[1] == "-" {
                    let count = |rows: &[Vec<String>]| {
                        rows.iter().filter(|r| r.len() == 8 && r[0] == a[0]).count()
                    };
                    assert!(count(plain) < count(&with[..head]), "{at}");
                    let want = [&a[0], "-", &a[1], "-"];
                    assert_eq!(row[..4], want, "{at}");
                    unmatched += 1;
                    continue;
                }
                let kind = |b: &&Vec<String>| b[0] == a[0] && (b[5] == "-") == (a[5] == "-");
                let named = |b: &&Vec<String>| b[0] == a[0];
                // Supra's short period stops oscillating in some cases.
                let b = before.iter().find(kind).or_else(|| {
                    overdamped += 1;
                    before.iter().find(named)
                });
                let b = b.expect(&at);
                let ratio = |r: &[String]| {
                    if r[5] == "-" {
                        "-".to_string()
                    } else {
                        r[4].clone()
                    }
                };
                let want = [a[0].clone(), b[1].clone(), a[1].clone(), ratio(b), ratio(a)];
                assert_eq!(row[..], want, "{at}");
                seen += 1;
            }
        }
        // The JSON's, bit for bit, both modes of a pair.
        let json = |rate_terms: bool| -> serde_json::Value {
            serde_json::from_str(&run("--json", rate_terms)).unwrap()
        };
        let (with, plain) = (json(true), json(false));
        for (w, p) in with["cases"]
            .as_array()
            .unwrap()
            .iter()
            .zip(plain["cases"].as_array().unwrap())
        {
            for m in w["modes"].as_array().unwrap() {
                let b = &m["without_rate_terms"];
                if b.is_null() {
                    continue;
                }
                let all = p["modes"].as_array().unwrap();
                let same = all
                    .iter()
                    .find(|p| p["re"] == b["re"] && p["im"] == b["im"])
                    .unwrap();
                for key in ["name", "natural_frequency", "damping_ratio"] {
                    let got = if key == "name" { &m[key] } else { &b[key] };
                    assert_eq!(got, &same[key], "{sample}: {m}");
                }
                assert!(same.get("without_rate_terms").is_none());
            }
        }
    }
    assert!(seen > 50 && overdamped > 0, "{seen} {overdamped}");
    assert!((1..5).contains(&unmatched), "{unmatched}");
    // The page's block is plane's case 1.
    let page = volar_testdata::doc_text("docs/dynamics.md");
    let text = stdout(
        &dir,
        &[
            "modes",
            "plane.avl",
            "--case",
            "1",
            "--rate-terms",
            "--table",
        ],
    );
    let block = &text[text.find("   rate terms").unwrap()..];
    assert!(
        page.contains(&format!("```text\n{block}```\n")),
        "want {block}"
    );
}
