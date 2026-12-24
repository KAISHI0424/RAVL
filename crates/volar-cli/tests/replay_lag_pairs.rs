//! T1334: OPER's `O` menu item `LP` (VOLAR's own) sets named lag pairs
//! for the `AD` block and MODE's `RT` systems.
//!
//! - b737 (one COMPONENT), `volar replay` with `AD` and
//!   `LP Wing:Stab,Wing:Fin`: the block after `ST` equals
//!   `volar derivs --alpha-dot --lag-pairs Wing:Stab,Wing:Fin`'s byte for
//!   byte, and the `O` listing shows the pairs.
//! - `RT` and `LP`: MODE's `N` prints the named-pairs note and its
//!   eigenvalues equal `volar modes --rate-terms --lag-pairs`'s to the
//!   listing's printed digits.
//! - An unknown name or a malformed argument says why and keeps the old
//!   pairs; `LP` alone clears them (the plain block again).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_aero::modesolve::{RATE_TERMS_NOTE, RATE_TERMS_PAIRS_NOTE};
use volar_testdata::runs_dir;

const HEAD_PAIRS: &str = "\n VOLAR: alpha-dot and beta-dot derivatives (lagged wake of the named pairs, not in AVL)...\n";
const LP_LINE: &str = "    LP lag pairs (VOLAR):  Wing:Stab,Wing:Fin\n";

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

/// `volar replay b737.avl` of `keys` (a keystroke file per call).
fn replay(name: &str, keys: &str) -> String {
    let dir = runs_dir();
    let path = std::env::temp_dir().join(format!(
        "volar-lp-{name}-{}.keys",
        volar_testdata::test_id()
    ));
    std::fs::write(&path, keys).unwrap();
    let out = stdout(&dir, &["replay", "b737.avl", path.to_str().unwrap()]);
    std::fs::remove_file(path).unwrap();
    out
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
fn the_ad_block_with_lp_equals_the_clis() {
    let dir = runs_dir();
    let cli = stdout(
        &dir,
        &[
            "derivs",
            "b737.avl",
            "--alpha-dot",
            "--lag-pairs",
            "Wing:Stab,Wing:Fin",
        ],
    );
    let block = &cli[cli.find(HEAD_PAIRS).unwrap()..];
    let text = replay(
        "ad",
        "oper\no\nad\nlp Wing:Stab,Wing:Fin\n\nx\nst\n\n\nquit\n",
    );
    assert_eq!(text.matches(LP_LINE).count(), 1, "listed once, after LP");
    assert_eq!(
        text.matches(" VOLAR: the wake lags will come from the pairs Wing:Stab,Wing:Fin\n")
            .count(),
        1
    );
    let start = text.find(HEAD_PAIRS).expect("the named-pairs block");
    let end = start + text[start..].find("\n\n Operation").unwrap() + 1;
    assert_eq!(&text[start..end], block);
}

#[test]
fn bad_arguments_keep_the_pairs_and_lp_alone_clears_them() {
    let text = replay(
        "bad",
        "oper\no\nad\nlp Wing:Stab,Wing:Fin\nlp Wing:Tail\nlp Wing\n\nx\nst\n\n\nquit\n",
    );
    assert_eq!(
        text.matches(" VOLAR: no surface named \"Tail\"; lag pairs unchanged\n")
            .count(),
        1
    );
    assert_eq!(
        text.matches(
            " VOLAR: LP takes UPSTREAM:DOWNSTREAM surface names, comma-separated; lag pairs unchanged\n"
        )
        .count(),
        1
    );
    // Still listed after both refusals, and the block is the pairs'.
    assert_eq!(text.matches(LP_LINE).count(), 3);
    assert_eq!(text.matches(HEAD_PAIRS).count(), 1);
    let cleared = replay(
        "clear",
        "oper\no\nad\nlp Wing:Stab,Wing:Fin\nlp\n\nx\nst\n\n\nquit\n",
    );
    assert_eq!(
        cleared
            .matches(" VOLAR: the wake lags will come from the components\n")
            .count(),
        1
    );
    let plain = replay("plain", "oper\no\nad\n\nx\nst\n\n\nquit\n");
    let st = |t: &str| {
        let k = t.rfind(" Stability-axis derivatives...").unwrap();
        t[k..k + t[k..].find("\n\n Operation").unwrap()].to_string()
    };
    assert_eq!(st(&cleared), st(&plain));
    assert!(!cleared.contains(HEAD_PAIRS));
}

#[test]
fn modes_n_with_lp_equals_the_clis() {
    let dir = runs_dir();
    let v: serde_json::Value = serde_json::from_str(&stdout(
        &dir,
        &[
            "modes",
            "b737.avl",
            "--rate-terms",
            "--lag-pairs",
            "Wing:Stab,Wing:Fin",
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
    let text = replay(
        "n",
        "oper\no\nrt\nlp Wing:Stab,Wing:Fin\n\n\nmode\nn\n\nquit\n",
    );
    assert_eq!(text.matches(RATE_TERMS_PAIRS_NOTE).count(), 1);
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
    let x = replay("nx", "oper\no\nrt\n\n\nmode\nn\n\nquit\n");
    assert_ne!(listing_values(&x), listing);
}
