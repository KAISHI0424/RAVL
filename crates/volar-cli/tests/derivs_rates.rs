//! T1649: `volar derivs --roll-rate P --pitch-rate Q --yaw-rate R`.
//!
//! - Each option sets that rate as a `.run` file's rate line does: the
//!   listing equals `volar derivs` on a copy of the `.run` file whose line
//!   reads `qc/2V -> qc/2V = Q` (and so on), byte for byte (the same code
//!   runs on both sides, so on every system).
//! - At a trim's full state (alpha, beta, the stability-axis rates p'b/2V,
//!   qc/2V, r'b/2V and the deflections that `volar trim --velocity` reached
//!   on bd case 2, a banked turn whose rates the velocity changes) the ST
//!   listing equals the trim's own (`volar trim --mrf`), number for number
//!   to 1e-14 (relative above 1, absolute below): the trim reaches its state
//!   by Newton steps and derivs sets it directly, so the moments the trim
//!   drove to zero differ in their round-off (1e-18) and a few numbers in
//!   their last bit. Without the rates the listings differ by far more.
//! - Errors: a rate option on a case without a `.run` file.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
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

fn ok(out: &Output, what: &str) {
    assert_eq!(out.status.code(), Some(0), "{what}: {}", text(&out.stderr));
}

/// A fresh copy of the sample folder, with `edits` (from, to) applied to
/// bd.run (its line ends made LF), each matching once.
fn copy(tag: &str, edits: &[(&str, &str)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-derivs-rates-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_file() {
            std::fs::copy(e.path(), d.join(e.file_name())).unwrap();
        }
    }
    let path = d.join("bd.run");
    // Windows checks the sample folder out with CRLF line ends.
    let mut run = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    for (from, to) in edits {
        assert_eq!(run.matches(from).count(), 1, "{from:?}");
        run = run.replace(from, to);
    }
    std::fs::write(&path, run).unwrap();
    d
}

#[test]
fn a_rate_option_is_the_run_files_rate_line() {
    let plain = copy("plain", &[]);
    let edited = copy(
        "edited",
        &[
            (
                " qc/2V        ->  qc/2V       =  0.117765E-02",
                " qc/2V        ->  qc/2V       =  0.25E-02",
            ),
            (
                " rb/2V        ->  rb/2V       =  0.778743E-01",
                " rb/2V        ->  rb/2V       =  -0.03",
            ),
            (
                " pb/2V        ->  pb/2V       =   0.00000    \n qc/2V        ->  qc/2V       =  0.25E-02",
                " pb/2V        ->  pb/2V       =  0.01\n qc/2V        ->  qc/2V       =  0.25E-02",
            ),
        ],
    );
    for json in [false, true] {
        let mut args = vec!["derivs", "bd.avl", "--case", "2", "--quiet"];
        if json {
            args.push("--json");
        }
        let want = volar(&edited, &args);
        ok(&want, "edited .run");
        let mut with = args.clone();
        with.extend([
            "--roll-rate",
            "0.01",
            "--pitch-rate",
            "0.0025",
            "--yaw-rate",
            "-0.03",
        ]);
        let got = volar(&plain, &with);
        ok(&got, "rate options");
        assert_eq!(text(&got.stdout), text(&want.stdout), "json {json}");
        // Not the run case's own rates.
        let own = volar(&plain, &args);
        ok(&own, "own");
        assert_ne!(text(&own.stdout), text(&want.stdout), "json {json}");
    }
}

/// The numbers of a machine-readable listing, line by line.
fn numbers(listing: &str) -> Vec<Vec<f64>> {
    listing
        .lines()
        .map(|l| {
            l.split(['|', ':'])
                .next()
                .unwrap_or("")
                .split_whitespace()
                .filter_map(|t| t.parse::<f64>().ok())
                .collect()
        })
        .collect()
}

/// The largest gap between the numbers of two listings of the same
/// layout, each relative to the larger of 1 and the number itself.
fn gap(a: &str, b: &str) -> f64 {
    let (x, y) = (numbers(a), numbers(b));
    assert_eq!(x.len(), y.len());
    let mut gap = 0.0_f64;
    for (u, v) in x.iter().zip(&y) {
        assert_eq!(u.len(), v.len());
        for (p, q) in u.iter().zip(v) {
            gap = gap.max((p - q).abs() / p.abs().max(1.0));
        }
    }
    gap
}

#[test]
fn derivs_at_a_velocity_trims_full_state_is_the_trims_listing() {
    let dir = copy("trim", &[]);
    let trim = volar(
        &dir,
        &[
            "trim",
            "bd.avl",
            "--case",
            "2",
            "--velocity",
            "7",
            "--json",
            "--quiet",
        ],
    );
    ok(&trim, "trim");
    let t: Value = serde_json::from_slice(&trim.stdout).unwrap();
    let c = &t["cases"][0];
    let s = &c["state"];
    // The velocity turned the run case's rates (qc/2V 0.00118, rb/2V 0.0779).
    assert!(
        (s["r'b/2V"].as_f64().unwrap() - 0.0778743).abs() > 0.02,
        "{s}"
    );
    let mrf = dir.join("mrf");
    ok(
        &volar(
            &dir,
            &[
                "trim",
                "bd.avl",
                "--case",
                "2",
                "--velocity",
                "7",
                "--quiet",
                "--mrf",
                mrf.to_str().unwrap(),
            ],
        ),
        "trim --mrf",
    );
    let want = std::fs::read_to_string(mrf.join("st-2.txt")).unwrap();
    let state = |key: &str, flag: &str| format!("{flag}={}", s[key].as_f64().unwrap());
    let mut args: Vec<String> = ["derivs", "bd.avl", "--case", "2", "--quiet"]
        .map(String::from)
        .to_vec();
    args.extend([state("alpha", "--alpha"), state("beta", "--beta")]);
    for k in c["controls"].as_array().unwrap() {
        args.push(format!(
            "--control={}={}",
            k["name"].as_str().unwrap(),
            k["deflection"].as_f64().unwrap()
        ));
    }
    let listing = |extra: &[String], file: &str| {
        let out = dir.join(file);
        let mut a = args.clone();
        a.extend(extra.iter().cloned());
        a.extend(["--mrf".to_string(), out.display().to_string()]);
        let r: Vec<&str> = a.iter().map(String::as_str).collect();
        ok(&volar(&dir, &r), file);
        std::fs::read_to_string(out).unwrap()
    };
    let rates = [
        state("p'b/2V", "--roll-rate"),
        state("qc/2V", "--pitch-rate"),
        state("r'b/2V", "--yaw-rate"),
    ];
    let got = listing(&rates, "with.txt");
    let g = gap(&got, &want);
    assert!(g <= 1e-14, "gap {g}");
    // Without the rates: the run case's own, far from the trim's state.
    let g = gap(&listing(&[], "without.txt"), &want);
    assert!(g > 1e-3, "gap {g}");
}

#[test]
fn rate_options_need_a_run_file() {
    let dir = copy("norun", &[]);
    std::fs::remove_file(dir.join("bd.run")).unwrap();
    let out = volar(&dir, &["derivs", "bd.avl", "--pitch-rate", "0.01"]);
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(
        err.contains("--pitch-rate changes a run case of a .run file, and bd.avl has none"),
        "{err}"
    );
}
