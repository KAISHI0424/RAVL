//! T738: `volar trim FILE.avl [--case N]` runs AVL's Newton loop (EXEC,
//! as OPER's X command does, also on a case that needs no trim) and
//! prints its iteration listing and the total forces (FT).
//!
//! - plane's case 1 (alpha by CL, elevator by Cm), bd's case 2 (10 degree
//!   bank, the turn's rates set) and test's direct case 1: the output is
//!   `trim_listing` of `exec`'s steps and `SolvedState`'s FT text of its
//!   state, built in this process, byte for byte; the converged alpha is
//!   AVL's (its `ft` reference file) within 1e-8 degrees and CL within
//!   1e-10.
//! - `--case all` is each case's output in order.
//! - A case that can't trim (circle with CL 9): AVL's message after
//!   `volar trim: run case N of X.run: `, no output, exit 1.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::{
    AxisOptions, Listing, Session, SolvedState, TRIM_ITERATIONS, case_constraints, exec,
    trim_listing,
};
use volar_geom::mesh::Mesh;
use volar_testdata::{reference_case, runs_dir};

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

/// `volar trim`'s output of run case `k` of `name` as built in this
/// process, with the converged alpha (degrees) and CL.
fn in_process(dir: &Path, name: &str, k: usize) -> (String, f64, f64, usize) {
    let path = dir.join(format!("{name}.avl"));
    let case = volar_io::case::load(&path).unwrap();
    let file = &case.avl;
    let bytes = std::fs::read(&path).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let mesh = Mesh::from_avl(file, dir, latin1).unwrap();
    let axes = AxisOptions::default();
    let n = file.control_names().len();
    let rc = case_constraints(&case.run, &file.header, n, k - 1).unwrap();
    let t = exec(
        file,
        &mesh,
        &rc.icon,
        &rc.conval,
        &Session::new().start(&rc, n),
        &vec![0.0; mesh.n_designs],
        TRIM_ITERATIONS,
        axes,
        rc.xyz_ref,
    )
    .unwrap();
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &t.point,
        solution: &t.solution,
        run_case: k - 1,
        axes,
    };
    let ft = state.text(Listing::Ft);
    let listing =
        String::from_utf8_lossy(&trim_listing(&file.control_name_bytes(), &t.steps)).into_owned();
    let cl = volar_aero::total_force_values(
        &t.point,
        &t.solution,
        volar_aero::references(&file.header),
        axes,
    )
    .cl;
    (listing + &ft, t.point.alpha.to_degrees(), cl, t.steps.len())
}

#[test]
fn trimmed_banked_and_direct_cases() {
    let dir = runs_dir();
    let mut steps = Vec::new();
    for (name, k) in [("plane", 1), ("bd", 2), ("test", 1)] {
        let file = format!("{name}.avl");
        let out = volar(&dir, &["trim", &file, "--case", &k.to_string()]);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        assert_eq!(text(&out.stderr), "", "{name}");
        let (want, alpha, cl, n) = in_process(&dir, name, k);
        let got = text(&out.stdout);
        assert_eq!(got, want, "{name} case {k}");
        assert!(got.starts_with(" iter d(alpha)   d(beta)"), "{name}");
        let ft = &reference_case(name).unwrap().forces[k - 1];
        let avl_alpha = ft.scalar("Alpha").unwrap();
        assert!(
            (alpha - avl_alpha).abs() < 1e-8,
            "{name}: {alpha} vs {avl_alpha}"
        );
        let avl_cl = ft.scalar("CLtot").unwrap();
        assert!((cl - avl_cl).abs() < 1e-10, "{name}: {cl} vs {avl_cl}");
        steps.push(n);
    }
    // EXEC's steps: plane and bd converge in a few, the direct case in one.
    assert_eq!(steps, [3, 4, 1]);
}

#[test]
fn every_case_in_order() {
    let dir = runs_dir();
    let all = volar(&dir, &["trim", "vanilla.avl", "--case", "all"]);
    assert_eq!(all.status.code(), Some(0), "{}", text(&all.stderr));
    let mut each = String::new();
    for k in 1..=5 {
        let out = volar(&dir, &["trim", "vanilla.avl", "--case", &k.to_string()]);
        assert_eq!(out.status.code(), Some(0));
        each += &text(&out.stdout);
    }
    assert_eq!(text(&all.stdout), each);
    assert_eq!(each.matches(" iter d(alpha)").count(), 5);
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-trim-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::copy(runs_dir().join("circle.avl"), d.join("circle.avl")).unwrap();
    d
}

#[test]
fn a_case_that_cant_trim() {
    let dir = scratch("cl9");
    let run = std::fs::read_to_string(runs_dir().join("circle.run"))
        .unwrap()
        .replace("\r\n", "\n");
    let line = " alpha        ->  alpha       =   5.72958    \n";
    assert!(run.contains(line));
    std::fs::write(
        dir.join("circle.run"),
        run.replace(line, " alpha        ->  CL          =   9.00000    \n"),
    )
    .unwrap();
    let out = volar(&dir, &["trim", "circle.avl"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let err = text(&out.stderr);
    assert!(
        err.starts_with(
            "volar trim: run case 1 of circle.run: Cannot trim.  Alpha too large.  a =   "
        ),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}
