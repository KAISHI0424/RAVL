//! T901: `volar derivs --mrf FILE` also writes AVL's machine-readable file
//! of the listing it prints: ST (MRFTOT's stability derivatives), SB with
//! `--body`, SM with `--mixed`.
//!
//! - vanilla's case 1 (trimmed by VOLAR from a fresh session) and test's
//!   case 1 (direct): for each kind the file equals `SolvedState::mrf`
//!   built in this process byte for byte; stdout is the plain
//!   `volar derivs` listing.
//! - vanilla, plane, bd, b737 and supra at AVL's state (the T381
//!   overrides from AVL's full-precision `st-1.txt`): each file agrees
//!   with AVL's `st-1.txt`, `sb-1.txt` and `sm-1.txt` through
//!   `volar diff-mrf --tol 1e-10`.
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
        "volar-derivs-mrf-{}-{tag}.txt",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_file(&p);
    p
}

/// `volar derivs` with `args` and `--mrf` into a scratch file: (stdout,
/// the file).
fn derivs_mrf(dir: &Path, tag: &str, args: &[&str]) -> (String, String) {
    let out_file = scratch(tag);
    let mrf = format!("--mrf={}", out_file.display());
    let mut all = vec!["derivs"];
    all.extend_from_slice(args);
    all.push(&mrf);
    let out = volar(dir, &all);
    assert_eq!(out.status.code(), Some(0), "{all:?}: {}", text(&out.stderr));
    assert_eq!(text(&out.stderr), "", "{all:?}");
    let file = std::fs::read_to_string(&out_file).unwrap();
    std::fs::remove_file(&out_file).unwrap();
    (text(&out.stdout), file)
}

/// Run case 1 of `name`'s `which` MRF file as `SolvedState` builds it from a
/// fresh solve (or EXEC's trim) in this process.
fn in_process(dir: &Path, name: &str, which: Listing) -> String {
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
    state.mrf(which).unwrap()
}

/// The three kinds: (`derivs` flag, listing, AVL's MRF first line,
/// reference file stem).
const KINDS: [(Option<&str>, Listing, &str, &str); 3] = [
    (None, Listing::St, "DERMATS\n", "st"),
    (Some("--body"), Listing::Sb, "DERMATB\n", "sb"),
    (Some("--mixed"), Listing::Sm, "DERMATM\n", "sm"),
];

#[test]
fn files_equal_the_writers() {
    let dir = runs_dir();
    for name in ["vanilla", "test"] {
        let file = format!("{name}.avl");
        for (flag, which, header, stem) in KINDS {
            let mut args = vec![file.as_str()];
            args.extend(flag);
            let (stdout, mrf) = derivs_mrf(&dir, &format!("{name}-{stem}"), &args);
            assert!(mrf.starts_with(header), "{name} {stem}");
            assert_eq!(mrf, in_process(&dir, name, which), "{name} {stem}");
            let mut plain = vec!["derivs"];
            plain.extend_from_slice(&args);
            assert_eq!(stdout, text(&volar(&dir, &plain).stdout), "{name} {stem}");
        }
    }
}

/// AVL's reference file of `stem` for run case 1 of `name`.
fn reference(name: &str, stem: &str) -> PathBuf {
    let top = outputs_dir().join(format!("{name}/{stem}-1.txt"));
    if top.is_file() {
        top
    } else {
        outputs_dir().join(format!("{name}/mrf/{stem}-1.txt"))
    }
}

#[test]
fn samples_at_avls_state() {
    let dir = runs_dir();
    let mut files = 0;
    for name in ["vanilla", "plane", "bd", "b737", "supra"] {
        let st = &reference_case(name).unwrap().stability[0];
        let mut state = vec![
            format!("--alpha={:e}", st.scalar("Alpha").unwrap()),
            format!("--beta={:e}", st.scalar("Beta").unwrap()),
        ];
        for (c, v) in &st.controls {
            state.push(format!("--control={c}={v:e}"));
        }
        let file = format!("{name}.avl");
        for (flag, _, _, stem) in KINDS {
            let mut args = vec![file.as_str()];
            args.extend(flag);
            args.extend(state.iter().map(String::as_str));
            let (_, got) = derivs_mrf(&dir, &format!("{name}-{stem}-avl"), &args);
            let ours = scratch(&format!("{name}-{stem}-ours"));
            std::fs::write(&ours, got).unwrap();
            let avl = reference(name, stem);
            let d = volar(
                &dir,
                &[
                    "diff-mrf",
                    ours.to_str().unwrap(),
                    avl.to_str().unwrap(),
                    "--tol=1e-10",
                ],
            );
            assert_eq!(
                d.status.code(),
                Some(0),
                "{name} {stem}: {}{}",
                text(&d.stdout),
                text(&d.stderr)
            );
            std::fs::remove_file(&ours).unwrap();
            files += 1;
        }
    }
    assert_eq!(files, 15);
}

#[test]
fn every_case_and_refusals() {
    let dir = runs_dir();
    let (all_out, all) = derivs_mrf(&dir, "all", &["vanilla.avl", "--body", "--case", "all"]);
    let (mut each_out, mut each) = (String::new(), String::new());
    for k in ["1", "2", "3", "4", "5"] {
        let (o, f) = derivs_mrf(&dir, k, &["vanilla.avl", "--body", "--case", k]);
        each_out += &o;
        each += &f;
    }
    assert_eq!(all, each);
    assert_eq!(all_out, each_out);
    assert_eq!(all.matches("VERSION 1.0\n").count(), 5);
    let missing = std::env::temp_dir()
        .join(format!(
            "volar-derivs-mrf-{}-no-such-folder",
            volar_testdata::test_id()
        ))
        .join("st.txt");
    let mrf = format!("--mrf={}", missing.display());
    let out = volar(&dir, &["derivs", "test.avl", &mrf]);
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(
        err.starts_with(&format!(
            "volar derivs: can't write {}: ",
            missing.display()
        )),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    let out = volar(&dir, &["derivs", "test.avl", "--json", "--mrf=x.txt"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stdout).is_empty());
}
