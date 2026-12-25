//! T2978: a control or design variable that the model doesn't have, on every
//! command that takes one (polars_cmd.rs and stall_cmd.rs have the two that
//! need a side file): the refusal ends with the one meant when the name
//! is in another case or a letter or two off, and with nothing when it is
//! further off or two are as near.

use assert_cmd::Command;
use volar_cli::names::{no_control, no_design};
use volar_testdata::runs_dir;

/// The message of `volar ARGS`, which must be refused.
fn refusal(args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(runs_dir())
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{args:?}");
    assert!(out.stdout.is_empty(), "{args:?}");
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn a_control_misspelt() {
    let own = "(its controls: aileron, elevator, rudder)";
    for (args, start) in [
        (
            &["solve", "plane.avl", "--control"][..],
            "--control NAME=1: ",
        ),
        (&["derivs", "plane.avl", "--control"], "--control NAME=1: "),
        (&["hinge", "plane.avl", "--control"], "--control NAME=1: "),
        (&["shear", "plane.avl", "--control"], "--control NAME=1: "),
        (&["loads", "plane.avl", "--control"], "--control NAME=1: "),
        (&["trim", "plane.avl", "--control"], "--control NAME=1: "),
        (&["trim", "plane.avl", "--cm-zero"], "--cm-zero NAME: "),
        (&["modes", "plane.avl", "--yaw-zero"], "--yaw-zero NAME: "),
        (&["response", "plane.avl", "--step=1", "--control"], ""),
    ] {
        for (wrong, hint) in [
            ("elevatr", "; did you mean `elevator`?"),
            ("Rudder", "; did you mean `rudder`?"),
            ("spoiler", ""),
        ] {
            let given = if start.contains("=1") {
                format!("{wrong}=1")
            } else {
                wrong.to_string()
            };
            let args = [args, &[&given]].concat();
            let want = format!(
                "volar {}: {}plane.avl has no control named \"{wrong}\" {own}{hint}\n",
                args[0],
                start.replace("NAME", wrong)
            );
            assert_eq!(refusal(&args), want);
        }
    }
}

#[test]
fn a_design_variable_misspelt() {
    for (sub, more) in [
        ("solve", &[][..]),
        ("derivs", &[]),
        ("loads", &[]),
        ("grid", &["--vary=alpha=0:1:2"]),
    ] {
        let args = [&[sub, "supra.avl"], more, &["--design=twst=1"]].concat();
        let said = refusal(&args);
        let want = format!(
            "volar {sub}: --design twst=1: supra.avl has no design variable named \"twst\" \
             (its design variables: twist); did you mean `twist`?\n"
        );
        assert_eq!(said, want);
    }
}

/// None for two as near, for a name of two letters that is not only in
/// another case, and for a model without any.
#[test]
fn no_guess() {
    let ends = |names: &[&str], wanted: &str| {
        let (c, d) = (
            no_control("m.avl", wanted, names),
            no_design("m.avl", wanted, names),
        );
        assert_eq!(c.replace("control", "design variable"), d);
        c.rsplit_once(')').unwrap().1.to_string()
    };
    assert_eq!(ends(&["flap1", "flap2"], "flap"), "");
    assert_eq!(ends(&["flap1", "slat"], "flap"), "; did you mean `flap1`?");
    assert_eq!(ends(&["ab"], "ac"), "");
    assert_eq!(ends(&["ab"], "AB"), "; did you mean `ab`?");
    assert_eq!(ends(&["elevator"], ""), "");
    assert_eq!(
        no_control("m.avl", "flap", &[]),
        "m.avl has no control named \"flap\" (it has none)"
    );
}
