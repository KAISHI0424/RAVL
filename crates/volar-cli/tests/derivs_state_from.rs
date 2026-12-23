//! T1656: `volar derivs --state-from FILE` reads the state that `volar trim
//! --json` reached (alpha, beta, the nonzero stability-axis rates and every
//! control deflection) instead of one option per value.
//!
//! - On bd case 2's velocity trim (a banked turn, so beta and the rates
//!   are nonzero), and on bd case 1's lift-coefficient trim, the
//!   listing (text and JSON) equals `volar derivs` with the explicit options
//!   byte for byte: the same numbers reach the same code on both sides.
//! - Errors, each exact: a missing file (its prefix: the OS words the
//!   rest), a file that isn't JSON, one without a list of cases, a case not
//!   in the file, a case list, a state without beta, and clap's refusal of
//!   --state-from with an option it stands for.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::runs_dir;

fn volar(args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(runs_dir())
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn ok(out: &Output, what: &str) -> String {
    assert_eq!(out.status.code(), Some(0), "{what}: {}", text(&out.stderr));
    text(&out.stdout)
}

/// A folder of this test's own for the JSON files it writes.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-state-from-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The explicit options for case `n` of a `volar trim --json` output, as
/// `volar_lsp::run::trimmed_state` builds them (Rust's shortest form reads
/// back to the same f64; `--flag=value` so a negative exponent parses).
fn explicit(json: &Value, n: u64) -> Vec<String> {
    let c = json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["case"].as_u64() == Some(n))
        .unwrap();
    let mut args = Vec::new();
    for (key, flag, always) in [
        ("alpha", "--alpha", true),
        ("beta", "--beta", true),
        ("p'b/2V", "--roll-rate", false),
        ("qc/2V", "--pitch-rate", false),
        ("r'b/2V", "--yaw-rate", false),
    ] {
        let x = c["state"][key].as_f64().unwrap();
        if always || x != 0.0 {
            args.push(format!("{flag}={x}"));
        }
    }
    for k in c["controls"].as_array().unwrap() {
        let (name, d) = (
            k["name"].as_str().unwrap(),
            k["deflection"].as_f64().unwrap(),
        );
        args.push(format!("--control={name}={d}"));
    }
    args
}

/// `volar trim bd.avl --case N TRIM... --json` written to `dir/name`.
fn trim_json(dir: &Path, name: &str, n: &str, trim: &[&str]) -> (PathBuf, Value) {
    let mut args = vec!["trim", "bd.avl", "--case", n, "--json", "--quiet"];
    args.extend(trim);
    let out = ok(&volar(&args), "trim");
    let path = dir.join(name);
    std::fs::write(&path, &out).unwrap();
    (path, serde_json::from_str(&out).unwrap())
}

#[test]
fn state_from_equals_the_explicit_options() {
    let dir = scratch("same");
    for (name, n, trim, turning) in [
        ("velocity.json", "2", &["--velocity", "7"][..], true),
        ("cl.json", "1", &["--cl", "0.9"][..], false),
    ] {
        let (path, json) = trim_json(&dir, name, n, trim);
        let opts = explicit(&json, n.parse().unwrap());
        // The banked turn has its pitch and yaw rates set (the other
        // rates of both trims are round-off, some exactly zero with some
        // math libraries, so they aren't counted).
        if turning {
            for flag in ["--pitch-rate=", "--yaw-rate="] {
                assert!(opts.iter().any(|a| a.starts_with(flag)), "{name}: {opts:?}");
            }
        }
        let state = path.to_str().unwrap();
        for extra in [&[][..], &["--json"][..], &["--body"][..]] {
            let mut a = vec![
                "derivs",
                "bd.avl",
                "--case",
                n,
                "--quiet",
                "--state-from",
                state,
            ];
            a.extend(extra);
            let from_file = ok(&volar(&a), &format!("{name} {extra:?} --state-from"));
            let mut b = vec!["derivs", "bd.avl", "--case", n, "--quiet"];
            b.extend(opts.iter().map(String::as_str));
            b.extend(extra);
            let given = ok(&volar(&b), &format!("{name} {extra:?} options"));
            assert_eq!(from_file, given, "{name} {extra:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn state_from_errors() {
    let dir = scratch("errors");
    let (good, json) = trim_json(&dir, "trim.json", "2", &["--velocity", "7"]);
    let fail = |args: &[&str]| {
        let out = volar(args);
        assert_eq!(
            out.status.code(),
            Some(1),
            "{args:?}: {}",
            text(&out.stdout)
        );
        text(&out.stderr)
    };
    let derivs = |path: &Path, case: &str| {
        fail(&[
            "derivs",
            "bd.avl",
            "--case",
            case,
            "--state-from",
            path.to_str().unwrap(),
        ])
    };
    let missing = dir.join("missing.json");
    assert!(
        derivs(&missing, "2")
            .starts_with(&format!("volar derivs: can't read {}: ", missing.display())),
        "missing"
    );
    let write = |name: &str, body: &str| {
        let p = dir.join(name);
        std::fs::write(&p, body).unwrap();
        p
    };
    let bad = write("bad.json", "{\n");
    assert_eq!(
        derivs(&bad, "2"),
        format!(
            "volar derivs: {} is not JSON: EOF while parsing an object at line 2 column 0\n",
            bad.display()
        )
    );
    let no_cases = write("no-cases.json", "{\"file\": \"bd.avl\"}");
    assert_eq!(
        derivs(&no_cases, "2"),
        format!(
            "volar derivs: {} holds no list of cases (write it with `volar trim --json`)\n",
            no_cases.display()
        )
    );
    assert_eq!(
        derivs(&good, "3"),
        format!(
            "volar derivs: {} has no run case 3 (it holds 2)\n",
            good.display()
        )
    );
    let empty = write("empty.json", "{\"cases\": []}");
    assert_eq!(
        derivs(&empty, "1"),
        format!(
            "volar derivs: {} has no run case 1 (it holds none)\n",
            empty.display()
        )
    );
    for list in ["all", "1,2", "1-2"] {
        assert_eq!(
            derivs(&good, list),
            "volar derivs: --state-from reads one run case: give --case N (not a list or all)\n",
            "{list}"
        );
    }
    let mut no_beta = json.clone();
    no_beta["cases"][0]["state"]
        .as_object_mut()
        .unwrap()
        .remove("beta");
    let no_beta = write("no-beta.json", &no_beta.to_string());
    assert_eq!(
        derivs(&no_beta, "2"),
        format!(
            "volar derivs: {}: run case 2 has no number state.beta\n",
            no_beta.display()
        )
    );
    let mut bad_control = json.clone();
    bad_control["cases"][0]["controls"][1]["deflection"] = Value::from("x");
    let bad_control = write("bad-control.json", &bad_control.to_string());
    assert_eq!(
        derivs(&bad_control, "2"),
        format!(
            "volar derivs: {}: run case 2 has a control without a name and a number deflection\n",
            bad_control.display()
        )
    );
    // clap refuses an option the file stands for (exit code 2).
    for opt in [
        "--alpha=1",
        "--beta=1",
        "--roll-rate=0.1",
        "--pitch-rate=0.1",
        "--yaw-rate=0.1",
        "--control=elevator=1",
    ] {
        let out = volar(&[
            "derivs",
            "bd.avl",
            "--state-from",
            good.to_str().unwrap(),
            opt,
        ]);
        assert_eq!(out.status.code(), Some(2), "{opt}");
        assert!(
            text(&out.stderr)
                .starts_with("error: the argument '--state-from <FILE>' cannot be used with"),
            "{opt}: {}",
            text(&out.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
