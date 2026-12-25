//! T1106: `volar derivs --alpha-dot` prints VOLAR's alpha-dot block (with
//! its beta-dot column, T1110) after the ST listing of each solved case.
//!
//! - plane's case 1 (trimmed from a fresh session, as OPER's first `X`):
//!   the output is the plain `volar derivs` output followed by the block,
//!   and the block equals the one OPER's `ST` prints with the `O` menu's
//!   `AD` switch on (`volar replay`, T1063) byte for byte.
//! - vanilla `--case all`: one block per solved case, each right after its
//!   case's ST listing.
//! - `--alpha-dot` with `--body` or `--mixed` is refused (exit code 2,
//!   nothing on stdout).
//! - T1115: with `--json`, each case's `alpha_dot` holds the block's
//!   twelve numbers, each equal to the text's to its printed digits and to
//!   `operx::alpha_dot_columns` of the library's derivatives bit for bit;
//!   the rest of the JSON is the plain one.
//! - T1315: `--lag x` is the default output byte for byte; `--lag along`
//!   prints the library's along-the-flow derivatives (heading naming it),
//!   bit for bit in the JSON; `--lag` without `--alpha-dot` or with an
//!   unknown axis exits 2.
//! - T1331: `--lag-pairs Wing:Stab,Wing:Fin` on b737 (one COMPONENT, so
//!   no lag terms without it) prints the library's
//!   `alpha_dot_derivatives_with` / `beta_dot_derivatives_with` on the
//!   named pairs (heading naming them), bit for bit in the JSON; an
//!   unknown name is the library's error (exit 1), a malformed pair, a
//!   missing `--alpha-dot` or `--lag along` with it exit 2.
//! - T1336: the JSON names the lag model at the top (`"lag": "along"`,
//!   or `"lag": "pairs"` with `lag_pairs`), nothing without the options;
//!   with plane's equivalent pairs the rest is the plain JSON byte for
//!   byte.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::runs_dir;

const HEAD: &str = "\n VOLAR: alpha-dot and beta-dot derivatives (lagged wake, not in AVL)...\n";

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

#[test]
fn plane_block_equals_opers() {
    let dir = runs_dir();
    let plain = stdout(&dir, &["derivs", "plane.avl"]);
    let with = stdout(&dir, &["derivs", "plane.avl", "--alpha-dot"]);
    let block = with.strip_prefix(&plain).expect("the plain output first");
    assert!(block.starts_with(HEAD), "{block}");
    assert_eq!(block.lines().count(), 11, "{block}");
    // OPER: O, AD on, X, ST to the screen, leave; then quit.
    let keys = std::env::temp_dir().join(format!(
        "volar-derivs-ad-{}.keys",
        volar_testdata::test_id()
    ));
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
        assert!(!before[last_st..].contains("VOLAR"), "one block per ST");
    }
}

#[test]
fn refused_with_other_listings() {
    let dir = runs_dir();
    for other in ["--body", "--mixed"] {
        let out = volar(&dir, &["derivs", "plane.avl", "--alpha-dot", other]);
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
    use volar_aero::lag::{alpha_dot_derivatives, beta_dot_derivatives};
    use volar_aero::{AxisOptions, Prepared, TRIM_ITERATIONS};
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
    let case = volar_io::case::load(&dir.join("plane.avl")).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let c = volar_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let t = volar_aero::Session::new()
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
    let cols = volar_aero::operx::alpha_dot_columns(&a, &b, p.alpha, AxisOptions::default().dir());
    for (name, want) in names.iter().zip(cols.iter().flatten()) {
        assert_eq!(
            ad[name].as_f64().unwrap().to_bits(),
            want.to_bits(),
            "{name}"
        );
    }
}

// T1315: `--lag x|along`.

const HEAD_ALONG: &str = "\n VOLAR: alpha-dot and beta-dot derivatives (lagged wake along the freestream, not in AVL)...\n";

#[test]
fn lag_x_is_the_default() {
    let dir = runs_dir();
    let plain = stdout(&dir, &["derivs", "plane.avl", "--alpha-dot"]);
    let x = stdout(&dir, &["derivs", "plane.avl", "--alpha-dot", "--lag", "x"]);
    assert_eq!(x, plain);
}

#[test]
fn lag_along_uses_the_librarys_along_derivatives() {
    use volar_aero::lag::{alpha_dot_derivatives_along, beta_dot_derivatives_along};
    use volar_aero::{AxisOptions, Prepared, TRIM_ITERATIONS};
    let dir = runs_dir();
    let plain = stdout(&dir, &["derivs", "plane.avl", "--alpha-dot"]);
    let along = stdout(
        &dir,
        &["derivs", "plane.avl", "--alpha-dot", "--lag", "along"],
    );
    // Everything before the block is unchanged; the block names the axis.
    let k = plain.find(HEAD).unwrap();
    assert_eq!(&along[..k], &plain[..k]);
    let block = &along[k..];
    assert!(block.starts_with(HEAD_ALONG), "{block}");
    assert_eq!(block.lines().count(), 11);
    let v: serde_json::Value = serde_json::from_str(&stdout(
        &dir,
        &[
            "derivs",
            "plane.avl",
            "--alpha-dot",
            "--lag",
            "along",
            "--json",
        ],
    ))
    .unwrap();
    let ad = &v["cases"][0]["alpha_dot"];
    // The library's at the trimmed state, bit for bit in the JSON and to
    // the printed digits in the text.
    let case = volar_io::case::load(&dir.join("plane.avl")).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let c = volar_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let t = volar_aero::Session::new()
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
    assert!(p.alpha != 0.0, "a case where the axes differ");
    let at = Prepared::new(&case.avl, &mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
    let a = alpha_dot_derivatives_along(&at, &case.avl, &mesh, p, &deldes).unwrap();
    let b = beta_dot_derivatives_along(&at, &case.avl, &mesh, p, &deldes).unwrap();
    let cols = volar_aero::operx::alpha_dot_columns(&a, &b, p.alpha, AxisOptions::default().dir());
    let mut differs = false;
    for (col, tail) in cols.iter().zip(["ad", "bd"]) {
        for (q, want) in ["CL", "CY", "CD", "Cl", "Cm", "Cn"].iter().zip(col) {
            let name = format!("{q}{tail}");
            assert_eq!(
                ad[&name].as_f64().unwrap().to_bits(),
                want.to_bits(),
                "{name}"
            );
            let at = block.find(&format!("{name} =")).unwrap() + name.len() + 2;
            assert_eq!(&block[at..at + 11], format!("{want:11.6}"), "{name}");
            let x = plain.find(&format!("{name} =")).unwrap() + name.len() + 2;
            differs |= plain[x..x + 11] != block[at..at + 11];
        }
    }
    assert!(differs, "plane's numbers move with the lag axis");
}

#[test]
fn lag_needs_alpha_dot_and_a_known_axis() {
    let dir = runs_dir();
    let out = volar(&dir, &["derivs", "plane.avl", "--lag", "along"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
    assert!(
        text(&out.stderr).contains("--alpha-dot"),
        "{}",
        text(&out.stderr)
    );
    let out = volar(&dir, &["derivs", "plane.avl", "--alpha-dot", "--lag", "y"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
    assert!(
        text(&out.stderr).starts_with("error: invalid value 'y' for '--lag <AXIS>'"),
        "{}",
        text(&out.stderr)
    );
}

// T1331: `--lag-pairs`.

const HEAD_PAIRS: &str = "\n VOLAR: alpha-dot and beta-dot derivatives (lagged wake of the named pairs, not in AVL)...\n";

#[test]
fn lag_pairs_use_the_librarys_named_pairs() {
    use volar_aero::lag::{
        alpha_dot_derivatives_with, beta_dot_derivatives_with, lag_distances_named,
    };
    use volar_aero::{AxisOptions, Prepared, TRIM_ITERATIONS};
    let dir = runs_dir();
    let plain = stdout(&dir, &["derivs", "b737.avl", "--alpha-dot"]);
    let args = [
        "derivs",
        "b737.avl",
        "--alpha-dot",
        "--lag-pairs",
        "Wing:Stab,Wing:Fin",
    ];
    let named = stdout(&dir, &args);
    let k = plain.find(HEAD).unwrap();
    assert_eq!(&named[..k], &plain[..k]);
    let block = &named[k..];
    assert!(block.starts_with(HEAD_PAIRS), "{block}");
    assert_eq!(block.lines().count(), 11);
    // Without the pairs b737 has no lag terms.
    assert!(plain[k..].contains("Cmad =   0.000000"), "{}", &plain[k..]);
    let mut json_args = args.to_vec();
    json_args.push("--json");
    let v: serde_json::Value = serde_json::from_str(&stdout(&dir, &json_args)).unwrap();
    let ad = &v["cases"][0]["alpha_dot"];

    let case = volar_io::case::load(&dir.join("b737.avl")).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let c = volar_aero::case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let t = volar_aero::Session::new()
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
    let pairs = lag_distances_named(&mesh, &[("Wing", "Stab"), ("Wing", "Fin")]).unwrap();
    let at = Prepared::new(&case.avl, &mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
    let a = alpha_dot_derivatives_with(&at, &case.avl, &mesh, p, &deldes, &pairs).unwrap();
    let b = beta_dot_derivatives_with(&at, &case.avl, &mesh, p, &deldes, &pairs).unwrap();
    assert!(a.cm[1] < 0.0, "{a:?}");
    let cols = volar_aero::operx::alpha_dot_columns(&a, &b, p.alpha, AxisOptions::default().dir());
    for (col, tail) in cols.iter().zip(["ad", "bd"]) {
        for (q, want) in ["CL", "CY", "CD", "Cl", "Cm", "Cn"].iter().zip(col) {
            let name = format!("{q}{tail}");
            assert_eq!(
                ad[&name].as_f64().unwrap().to_bits(),
                want.to_bits(),
                "{name}"
            );
            let at = block.find(&format!("{name} =")).unwrap() + name.len() + 2;
            assert_eq!(&block[at..at + 11], format!("{want:11.6}"), "{name}");
        }
    }
}

#[test]
fn lag_pairs_refusals() {
    let dir = runs_dir();
    let out = volar(
        &dir,
        &[
            "derivs",
            "b737.avl",
            "--alpha-dot",
            "--lag-pairs",
            "Wing:Tail",
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "volar derivs: --lag-pairs: b737.avl has no surface named \"Tail\" \
         (its surfaces: Wing, Stab, Fin, Fuselage H, Fuselage V Bottom, Fuselage V Top, Nacelle)\n"
    );
    // T2981: with the one meant.
    let args = [
        "derivs",
        "b737.avl",
        "--alpha-dot",
        "--lag-pairs",
        "Wing:stab",
    ];
    let out = volar(&dir, &args);
    assert_eq!(
        text(&out.stderr),
        "volar derivs: --lag-pairs: b737.avl has no surface named \"stab\" \
         (its surfaces: Wing, Stab, Fin, Fuselage H, Fuselage V Bottom, Fuselage V Top, Nacelle); did you mean `Stab`?\n"
    );
    for bad in [
        vec!["--alpha-dot", "--lag-pairs", "Wing"],
        vec!["--alpha-dot", "--lag-pairs", "Wing:"],
        vec!["--alpha-dot", "--lag-pairs", "Wing:Stab:Fin"],
        vec!["--lag-pairs", "Wing:Stab"],
        vec!["--alpha-dot", "--lag", "along", "--lag-pairs", "Wing:Stab"],
    ] {
        let mut args = vec!["derivs", "b737.avl"];
        args.extend(&bad);
        let out = volar(&dir, &args);
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
        assert_eq!(text(&out.stdout), "", "{bad:?}");
        assert!(text(&out.stderr).starts_with("error: "), "{bad:?}");
    }
}

#[test]
fn json_names_the_lag_model() {
    let dir = runs_dir();
    let get = |extra: &[&str]| -> serde_json::Value {
        let args = [&["derivs", "plane.avl", "--alpha-dot", "--json"][..], extra].concat();
        serde_json::from_str(&stdout(&dir, &args)).unwrap()
    };
    let plain = get(&[]);
    assert!(plain.get("lag").is_none() && plain.get("lag_pairs").is_none());
    assert!(get(&["--lag", "x"]).get("lag").is_none());
    let along = get(&["--lag", "along"]);
    assert_eq!(along["lag"], "along");
    assert!(along.get("lag_pairs").is_none());
    let mut named = get(&["--lag-pairs", "WING:STAB,WING:FIN,STAB:FIN,FIN:STAB"]);
    assert_eq!(named["lag"], "pairs");
    assert_eq!(
        named["lag_pairs"],
        serde_json::json!([
            ["WING", "STAB"],
            ["WING", "FIN"],
            ["STAB", "FIN"],
            ["FIN", "STAB"]
        ])
    );
    let o = named.as_object_mut().unwrap();
    o.remove("lag");
    o.remove("lag_pairs");
    assert_eq!(format!("{named}"), format!("{plain}"));
    // Without --alpha-dot there is no lag key (and the options are refused).
    let bare: serde_json::Value =
        serde_json::from_str(&stdout(&dir, &["derivs", "plane.avl", "--json"])).unwrap();
    assert!(bare.get("lag").is_none());
}
