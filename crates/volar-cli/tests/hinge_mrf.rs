//! T900: `volar hinge --mrf FILE` also writes AVL's machine-readable HM
//! file (MRFHINGE).
//!
//! - vanilla's case 1 (trimmed by VOLAR from a fresh session) and test's
//!   case 1 (direct): the file equals `SolvedState::mrf(Hm)` built in this
//!   process byte for byte with glibc (1e-12 of the file's largest number
//!   elsewhere; volar-aero's `hinge_moments_mrf`); stdout is the plain
//!   `volar hinge` table.
//! - vanilla, plane, bd, b737 and supra at AVL's state (the T381
//!   overrides from AVL's `ft-1.txt`): the file has the text and layout of
//!   AVL's `mrf/hm-1.txt`, each hinge moment within 1e-10 of itself,
//!   except where AVL's is rounding noise (below 1e-10 of the file's
//!   largest), where only the control's name and the layout must agree.
//! - `--case all` writes every case's file in order; an unwritable path
//!   gives the exact message and exit code 1; `--json` can't go with it.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::{
    AxisOptions, Listing, Session, SolvedState, TRIM_ITERATIONS, case_constraints, exec,
    operating_point, solve,
};
use volar_geom::mesh::Mesh;
use volar_testdata::{outputs_dir, reference_case, runs_dir};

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

/// A scratch file path for this test, removed first.
fn scratch(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "volar-hinge-mrf-{}-{tag}.txt",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_file(&p);
    p
}

/// `volar hinge` with `args` and `--mrf` into a scratch file: (stdout,
/// the file).
fn hinge_mrf(dir: &Path, tag: &str, args: &[&str]) -> (String, String) {
    let out_file = scratch(tag);
    let mrf = format!("--mrf={}", out_file.display());
    let mut all = vec!["hinge"];
    all.extend_from_slice(args);
    all.push(&mrf);
    let out = volar(dir, &all);
    assert_eq!(out.status.code(), Some(0), "{all:?}: {}", text(&out.stderr));
    assert_eq!(text(&out.stderr), "", "{all:?}");
    let file = std::fs::read_to_string(&out_file).unwrap();
    std::fs::remove_file(&out_file).unwrap();
    (text(&out.stdout), file)
}

/// Run case 1 of `name`'s HM MRF file as `SolvedState` builds it from a
/// fresh solve (or EXEC's trim) in this process.
fn in_process(dir: &Path, name: &str) -> String {
    let path = dir.join(format!("{name}.avl"));
    let case = volar_io::case::load(&path).unwrap();
    let file = &case.avl;
    let bytes = std::fs::read(&path).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let mesh = Mesh::from_avl(file, dir, latin1).unwrap();
    let axes = AxisOptions::default();
    let n = file.control_names().len();
    let deldes = vec![0.0; mesh.n_designs];
    let (point, solution) = match operating_point(&case.run, &file.header, n, 0, axes) {
        Ok(point) => {
            let solution = solve(file, &mesh, &point, &deldes).unwrap();
            (point, solution)
        }
        Err(volar_aero::DirectError::Trimmed { .. }) => {
            let rc = case_constraints(&case.run, &file.header, n, 0).unwrap();
            let start = Session::new().start(&rc, n);
            let t = exec(
                file,
                &mesh,
                &rc.icon,
                &rc.conval,
                &start,
                &deldes,
                TRIM_ITERATIONS,
                axes,
                rc.xyz_ref,
            )
            .unwrap();
            (t.point, t.solution)
        }
        Err(e) => panic!("{name}: {e}"),
    };
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &point,
        solution: &solution,
        run_case: 0,
        axes,
    };
    state.mrf(Listing::Hm).unwrap()
}

/// The CLI's file against the in-process writer's: byte for byte with
/// glibc's math library; elsewhere (CLAUDE.md, Kaishi 2026-12-07) the same
/// words and layout with each number within 1e-12 of the file's largest
/// (macOS differed in the last digit and in 1e-18 noise on vanilla).
fn same_file(got: &str, want: &str, name: &str) {
    let Some(tol) = volar_testdata::exact_match_tol() else {
        assert_eq!(got, want, "{name}");
        return;
    };
    let num = |t: &str| t.parse::<f64>().ok();
    let peak = want
        .split_whitespace()
        .filter_map(num)
        .fold(0.0f64, |a, x| a.max(x.abs()));
    let (g, w): (Vec<&str>, Vec<&str>) = (got.lines().collect(), want.lines().collect());
    assert_eq!(g.len(), w.len(), "{name}: line count");
    for (k, (gl, wl)) in g.iter().zip(&w).enumerate() {
        assert_eq!(gl.len(), wl.len(), "{name}: line {}", k + 1);
        let (gt, wt): (Vec<&str>, Vec<&str>) = (
            gl.split_whitespace().collect(),
            wl.split_whitespace().collect(),
        );
        assert_eq!(gt.len(), wt.len(), "{name}: line {}", k + 1);
        for (a, b) in gt.iter().zip(&wt) {
            match (num(a), num(b)) {
                (Some(x), Some(y)) => assert!(
                    (x - y).abs() <= tol * peak,
                    "{name}: line {}: {a} vs {b}",
                    k + 1
                ),
                _ => assert_eq!(a, b, "{name}: line {}", k + 1),
            }
        }
    }
}

#[test]
fn files_equal_the_writers() {
    let dir = runs_dir();
    for name in ["vanilla", "test"] {
        let file = format!("{name}.avl");
        let (stdout, mrf) = hinge_mrf(&dir, &format!("own-{name}"), &[&file]);
        assert!(mrf.starts_with("HINGE\nVERSION 1.0\n"), "{name}");
        same_file(&mrf, &in_process(&dir, name), name);
        let plain = volar(&dir, &["hinge", &file]);
        assert_eq!(stdout, text(&plain.stdout), "{name}");
    }
}

/// Control lines within 1e-10 of AVL's, and noise lines, over the five
/// samples at AVL's state (with glibc).
const LINES: (usize, usize) = (9, 9);

#[test]
fn samples_at_avls_state() {
    let dir = runs_dir();
    let (mut close, mut noisy) = (0, 0);
    for name in ["vanilla", "plane", "bd", "b737", "supra"] {
        let ft = &reference_case(name).unwrap().forces[0];
        let mut state = vec![
            format!("--alpha={:e}", ft.scalar("Alpha").unwrap()),
            format!("--beta={:e}", ft.scalar("Beta").unwrap()),
        ];
        for (c, v) in &ft.controls {
            state.push(format!("--control={c}={v:e}"));
        }
        let file = format!("{name}.avl");
        let mut args = vec![file.as_str()];
        args.extend(state.iter().map(String::as_str));
        // Its own scratch name: the tests run in parallel in one process.
        let (_, got) = hinge_mrf(&dir, &format!("ref-{name}"), &args);
        let want = std::fs::read_to_string(outputs_dir().join(format!("{name}/mrf/hm-1.txt")))
            .unwrap()
            .replace("\r\n", "\n");
        let (g, w): (Vec<&str>, Vec<&str>) = (got.lines().collect(), want.lines().collect());
        assert_eq!(g.len(), w.len(), "{name}");
        assert_eq!(g.len(), 5 + ft.controls.len(), "{name}");
        assert_eq!(g[..5], w[..5], "{name}");
        let chinge = |l: &str| -> f64 { l.split_whitespace().next().unwrap().parse().unwrap() };
        let peak = w[5..].iter().fold(0.0f64, |m, l| m.max(chinge(l).abs()));
        assert!(peak > 0.0, "{name}");
        for (k, (a, b)) in g.iter().zip(&w).enumerate().skip(5) {
            let at = format!("{name} line {}", k + 1);
            // The name and the label: everything after the number.
            assert_eq!(a.len(), b.len(), "{at}");
            assert_eq!(a[23..], b[23..], "{at}");
            let (x, y) = (chinge(a), chinge(b));
            if y.abs() < 1e-10 * peak {
                assert!(x.abs() < 1e-10 * peak, "{at}: {x:e} vs {y:e}");
                noisy += 1;
            } else {
                assert!((x - y).abs() <= 1e-10 * y.abs(), "{at}: {x:e} vs {y:e}");
                close += 1;
            }
        }
    }
    eprintln!("{close} control lines within 1e-10, {noisy} noise lines");
    assert_eq!(close + noisy, LINES.0 + LINES.1);
    if volar_testdata::GLIBC_MATH {
        assert_eq!((close, noisy), LINES);
    }
}

#[test]
fn every_case_and_refusals() {
    let dir = runs_dir();
    let (all_out, all) = hinge_mrf(&dir, "case-all", &["vanilla.avl", "--case", "all"]);
    let (mut each_out, mut each) = (String::new(), String::new());
    for k in ["1", "2", "3", "4", "5"] {
        let (o, f) = hinge_mrf(&dir, &format!("case-{k}"), &["vanilla.avl", "--case", k]);
        each_out += &o;
        each += &f;
    }
    assert_eq!(all, each);
    assert_eq!(all_out, each_out);
    assert_eq!(all.matches("HINGE\nVERSION 1.0\n").count(), 5);
    let missing = std::env::temp_dir()
        .join(format!(
            "volar-hinge-mrf-{}-no-such-folder",
            volar_testdata::test_id()
        ))
        .join("hm.txt");
    let mrf = format!("--mrf={}", missing.display());
    let out = volar(&dir, &["hinge", "test.avl", &mrf]);
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(
        err.starts_with(&format!("volar hinge: can't write {}: ", missing.display())),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    let out = volar(&dir, &["hinge", "test.avl", "--json", "--mrf=x.txt"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stdout).is_empty());
}
