//! T1291: `volar modes --locus FILE` writes the root-locus points the MODE
//! menu's plot draws after `N` (PLROOT: each case's eigenvalues with an
//! imaginary part of at least -1e-4) as CSV `case,sigma,omega`.
//!
//! - supra (five cases): the rows equal the `N` listings' eigenvalues in
//!   tests/data/modenc/supra-n.log with omega >= -1e-4, to the printed
//!   digits, and with `--order eispack` in the listing's order.
//! - Every row is an eigenvalue of the plain output (bit for bit, read
//!   back), and every such eigenvalue is a row.
//! - A case without modes writes no rows (supra-skip's ill-posed case 2).
//! - An existing file is refused without --force; --force replaces it;
//!   --locus can't go with --animate.

use std::collections::BTreeMap;
use std::path::PathBuf;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn volar(args: &[&str]) -> std::process::Output {
    Command::cargo_bin("volar")
        .unwrap()
        .args(args)
        .output()
        .unwrap()
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-modes-locus-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The CSV's rows by case, in order.
fn rows(csv: &str) -> BTreeMap<usize, Vec<(f64, f64)>> {
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some("case,sigma,omega"));
    let mut m: BTreeMap<usize, Vec<(f64, f64)>> = BTreeMap::new();
    for l in lines {
        let t: Vec<&str> = l.split(',').collect();
        assert_eq!(t.len(), 3, "{l}");
        m.entry(t[0].parse().unwrap())
            .or_default()
            .push((t[1].parse().unwrap(), t[2].parse().unwrap()));
    }
    m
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

/// supra-n.log's first `N` listing of each case.
fn listings() -> BTreeMap<usize, Vec<(String, String)>> {
    let log =
        std::fs::read_to_string(workspace_root().join("tests/data/modenc/supra-n.log")).unwrap();
    let mut all: BTreeMap<usize, Vec<(String, String)>> = BTreeMap::new();
    let mut current = None;
    for l in log.lines() {
        let case = l
            .trim_start()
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

fn supra() -> String {
    runs_dir().join("supra.avl").to_str().unwrap().to_string()
}

#[test]
fn supra_rows_are_the_listings_drawn_roots() {
    let d = temp("supra");
    let f = d.join("locus.csv");
    let fs = f.to_str().unwrap();
    let out = volar(&["modes", &supra(), "-q", "--order", "eispack", "--locus", fs]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let ours = rows(&std::fs::read_to_string(&f).unwrap());
    let avl = listings();
    assert_eq!(avl.len(), 5);
    assert_eq!(ours.len(), 5);
    for (k, listing) in &avl {
        let drawn: Vec<&(String, String)> = listing
            .iter()
            .filter(|(_, im)| im.parse::<f64>().unwrap() >= -1.0e-4)
            .collect();
        // Conjugate pairs: only the upper root of each is drawn.
        assert!(drawn.len() < listing.len(), "case {k}");
        assert_eq!(ours[k].len(), drawn.len(), "case {k}");
        for ((a, b), (re, im)) in ours[k].iter().zip(drawn) {
            let (r, i) = (re.parse::<f64>().unwrap(), im.parse::<f64>().unwrap());
            assert!(
                (a - r).abs() <= 1.0001 * half_unit(re) && (b - i).abs() <= 1.0001 * half_unit(im),
                "case {k}: ours {a} {b}, AVL's {re} {im}"
            );
        }
    }
    // The stdout is the plain eigenvalue file, as without --locus.
    let plain = volar(&["modes", &supra(), "-q", "--order", "eispack"]);
    assert_eq!(out.stdout, plain.stdout);
}

#[test]
fn rows_are_the_plain_outputs_upper_eigenvalues() {
    for name in ["plane.avl", "supra.avl", "b737.avl"] {
        let d = temp(name);
        let f = d.join("locus.csv");
        let p = runs_dir().join(name);
        let p = p.to_str().unwrap();
        let out = volar(&["modes", p, "-q", "--json", "--locus", f.to_str().unwrap()]);
        assert!(out.status.success(), "{name}");
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let ours = rows(&std::fs::read_to_string(&f).unwrap());
        let mut n = 0;
        for c in v["cases"].as_array().unwrap() {
            let k = usize::try_from(c["case"].as_u64().unwrap()).unwrap();
            let want: Vec<(f64, f64)> = c["eigenvalues"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| (e["re"].as_f64().unwrap(), e["im"].as_f64().unwrap()))
                .filter(|&(_, im)| im >= -1.0e-4)
                .collect();
            assert_eq!(ours[&k], want, "{name} case {k}");
            n += 1;
        }
        assert_eq!(ours.len(), n, "{name}");
    }
}

#[test]
fn a_case_without_modes_writes_no_rows() {
    // supra-skip's session drives case 2's beta by CL: an ill-posed case.
    let d = temp("skip");
    for f in ["supra.avl", "supra.mass"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let run = std::fs::read_to_string(runs_dir().join("supra.run")).unwrap();
    let mut out = String::new();
    let mut case = 0;
    for l in run.lines() {
        if l.trim_start().starts_with("Run case") {
            case += 1;
        }
        if case == 2 && l.trim_start().starts_with("beta") {
            out.push_str(&l.replacen("->  beta", "->  CL  ", 1));
        } else {
            out.push_str(l);
        }
        out.push('\n');
    }
    std::fs::write(d.join("supra.run"), &out).unwrap();
    let f = d.join("locus.csv");
    let p = d.join("supra.avl");
    let res = volar(&[
        "modes",
        p.to_str().unwrap(),
        "-q",
        "--locus",
        f.to_str().unwrap(),
    ]);
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(!res.status.success(), "{stderr}");
    let ours = rows(&std::fs::read_to_string(&f).unwrap());
    assert_eq!(
        ours.keys().copied().collect::<Vec<_>>(),
        [1, 3, 4, 5],
        "{stderr}"
    );
}

#[test]
fn existing_file_needs_force_and_animate_is_refused() {
    let d = temp("force");
    let f = d.join("locus.csv");
    std::fs::write(&f, "old").unwrap();
    let fs = f.to_str().unwrap();
    let out = volar(&["modes", &supra(), "-q", "--locus", fs]);
    assert!(!out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("volar modes: {fs} exists; add --force to replace it\n")
    );
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "old");
    let out = volar(&["modes", &supra(), "-q", "--locus", fs, "--force"]);
    assert!(out.status.success());
    assert!(
        std::fs::read_to_string(&f)
            .unwrap()
            .starts_with("case,sigma,omega\n")
    );
    let out = volar(&[
        "modes",
        &supra(),
        "--case",
        "1",
        "--animate",
        d.to_str().unwrap(),
        "--locus",
        fs,
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used with"));
}
