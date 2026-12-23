//! T748: `volar solve --listing CMD` prints any of AVL's twelve listings of
//! the solved case (`ft`, `st`, `sm`, `sb`, `fn`, `fs`, `fsb`, `fe`, `fb`,
//! `hm`, `cn`, `vm`) through volar-aero's `SolvedState`.
//!
//! - vanilla's case 1 (trimmed by VOLAR from a fresh session, T759) and
//!   test's case 1 (direct): each of the twelve equals
//!   `SolvedState::text` built in this process from the same solve, byte
//!   for byte (volar-aero's own tests check those against AVL's files).
//! - The same text as the other commands: `ft` is `volar solve`'s, `st`,
//!   `sm` and `sb` are `volar derivs`'s (plain, `--mixed`, `--body`), `hm`
//!   is `volar hinge`'s, and `ft fn fs fe fb` together are `volar solve
//!   --surfaces --strips --elements --bodies`; repeated `--listing`s
//!   print in the order given.
//! - An unknown name lists the valid ones (clap's message, exit code 2);
//!   `--listing` can't go with `--json` or the text-listing flags.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_aero::{
    AxisOptions, Listing, Session, SolvedState, TRIM_ITERATIONS, case_constraints, exec,
    operating_point, solve,
};
use volar_geom::mesh::Mesh;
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

/// The twelve listings of run case 1 of `name`, as `SolvedState` builds
/// them from a fresh solve (or EXEC's trim) in this process.
fn in_process(dir: &Path, name: &str) -> Vec<String> {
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
    Listing::ALL.iter().map(|l| state.text(*l)).collect()
}

#[test]
fn all_twelve_equal_solved_states() {
    let dir = runs_dir();
    let mut bytes = 0;
    for name in ["vanilla", "test"] {
        let file = format!("{name}.avl");
        let want = in_process(&dir, name);
        for (l, w) in Listing::ALL.iter().zip(&want) {
            let got = stdout(&dir, &["solve", &file, "--listing", l.command()]);
            assert!(!got.is_empty(), "{name} {}", l.command());
            assert_eq!(&got, w, "{name} {}", l.command());
            bytes += got.len();
        }
        // The other commands print the same text.
        let ft = &want[0];
        assert_eq!(&stdout(&dir, &["solve", &file]), ft, "{name}");
        assert_eq!(&stdout(&dir, &["derivs", &file]), &want[1], "{name}");
        assert_eq!(
            &stdout(&dir, &["derivs", &file, "--mixed"]),
            &want[2],
            "{name}"
        );
        assert_eq!(
            &stdout(&dir, &["derivs", &file, "--body"]),
            &want[3],
            "{name}"
        );
        assert_eq!(&stdout(&dir, &["hinge", &file]), &want[9], "{name}");
        let every = stdout(
            &dir,
            &[
                "solve",
                &file,
                "--surfaces",
                "--strips",
                "--elements",
                "--bodies",
            ],
        );
        let listed = stdout(
            &dir,
            &[
                "solve",
                &file,
                "--listing=ft",
                "--listing=fn",
                "--listing=fs",
                "--listing=fe",
                "--listing=fb",
            ],
        );
        assert_eq!(every, listed, "{name}");
        assert_eq!(
            listed,
            [0, 4, 5, 7, 8].map(|k| want[k].as_str()).concat(),
            "{name}"
        );
        // In the order given.
        let two = stdout(&dir, &["solve", &file, "--listing=vm", "--listing=ft"]);
        assert_eq!(two, want[11].clone() + ft, "{name}");
    }
    eprintln!("{bytes} bytes");
    // Fixed-width text: the size holds wherever the math library rounds
    // like glibc (AVL's reference platform).
    if volar_testdata::GLIBC_MATH {
        assert_eq!(bytes, 181_836);
    } else {
        assert!(bytes > 180_000, "{bytes}");
    }
}

#[test]
fn unknown_names_and_conflicts() {
    let dir = runs_dir();
    let out = volar(&dir, &["solve", "test.avl", "--listing", "xx"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "error: invalid value 'xx' for '--listing <CMD>'\n  [possible values: ft, st, sm, sb, \
         fn, fs, fsb, fe, fb, hm, cn, vm]\n\nFor more information, try '--help'.\n"
    );
    // Upper case is not a listing name either.
    let out = volar(&dir, &["solve", "test.avl", "--listing", "FT"]);
    assert_eq!(out.status.code(), Some(2));
    for other in [
        "--json",
        "--surfaces",
        "--strips",
        "--elements",
        "--bodies",
        "--trace",
    ] {
        let out = volar(&dir, &["solve", "test.avl", "--listing=ft", other]);
        assert_eq!(out.status.code(), Some(2), "{other}");
        assert!(
            text(&out.stderr)
                .starts_with("error: the argument '--listing <CMD>' cannot be used with"),
            "{other}: {}",
            text(&out.stderr)
        );
    }
}
