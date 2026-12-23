//! T1318: OPER's `O` menu item `LA` (VOLAR's own, off by default) makes
//! the `AD` block and MODE's `RT` systems use the lags along the
//! freestream.
//!
//! - plane, `volar replay` with `AD` and `LA` on: the block after `ST`
//!   equals `volar derivs --alpha-dot --lag along`'s byte for byte.
//! - plane, `RT` and `LA` on: MODE's `N` prints the along-the-flow note
//!   and its eigenvalues equal `volar modes --rate-terms --lag along`'s to
//!   the listing's printed digits.
//! - The `O` listing names `LA` only while it is on; toggling it twice
//!   gives the plain session's `ST` and `N` text.
//! - T1319: the recipe's keystrokes (`plane-switches-la.keys`) print the
//!   along-the-flow heading and MODE's along note once each.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_aero::modesolve::{RATE_TERMS_ALONG_NOTE, RATE_TERMS_NOTE};
use volar_testdata::runs_dir;

const HEAD_ALONG: &str = "\n VOLAR: alpha-dot and beta-dot derivatives (lagged wake along the freestream, not in AVL)...\n";
const LA_LINE: &str = "    LA lags along the freestream (VOLAR):  T\n";

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// `volar replay plane.avl` of `keys` (a keystroke file per call).
fn replay(name: &str, keys: &str) -> String {
    let dir = runs_dir();
    let path = std::env::temp_dir().join(format!(
        "volar-la-{name}-{}.keys",
        volar_testdata::test_id()
    ));
    std::fs::write(&path, keys).unwrap();
    let out = stdout(&dir, &["replay", "plane.avl", path.to_str().unwrap()]);
    std::fs::remove_file(path).unwrap();
    out
}

#[test]
fn the_ad_block_with_la_equals_the_clis() {
    let dir = runs_dir();
    let cli = stdout(
        &dir,
        &["derivs", "plane.avl", "--alpha-dot", "--lag", "along"],
    );
    let block = &cli[cli.find(HEAD_ALONG).unwrap()..];
    let text = replay("ad", "oper\no\nad\nla\n\nx\nst\n\n\nquit\n");
    assert_eq!(text.matches(LA_LINE).count(), 1, "listed once, after LA");
    let start = text.find(HEAD_ALONG).expect("the along block");
    let end = start + text[start..].find("\n\n Operation").unwrap() + 1;
    assert_eq!(&text[start..end], block);
    // LA toggled twice: the plain block.
    let twice = replay("ad2", "oper\no\nad\nla\nla\n\nx\nst\n\n\nquit\n");
    let plain = replay("ad0", "oper\no\nad\n\nx\nst\n\n\nquit\n");
    let st = |t: &str| {
        let k = t.rfind(" Stability-axis derivatives...").unwrap();
        t[k..k + t[k..].find("\n\n Operation").unwrap()].to_string()
    };
    assert_eq!(st(&twice), st(&plain));
    assert!(!twice.contains(HEAD_ALONG));
}

/// Half a unit of the last printed digit of `x`.
fn half_unit(x: &str) -> f64 {
    let (mantissa, exp) = match x.split_once(['E', 'e']) {
        Some((m, e)) => (m, e.parse::<i32>().unwrap()),
        None => (x, 0),
    };
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
    0.5001 * 10f64.powi(exp - i32::try_from(decimals).unwrap())
}

/// MODE's `N` listing eigenvalues of a replay, as printed.
fn listing_values(replay: &str) -> Vec<(String, String)> {
    replay
        .lines()
        .filter_map(|l| l.strip_prefix("  mode"))
        .map(|rest| {
            let t: Vec<&str> = rest.split_once(':').unwrap().1.split_whitespace().collect();
            (t[0].to_string(), t[1].to_string())
        })
        .collect()
}

#[test]
fn modes_n_with_la_equals_the_clis() {
    let dir = runs_dir();
    let v: serde_json::Value = serde_json::from_str(&stdout(
        &dir,
        &[
            "modes",
            "plane.avl",
            "--rate-terms",
            "--lag",
            "along",
            "--json",
        ],
    ))
    .unwrap();
    let ours: Vec<(f64, f64)> = v["cases"][0]["eigenvalues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["re"].as_f64().unwrap(), e["im"].as_f64().unwrap()))
        .collect();
    let text = replay("n", "oper\no\nrt\nla\n\n\nmode\nn\n\nquit\n");
    assert_eq!(text.matches(RATE_TERMS_ALONG_NOTE).count(), 1);
    assert_eq!(text.matches(RATE_TERMS_NOTE).count(), 0);
    let listing = listing_values(&text);
    assert_eq!(listing.len(), ours.len());
    let mut used = vec![false; ours.len()];
    for (re, im) in &listing {
        let (r, i): (f64, f64) = (re.parse().unwrap(), im.parse().unwrap());
        let k = (0..ours.len())
            .find(|&k| {
                !used[k]
                    && (ours[k].0 - r).abs() <= half_unit(re)
                    && (ours[k].1 - i).abs() <= half_unit(im)
            })
            .unwrap_or_else(|| panic!("{re} {im} not in {ours:?}"));
        used[k] = true;
    }
    // The x lags' listing differs.
    let x = replay("nx", "oper\no\nrt\n\n\nmode\nn\n\nquit\n");
    assert_eq!(x.matches(RATE_TERMS_NOTE).count(), 1);
    assert_ne!(listing_values(&x), listing);
    // LA toggled twice: the x lags' text.
    let twice = replay("n2", "oper\no\nrt\nla\nla\n\n\nmode\nn\n\nquit\n");
    assert_eq!(listing_values(&twice), listing_values(&x));
}

#[test]
fn the_recipe_keys_print_both_lines_once() {
    let keys = std::fs::read_to_string(
        volar_testdata::workspace_root().join("tests/data/polars/plane-switches-la.keys"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    let text = replay("recipe", &keys);
    assert_eq!(text.matches(HEAD_ALONG).count(), 1);
    assert_eq!(text.matches(RATE_TERMS_ALONG_NOTE).count(), 1);
    assert_eq!(text.matches(RATE_TERMS_NOTE).count(), 0);
}
