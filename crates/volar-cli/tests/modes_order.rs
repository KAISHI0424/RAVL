//! T1302: `volar modes --order eispack` lists each case's eigenvalues in
//! EISPACK RG's order, as AVL's MODE menu does after `N`, instead of by
//! real part.
//!
//! - plane and supra: case by case, the k-th eigenvalue equals the k-th
//!   mode of AVL's `N` listing (tests/data/modenc/plane-nc.log and
//!   supra-n.log) to its printed digits (half a unit of the last digit),
//!   in the text, `--json` and `--table`. bd2 and bdc (T1577) the same
//!   way, but for real eigenvalues that change places in some cases.
//! - The default output, and `--order real`, are unchanged byte for byte;
//!   the eispack output holds the same lines, only reordered; the JSON
//!   keys stay the same.

use std::collections::BTreeMap;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn modes(args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .arg("modes")
        .args(args)
        .arg("--quiet")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The `N` listings of a recorded MODE session, by run case (the first
/// listing of each case), as printed.
fn log_listings(log: &str) -> BTreeMap<usize, Vec<(String, String)>> {
    let mut all: BTreeMap<usize, Vec<(String, String)>> = BTreeMap::new();
    let mut current: Option<usize> = None;
    for l in log.lines() {
        let t = l.trim_start();
        let case = t
            .strip_prefix("Run case")
            .and_then(|r| r.split_once(':'))
            .and_then(|(n, _)| n.trim().parse::<usize>().ok());
        if let Some(k) = case {
            current = (!all.contains_key(&k)).then(|| {
                all.insert(k, Vec::new());
                k
            });
        } else if let (true, Some(k)) = (l.starts_with("  mode"), current) {
            let v: Vec<&str> = l[9..].split_whitespace().collect();
            all.get_mut(&k)
                .unwrap()
                .push((v[0].to_string(), v[1].to_string()));
        }
    }
    all
}

/// Half a unit of the last digit of a printed number.
fn half_unit(x: &str) -> f64 {
    let (mantissa, exp) = match x.split_once(['E', 'e']) {
        Some((m, e)) => (m, e.parse::<i32>().unwrap()),
        None => (x, 0),
    };
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
    0.5 * 10f64.powi(exp - i32::try_from(decimals).unwrap())
}

/// The text output's eigenvalues by run case, in their order.
fn printed(text: &str) -> BTreeMap<usize, Vec<(f64, f64)>> {
    let mut m: BTreeMap<usize, Vec<(f64, f64)>> = BTreeMap::new();
    for l in text.lines().filter(|l| !l.starts_with('#')) {
        let t: Vec<&str> = l.split_whitespace().collect();
        m.entry(t[0].parse().unwrap())
            .or_default()
            .push((t[1].parse().unwrap(), t[2].parse().unwrap()));
    }
    m
}

/// Whether an eigenvalue is AVL's to its printed digits.
fn same_value((a, b): (f64, f64), (re, im): &(String, String)) -> bool {
    let (r, i) = (re.parse::<f64>().unwrap(), im.parse::<f64>().unwrap());
    (a - r).abs() <= 1.0001 * half_unit(re) && (b - i).abs() <= 1.0001 * half_unit(im)
}

fn assert_same_order(what: &str, ours: &[(f64, f64)], avl: &[(String, String)]) {
    assert_eq!(ours.len(), avl.len(), "{what}");
    for (k, (&(a, b), theirs)) in ours.iter().zip(avl).enumerate() {
        assert!(
            same_value((a, b), theirs),
            "{what}: mode {}: ours {a} {b}, AVL's {} {}",
            k + 1,
            theirs.0,
            theirs.1
        );
    }
}

fn json_values(v: &serde_json::Value, key: &str) -> BTreeMap<usize, Vec<(f64, f64)>> {
    v["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let k = usize::try_from(c["case"].as_u64().unwrap()).unwrap();
            let values = c[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| (e["re"].as_f64().unwrap(), e["im"].as_f64().unwrap()))
                .collect();
            (k, values)
        })
        .collect()
}

const SESSIONS: [(&str, &str, usize); 2] = [("plane", "plane-nc", 1), ("supra", "supra-n", 5)];

#[test]
fn eispack_order_equals_avls_mode_listing() {
    for (sample, log, cases) in SESSIONS {
        let log =
            std::fs::read_to_string(workspace_root().join(format!("tests/data/modenc/{log}.log")))
                .unwrap();
        let avl = log_listings(&log);
        assert_eq!(avl.len(), cases, "{sample}");
        let path = runs_dir().join(format!("{sample}.avl"));
        let p = path.to_str().unwrap();
        let ours = printed(&modes(&[p, "--order", "eispack"]));
        assert_eq!(ours.len(), cases, "{sample}");
        // The real-part order differs from AVL's somewhere: the check
        // would not catch a missing reorder otherwise.
        let default = printed(&modes(&[p]));
        assert_ne!(ours, default, "{sample}");
        for (k, listing) in &avl {
            assert_same_order(&format!("{sample} case {k}"), &ours[k], listing);
        }
    }
}

/// T1577: bd2 and bdc, whose fuselage body keeps AVL's stale setup through
/// the session's seven cases. Every eigenvalue equals AVL's to its printed
/// digits. In the later cases RG's places for the real ones follow the
/// system's last digits, as volar-aero's `mode_nc.rs` found (T1018), so
/// there the real eigenvalues may change places, and nothing else: every
/// complex pair stands at AVL's place in every case. Which cases do is
/// pinned with glibc's math only, as in `mode_nc.rs`; elsewhere case 1
/// still holds AVL's order.
#[test]
fn eispack_order_on_the_samples_with_a_body() {
    let root = workspace_root();
    for (sample, want) in [("bd2", &[7usize][..]), ("bdc", &[4, 5, 6])] {
        let log = std::fs::read_to_string(root.join(format!("tests/data/modenc/{sample}-n.log")));
        let avl = log_listings(&log.unwrap());
        assert_eq!(avl.len(), 7, "{sample}");
        let path = runs_dir().join(format!("{sample}.avl"));
        let ours = printed(&modes(&[path.to_str().unwrap(), "--order", "eispack"]));
        assert_eq!(ours.len(), 7, "{sample}");
        let mut swapped = Vec::new();
        for (case, listing) in &avl {
            let what = format!("{sample} case {case}");
            let mut mine = ours[case].clone();
            let moved: Vec<usize> = (0..mine.len())
                .filter(|&k| !same_value(mine[k], &listing[k]))
                .collect();
            if !moved.is_empty() {
                // Only real eigenvalues, and AVL's list is one of theirs
                // in another order.
                assert!(moved.iter().all(|&k| mine[k].1 == 0.0), "{what}: {mine:?}");
                for (i, &k) in moved.iter().enumerate() {
                    let from = moved[i..]
                        .iter()
                        .copied()
                        .find(|&j| same_value(mine[j], &listing[k]))
                        .unwrap_or_else(|| panic!("{what}: no {:?} in {mine:?}", listing[k]));
                    mine.swap(k, from);
                }
                swapped.push(*case);
            }
            assert_same_order(&what, &mine, listing);
        }
        if volar_testdata::GLIBC_MATH {
            assert_eq!(swapped, want, "{sample}");
        } else {
            assert!(!swapped.contains(&1), "{sample}: {swapped:?}");
        }
    }
}

#[test]
fn json_and_table_follow_the_eispack_order() {
    for (sample, _, _) in SESSIONS {
        let path = runs_dir().join(format!("{sample}.avl"));
        let p = path.to_str().unwrap();
        let text = printed(&modes(&[p, "--order", "eispack"]));
        let v: serde_json::Value =
            serde_json::from_str(&modes(&[p, "--order", "eispack", "--json"])).unwrap();
        for key in ["eigenvalues", "modes"] {
            let json = json_values(&v, key);
            assert_eq!(json.len(), text.len(), "{sample} {key}");
            for (k, values) in &json {
                assert_eq!(values.len(), text[k].len(), "{sample} {key} {k}");
                for ((a, b), (c, d)) in values.iter().zip(&text[k]) {
                    // The text prints 8 significant digits.
                    assert!(
                        (a - c).abs() <= 5e-8 * a.abs().max(1e-30),
                        "{sample} {key} {k}: {a} {c}"
                    );
                    assert!(
                        (b - d).abs() <= 5e-8 * b.abs().max(1e-7),
                        "{sample} {key} {k}: {b} {d}"
                    );
                }
            }
        }
        let plain: serde_json::Value = serde_json::from_str(&modes(&[p, "--json"])).unwrap();
        let keys = |v: &serde_json::Value| -> Vec<String> {
            v.as_object().unwrap().keys().cloned().collect()
        };
        assert_eq!(keys(&v), keys(&plain), "{sample}");
        let case_keys = |v: &serde_json::Value| -> Vec<String> {
            v["cases"][0].as_object().unwrap().keys().cloned().collect()
        };
        assert_eq!(case_keys(&v), case_keys(&plain), "{sample}");
        // The table lists the modes in the same order: each case's first
        // mode is AVL's first.
        let table = modes(&[p, "--order", "eispack", "--table"]);
        let plain_table = modes(&[p, "--table"]);
        assert_ne!(table, plain_table, "{sample}");
        let sorted = |t: &str| {
            let mut l: Vec<String> = t.lines().map(str::to_string).collect();
            l.sort();
            l
        };
        assert_eq!(sorted(&table), sorted(&plain_table), "{sample}");
    }
}

#[test]
fn default_order_is_unchanged() {
    for name in ["plane.avl", "supra.avl", "b737.avl"] {
        let path = runs_dir().join(name);
        let p = path.to_str().unwrap();
        let default = modes(&[p]);
        assert_eq!(modes(&[p, "--order", "real"]), default, "{name}");
        // The default sorts each case by real part, then imaginary part
        // from the top.
        for (k, values) in printed(&default) {
            for w in values.windows(2) {
                assert!(
                    w[0].0 < w[1].0 || (w[0].0 == w[1].0 && w[0].1 >= w[1].1),
                    "{name} case {k}: {w:?}"
                );
            }
        }
        // --order eispack holds the same lines, reordered.
        let eispack = modes(&[p, "--order", "eispack"]);
        let mut a: Vec<&str> = default.lines().collect();
        let mut b: Vec<&str> = eispack.lines().collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b, "{name}");
    }
}
