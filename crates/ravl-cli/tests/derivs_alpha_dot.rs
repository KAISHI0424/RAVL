//! T1106: `ravl derivs --alpha-dot` prints RAVL's alpha-dot block (with
//! its beta-dot column, T1110) after the ST listing of each solved case.
//!
//! - plane's case 1 (trimmed from a fresh session, as OPER's first `X`):
//!   the output is the plain `ravl derivs` output followed by the block,
//!   and the block equals the one OPER's `ST` prints with the `O` menu's
//!   `AD` switch on (`ravl replay`, T1063) byte for byte.
//! - vanilla `--case all`: one block per solved case, each right after its
//!   case's ST listing.
//! - `--alpha-dot` with `--body` or `--mixed` is refused (exit code 2,
//!   nothing on stdout).
//! - T1115: with `--json`, each case's `alpha_dot` holds the block's
//!   twelve numbers, each equal to the text's to its printed digits and to
//!   `operx::alpha_dot_columns` of the library's derivatives bit for bit;
//!   the rest of the JSON is the plain one.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use ravl_testdata::runs_dir;

const HEAD: &str = "\n RAVL: alpha-dot and beta-dot derivatives (lagged wake, not in AVL)...\n";

fn ravl(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// `ravl` with `args`: exit code 0, nothing on stderr, stdout.
fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = ravl(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    assert_eq!(text(&out.stderr), "", "{args:?}");
    text(&out.stdout)
}

#[test]
fn plane_block_equals_opers() {
    let dir = runs_dir();
    let plain = stdout(&dir, &["derivs", "plane.avl"]);
    let with = stdout(&dir, &["derivs", "plane.avl", "--alpha-dot"]);
    let block = with.strip_prefix(&plain).expect("the plain output first");
    assert!(block.starts_with(HEAD), "{block}");
    assert_eq!(block.lines().count(), 11, "{block}");
    // OPER: O, AD on, X, ST to the screen, leave; then quit.
    let keys = std::env::temp_dir().join(format!("ravl-derivs-ad-{}.keys", std::process::id()));
    std::fs::write(&keys, "oper\no\nad\n\nx\nst\n\n\nquit\n").unwrap();
    let replay = stdout(&dir, &["replay", "plane.avl", keys.to_str().unwrap()]);
    let start = replay.find(HEAD).expect("OPER's block");
    let end = start + replay[start..].find("\n\n Operation").expect("the menu") + 1;
    assert_eq!(&replay[start..end], block);
    std::fs::remove_file(keys).unwrap();
}

#[test]
fn every_case_gets_its_block() {
    let dir = runs_dir();
    let with = stdout(
        &dir,
        &["derivs", "vanilla.avl", "--case", "all", "--alpha-dot"],
    );
    let listings = with.matches(" Stability-axis derivatives...").count();
    assert!(listings > 1, "{with}");
    assert_eq!(with.matches(HEAD).count(), listings);
    // Each block follows its case's spiral line and precedes the next
    // case's head.
    for (k, _) in with.match_indices(HEAD) {
        let before = &with[..k];
        let last_st = before.rfind(" Stability-axis derivatives...").unwrap();
        assert!(!before[last_st..].contains("RAVL"), "one block per ST");
    }
}

#[test]
fn refused_with_other_listings() {
    let dir = runs_dir();
    for other in ["--body", "--mixed"] {
        let out = ravl(&dir, &["derivs", "plane.avl", "--alpha-dot", other]);
        assert_eq!(out.status.code(), Some(2), "{other}");
        assert_eq!(text(&out.stdout), "", "{other}");
        assert!(
            text(&out.stderr).starts_with("error: the argument '--alpha-dot' cannot be used with"),
            "{other}: {}",
            text(&out.stderr)
        );
    }
}

#[test]
fn json_holds_the_block() {
    use ravl_aero::lag::{alpha_dot_derivatives, beta_dot_derivatives};
    use ravl_aero::{AxisOptions, Prepared, TRIM_ITERATIONS};
    let dir = runs_dir();
    let out = stdout(&dir, &["derivs", "plane.avl", "--alpha-dot", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let plain: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &["derivs", "plane.avl", "--json"])).unwrap();
    let mut without = v.clone();
    let ad = without["cases"][0]
        .as_object_mut()
        .unwrap()
        .remove("alpha_dot")
        .expect("alpha_dot");
    assert_eq!(without, plain);
    let names: Vec<String> = ["ad", "bd"]
        .iter()
        .flat_map(|t| {
            ["CL", "CY", "CD", "Cl", "Cm", "Cn"]
                .iter()
                .map(move |q| format!("{q}{t}"))
        })
        .collect();
    assert_eq!(ad.as_object().unwrap().len(), 12);
    // The text's numbers, as printed.
    let text = stdout(&dir, &["derivs", "plane.avl", "--alpha-dot"]);
    let block = &text[text.find(HEAD).unwrap()..];
    for name in &names {
        let at = block.find(&format!("{name} =")).unwrap() + name.len() + 2;
        let printed: f64 = block[at..at + 11].trim().parse().unwrap();
        let got = ad[name].as_f64().unwrap();
        assert_eq!(format!("{got:11.6}"), format!("{printed:11.6}"), "{name}");
    }
    // The library's at the trimmed state, bit for bit.
    let case = ravl_io::case::load(&dir.join("plane.avl")).unwrap();
    let mesh = ravl_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let c = ravl_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let t = ravl_aero::Session::new()
        .exec(
            &case.avl,
            &mesh,
            &c,
            &deldes,
            TRIM_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap();
    let p = &t.point;
    let at = Prepared::new(&case.avl, &mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
    let a = alpha_dot_derivatives(&at, &case.avl, &mesh, p, &deldes).unwrap();
    let b = beta_dot_derivatives(&at, &case.avl, &mesh, p, &deldes).unwrap();
    let cols = ravl_aero::operx::alpha_dot_columns(&a, &b, p.alpha, AxisOptions::default().dir());
    for (name, want) in names.iter().zip(cols.iter().flatten()) {
        assert_eq!(
            ad[name].as_f64().unwrap().to_bits(),
            want.to_bits(),
            "{name}"
        );
    }
}
