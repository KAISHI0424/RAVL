//! T2767: `volar modes --system FILE` writes each case's state-space
//! matrices as the MODE menu's `S` command writes them to its file, with
//! `--approximate` as its `SC` does.
//!
//! - The files of supra's five run cases, plane, b737 and bd's first two
//!   equal AVL's own (tests/data/modes/oper: OPER's trims, then `S` and
//!   `SC`), apart from numbers that are round-off on both sides (below
//!   1e-9) and, off glibc, one unit of the last digit.
//! - With several cases the file holds the single-case files in order, each
//!   after AVL's ` Run case  N...` line; a skipped case has no block.
//! - `--json` then holds the same matrices at full precision: they print as
//!   the file, and each mode's eigenvalue and vector solve `A v = lambda v`
//!   with them; without `--system` there is no `matrices`.
//! - `--rate-terms` writes the system that holds them.
//! - The eigenvalue text is the same with and without the option.
//! - An existing file is refused without --force and left alone, a folder
//!   that does not exist is an error, and --animate can't go with it.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use volar_dyn::listing::read_sys_text;
use volar_testdata::{GLIBC_MATH, runs_dir, split_touching, workspace_root};

const STATES: [&str; 12] = [
    "u", "w", "q", "the", "v", "p", "r", "phi", "x", "y", "z", "psi",
];

fn volar(args: &[&str]) -> std::process::Output {
    Command::cargo_bin("volar")
        .unwrap()
        .args(args)
        .output()
        .unwrap()
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-modes-system-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sample(name: &str) -> String {
    runs_dir().join(name).to_str().unwrap().to_string()
}

/// `volar modes SAMPLE -q --system FILE OPTIONS`: the file and stdout.
fn system(dir: &Path, name: &str, options: &[&str]) -> (String, String) {
    let (f, p) = (dir.join("out.sys"), sample(name));
    let mut args = vec![
        "modes",
        &p,
        "-q",
        "--system",
        f.to_str().unwrap(),
        "--force",
    ];
    args.extend(options);
    let out = volar(&args);
    assert!(
        out.status.success(),
        "{name} {options:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    (
        std::fs::read_to_string(&f).unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

/// One unit of the last digit of a printed number.
fn last_digit(x: &str) -> f64 {
    let (mantissa, exp) = x.split_once('E').unwrap_or((x, "0"));
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len());
    10f64.powi(exp.parse::<i32>().unwrap() - decimals as i32)
}

/// The file against AVL's; the count of numbers that differ (round-off).
fn compare(avl: &str, ours: &str, at: &str) -> usize {
    let (la, lo): (Vec<&str>, Vec<&str>) = (avl.lines().collect(), ours.lines().collect());
    assert_eq!((la.len(), lo.len()), (14, 14), "{at}");
    let mut noise = 0;
    for (a, o) in la.iter().zip(&lo) {
        if a == o {
            continue;
        }
        assert_eq!(a.len(), o.len(), "{at}\nAVL:   {a}\nVOLAR: {o}");
        let words = |l: &str| -> Vec<String> {
            let w: Vec<&str> = l.split_whitespace().collect();
            split_touching(&w).iter().map(|s| s.to_string()).collect()
        };
        let (wa, wo) = (words(a), words(o));
        assert_eq!(wa.len(), wo.len(), "{at}\nAVL:   {a}\nVOLAR: {o}");
        for (x, y) in wa.iter().zip(&wo).filter(|(x, y)| x != y) {
            let (p, q): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
            let round_off = p.abs() < 1e-9 && q.abs() < 1e-9;
            let off_glibc = !GLIBC_MATH && (p - q).abs() <= 1.01 * last_digit(x);
            assert!(
                round_off || off_glibc,
                "{at}: {x} vs {y}\nAVL:   {a}\nVOLAR: {o}"
            );
            noise += 1;
        }
    }
    noise
}

#[test]
fn files_are_avls_s_and_sc_files() {
    let dir = temp("avl");
    let data = workspace_root().join("tests/data/modes/oper");
    let mut files = 0;
    for (name, cases) in [("supra", 5), ("plane", 1), ("b737", 1), ("bd", 2)] {
        for k in 1..=cases {
            let case = k.to_string();
            let mut pair = Vec::new();
            for (command, options) in [
                ("s", vec!["--case", &case]),
                ("sc", vec!["--case", &case, "--approximate"]),
            ] {
                let at = format!("{name}-{command}-{k}.sys");
                let avl = std::fs::read_to_string(data.join(&at)).unwrap();
                let (ours, _) = system(&dir, &format!("{name}.avl"), &options);
                eprintln!("{at}: {} round-off numbers", compare(&avl, &ours, &at));
                pair.push(ours);
                files += 1;
            }
            assert_ne!(pair[0], pair[1], "{name} case {k}: S and SC differ");
        }
    }
    assert_eq!(files, 18);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn several_cases_follow_their_run_case_lines() {
    let dir = temp("several");
    let (all, text) = system(&dir, "supra.avl", &[]);
    let mut want = String::new();
    for k in 1..=5 {
        let (one, _) = system(&dir, "supra.avl", &["--case", &k.to_string()]);
        assert!(one.starts_with("\n      u         w"), "{one}");
        want.push_str(&format!(" Run case  {k}...\n{one}"));
    }
    assert_eq!(all, want);
    // The eigenvalues print as without the option.
    let plain = volar(&["modes", &sample("supra.avl"), "-q"]);
    assert_eq!(text, String::from_utf8(plain.stdout).unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn skipped_case_has_no_block() {
    let dir = temp("skipped");
    let model = dir.join("supra.avl");
    for ext in ["avl", "mass"] {
        std::fs::copy(
            runs_dir().join(format!("supra.{ext}")),
            dir.join(format!("supra.{ext}")),
        )
        .unwrap();
    }
    // Case 2 at zero speed has no system.
    let run = std::fs::read_to_string(runs_dir().join("supra.run"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut case = 0;
    let run: Vec<String> = run
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("Run case") {
                case += 1;
            }
            if case == 2 && l.trim_start().starts_with("velocity") {
                return " velocity  =   0.00000     m/s".to_string();
            }
            l.to_string()
        })
        .collect();
    std::fs::write(dir.join("supra.run"), run.join("\n") + "\n").unwrap();
    let f = dir.join("out.sys");
    let out = volar(&[
        "modes",
        model.to_str().unwrap(),
        "-q",
        "--system",
        f.to_str().unwrap(),
    ]);
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("run case 2"), "{err}");
    let ours = std::fs::read_to_string(&f).unwrap();
    let heads: Vec<&str> = ours.lines().filter(|l| l.contains("Run case")).collect();
    assert_eq!(
        heads,
        [
            " Run case  1...",
            " Run case  3...",
            " Run case  4...",
            " Run case  5..."
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A JSON number, also one written as `"NaN"` or the like.
fn num(v: &serde_json::Value) -> f64 {
    v.as_f64()
        .unwrap_or_else(|| panic!("{v} is not a finite number"))
}

fn matrix(v: &serde_json::Value) -> Vec<Vec<f64>> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_array().unwrap().iter().map(num).collect())
        .collect()
}

#[test]
fn json_holds_the_files_matrices() {
    let dir = temp("json");
    for (name, options) in [
        ("supra.avl", &[][..]),
        ("plane.avl", &["--approximate"]),
        ("bd.avl", &["--case", "2", "--rate-terms"]),
    ] {
        let (text, _) = system(&dir, name, options);
        let (same, json) = system(&dir, name, &[options, &["--json"]].concat());
        assert_eq!(text, same, "{name}: the file with --json");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let cases = v["cases"].as_array().unwrap();
        // The file's blocks: 14 lines each, after a run-case line when
        // there are several.
        let per = if cases.len() > 1 { 15 } else { 14 };
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        assert_eq!(lines.len(), per * cases.len(), "{name}");
        for (c, block) in cases.iter().zip(lines.chunks(per)) {
            let at = format!("{name} case {}", c["case"]);
            let m = &c["matrices"];
            assert_eq!(m["states"], serde_json::json!(STATES), "{at}");
            let printed = read_sys_text(&block[per - 14..].concat()).unwrap();
            assert_eq!(m["controls"], serde_json::json!(printed.controls), "{at}");
            let (a, b) = (matrix(&m["a"]), matrix(&m["b"]));
            assert_eq!((a.len(), b.len()), (12, 12), "{at}");
            // AVL's own state order, found by name in the listing's order.
            let state = volar_cli::modes_json::STATE_NAMES;
            assert_eq!(state.map(|(n, _)| n), STATES);
            let to_print = |x: f64, y: f64, what: String| {
                // Four significant digits.
                assert!(
                    (x - y).abs() <= 0.5001e-3 * x.abs(),
                    "{at} {what}: {x} printed {y}"
                );
            };
            for (i, &(ni, si)) in state.iter().enumerate() {
                assert_eq!(a[i].len(), 12, "{at}");
                assert_eq!(b[i].len(), printed.controls.len(), "{at}");
                for (j, &(nj, sj)) in state.iter().enumerate() {
                    to_print(a[i][j], printed.a[si][sj], format!("a {ni} {nj}"));
                }
                for (j, x) in b[i].iter().enumerate() {
                    to_print(*x, printed.b[si][j], format!("b {ni} {j}"));
                }
            }
            // A v = lambda v for every mode of the case.
            let size = a.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
            let modes = c["modes"].as_array().unwrap();
            assert!(modes.len() >= 8, "{at}");
            for mode in modes {
                let (re, im) = (num(&mode["re"]), num(&mode["im"]));
                let x: Vec<(f64, f64)> = mode["vector"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| (num(&e["re"]), num(&e["im"])))
                    .collect();
                for (i, row) in a.iter().enumerate() {
                    let (mut r, mut s) = (0.0, 0.0);
                    for (p, q) in row.iter().zip(&x) {
                        r += p * q.0;
                        s += p * q.1;
                    }
                    r -= re * x[i].0 - im * x[i].1;
                    s -= re * x[i].1 + im * x[i].0;
                    assert!(
                        r.hypot(s) <= 1e-11 * size,
                        "{at} mode {re} {im} row {i}: residual {}",
                        r.hypot(s) / size
                    );
                }
            }
        }
        // Without --system the JSON is the same but for the matrices.
        let plain = volar(&[&["modes", &sample(name), "-q", "--json"], options].concat());
        let plain: serde_json::Value = serde_json::from_slice(&plain.stdout).unwrap();
        let mut bare = v.clone();
        for c in bare["cases"].as_array_mut().unwrap() {
            assert!(c.as_object_mut().unwrap().remove("matrices").is_some());
        }
        assert_eq!(bare, plain, "{name}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn rate_terms_change_the_matrices() {
    let dir = temp("rates");
    let (full, _) = system(&dir, "supra.avl", &["--case", "1"]);
    let (rates, _) = system(&dir, "supra.avl", &["--case", "1", "--rate-terms"]);
    let (full, rates) = (
        read_sys_text(&full).unwrap(),
        read_sys_text(&rates).unwrap(),
    );
    assert_eq!(full.controls, rates.controls);
    let state = volar_cli::modes_json::STATE_NAMES;
    let changed: Vec<&str> = state
        .iter()
        .filter(|&&(_, i)| {
            // Above round-off.
            (0..12).any(|j| (full.a[i][j] - rates.a[i][j]).abs() > 1e-6)
        })
        .map(|&(n, _)| n)
        .collect();
    // The force and moment equations, not the kinematics.
    assert!(changed.contains(&"q"), "{changed:?}");
    assert!(
        changed
            .iter()
            .all(|n| ["u", "w", "q", "v", "p", "r"].contains(n)),
        "{changed:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn refusals() {
    let dir = temp("refusals");
    let f = dir.join("plane.sys");
    let f = f.to_str().unwrap();
    let p = sample("plane.avl");
    std::fs::write(f, "old").unwrap();
    let out = volar(&["modes", &p, "--system", f]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("volar modes: {f} exists; add --force to replace it\n")
    );
    assert_eq!(std::fs::read(f).unwrap(), b"old");
    let out = volar(&["modes", &p, "-q", "--system", f, "--force"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(read_sys_text(&std::fs::read_to_string(f).unwrap()).is_ok());
    let missing = dir.join("no-folder").join("x.sys");
    let out = volar(&["modes", &p, "-q", "--system", missing.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"");
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .starts_with(&format!("volar modes: can't write {}: ", missing.display()))
    );
    let frames = dir.join("frames");
    let out = volar(&[
        "modes",
        &p,
        "--system",
        f,
        "--animate",
        frames.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!frames.exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// T2773: bd2's seven cases move the CG, and AVL keeps the first case's body
/// setup: the program's systems of all of them, and of case 7 alone, are
/// those of the recorded MODE session (tests/data/modes/bd2-s).
#[test]
fn cases_with_a_body_follow_avls_session() {
    let dir = temp("bodies");
    let log = std::fs::read_to_string(workspace_root().join("tests/data/modes/bd2-s.log")).unwrap();
    // The 14 lines of AVL's blocks: `S` then `SC`, case by case.
    let lines: Vec<&str> = log.split_inclusive('\n').collect();
    let blocks: Vec<String> = (1..lines.len())
        .filter(|&i| lines[i].starts_with("      u         w "))
        .map(|i| lines[i - 1..i + 13].concat())
        .collect();
    assert_eq!(blocks.len(), 14);
    for (options, first) in [(&[][..], 0), (&["--approximate"], 1)] {
        let (all, _) = system(&dir, "bd2.avl", options);
        let ours: Vec<&str> = all.split_inclusive('\n').collect();
        assert_eq!(ours.len(), 7 * 15);
        for (k, block) in ours.chunks(15).enumerate() {
            let at = format!("bd2 {options:?} case {}", k + 1);
            assert_eq!(block[0], format!(" Run case  {}...\n", k + 1));
            compare(&blocks[2 * k + first], &block[1..].concat(), &at);
        }
        let (seventh, _) = system(&dir, "bd2.avl", &[options, &["--case", "7"]].concat());
        assert_eq!(seventh, ours[6 * 15 + 1..].concat());
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// T2772: AVL's `S` writes the system of the state a failed trim left
/// (plane-sfail-s.sys: plane with its controls fixed and Cm -1.41); VOLAR's
/// program has no such matrices and says so when it writes the file.
#[test]
fn a_failed_trim_has_no_matrices() {
    let dir = temp("sfail");
    let run = std::fs::read_to_string(runs_dir().join("plane.run")).unwrap();
    let mut run = run.replace("\r\n", "\n");
    for (old, new) in [
        ("CL          =  0.390510", "Cm pitchmom =  -1.41000"),
        (
            "aileron      ->  Cl roll mom",
            "aileron      ->  aileron    ",
        ),
        (
            "elevator     ->  Cm pitchmom",
            "elevator     ->  elevator   ",
        ),
        (
            "rudder       ->  Cn yaw  mom",
            "rudder       ->  rudder     ",
        ),
    ] {
        assert_eq!(run.matches(old).count(), 1, "{old}");
        run = run.replace(old, new);
    }
    std::fs::write(dir.join("fail.run"), run).unwrap();
    let avl = runs_dir().join("plane.avl");
    let (run, sys) = (dir.join("fail.run"), dir.join("fail.sys"));
    let shown = |p: &Path| p.to_str().unwrap().to_string();
    let (avl, run, sys) = (shown(&avl), shown(&run), shown(&sys));
    let skipped = format!("volar modes: run case 1 of {run}: Trim convergence failed\n");
    let note = format!(
        "volar modes: {sys} has no matrices of run case 1 (AVL's S command writes those of the state \
         the failed trim left)\n"
    );
    for (options, err) in [
        (&["--system", &sys][..], skipped.clone() + &note),
        (
            &["--system", &sys, "--force", "--table"],
            skipped.clone() + &note,
        ),
        (&[], skipped.clone()),
        (&["--system", &sys, "--force", "--json"], String::new()),
    ] {
        let mut args = vec!["modes", &avl, "--run", &run];
        args.extend(options);
        let out = volar(&args);
        assert_eq!(out.status.code(), Some(1), "{options:?}");
        assert_eq!(String::from_utf8(out.stderr).unwrap(), err, "{options:?}");
        assert_eq!(std::fs::read(&sys).unwrap(), b"", "{options:?}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
