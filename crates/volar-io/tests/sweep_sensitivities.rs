//! T804: the `[output]` key `sensitivities` of a sweep file: model paths
//! with their lines, exact errors, and the writer's round trip.

use volar_io::sweep::{parse_sweep, write_sweep};

const HEAD: &str =
    "[sweep]\nmodel = \"plane.avl\"\n\n[[parameter]]\npath = \"alpha\"\nvalues = [0]\n\n";

#[test]
fn paths_and_lines() {
    let f = parse_sweep(&format!(
        "{HEAD}[output]\ncolumns = [\"CL\"]\nsensitivities = [\n  \"WING.section2.chord\",\n  \"Sref\",\n]\n"
    ))
    .unwrap();
    assert_eq!(f.sensitivities, ["WING.section2.chord", "Sref"]);
    assert_eq!(f.sensitivity_lines, [11, 12]);
    let g = parse_sweep(HEAD).unwrap();
    assert!(g.sensitivities.is_empty() && g.sensitivity_lines.is_empty());
}

#[test]
fn errors_are_exact() {
    let cases = [
        (
            "[output]\nsensitivities = \"Sref\"\n",
            "line 9: `sensitivities` must be an array of strings",
        ),
        (
            "[output]\nsensitivities = [1]\n",
            "line 9: `sensitivities` must be a non-empty string",
        ),
        (
            "[output]\nsensitivities = [\"\"]\n",
            "line 9: `sensitivities` must be a non-empty string",
        ),
        (
            "[output]\nsensitivities = [\"Sref\", \"Sref\"]\n",
            "line 9: sensitivity path `Sref` is listed twice",
        ),
        (
            "[output]\ncolumns = [\"CL\", \"CL\"]\n",
            "line 9: column `CL` is listed twice",
        ),
    ];
    for (tail, want) in cases {
        let e = parse_sweep(&format!("{HEAD}{tail}")).unwrap_err();
        assert_eq!(e.to_string(), want, "{tail}");
    }
}

#[test]
fn written_and_read_back() {
    let text = format!("{HEAD}[output]\nsensitivities = [\"Fuse pod.translate_x\", \"Cref\"]\n");
    let f = parse_sweep(&text).unwrap();
    let w = write_sweep(&f);
    assert!(
        w.ends_with("\n[output]\nsensitivities = [\"Fuse pod.translate_x\", \"Cref\"]\n"),
        "{w}"
    );
    let back = parse_sweep(&w).unwrap();
    assert_eq!(back.sensitivities, f.sensitivities);
    assert_eq!(write_sweep(&back), w);
}

/// T1559: `sensitivity_steps` and `sensitivity_tol`, alone, together and in
/// any order, kept by a round trip.
#[test]
fn steps_and_tolerance() {
    use volar_io::sweep::SensitivityControl;
    let paths = "sensitivities = [\"Sref\", \"Cref\"]\n";
    let control = |steps: &[f64], tol| SensitivityControl {
        steps: steps.to_vec(),
        tol,
    };
    for (body, want) in [
        (paths.to_string(), SensitivityControl::default()),
        (
            format!("{paths}sensitivity_steps = [1, 2.5e-3]\n"),
            control(&[1.0, 0.0025], None),
        ),
        (
            format!("{paths}sensitivity_tol = 1e-6\n"),
            control(&[], Some(1e-6)),
        ),
        (
            format!("sensitivity_tol = 1\nsensitivity_steps = [0.1, 1_0]\n{paths}"),
            control(&[0.1, 10.0], Some(1.0)),
        ),
    ] {
        let f = parse_sweep(&format!("{HEAD}[output]\n{body}")).unwrap();
        assert_eq!(f.sensitivity_control, want, "{body}");
        let back = parse_sweep(&write_sweep(&f)).unwrap();
        assert_eq!(back.sensitivity_control, want, "{body}");
    }
    let f = parse_sweep(&format!(
        "{HEAD}[output]\nsensitivity_tol = 1e-7\n{paths}sensitivity_steps = [1, 2.5e-3]\n"
    ))
    .unwrap();
    assert!(write_sweep(&f).ends_with(
        "sensitivities = [\"Sref\", \"Cref\"]\nsensitivity_steps = [1.0, 0.0025]\nsensitivity_tol = 1e-7\n"
    ));
}

/// T1559: their refusals.
#[test]
fn step_and_tolerance_errors_are_exact() {
    let paths = "sensitivities = [\"Sref\", \"Cref\"]\n";
    for (body, want) in [
        (
            "sensitivity_steps = 0.1\n",
            "line 10: `sensitivity_steps` must be an array of numbers",
        ),
        (
            "sensitivity_steps = [0.1, \"x\"]\n",
            "line 10: `sensitivity_steps` must be a finite number",
        ),
        (
            "sensitivity_steps = [0.1, inf]\n",
            "line 10: `sensitivity_steps` must be a finite number",
        ),
        (
            "sensitivity_steps = [\n0.1,\n0]\n",
            "line 12: `sensitivity_steps` must be positive, not 0",
        ),
        (
            "sensitivity_steps = [0.1, -0.5]\n",
            "line 10: `sensitivity_steps` must be positive, not -0.5",
        ),
        (
            "sensitivity_steps = [0.1]\n",
            "line 10: `sensitivity_steps` has 1 step for 2 sensitivity paths",
        ),
        (
            "sensitivity_steps = []\n",
            "line 10: `sensitivity_steps` has 0 steps for 2 sensitivity paths",
        ),
        (
            "sensitivity_tol = 1e-3\nsensitivity_steps = [1, 2, 3]\n",
            "line 11: `sensitivity_steps` has 3 steps for 2 sensitivity paths",
        ),
        (
            "sensitivity_tol = 0\n",
            "line 10: `sensitivity_tol` must be positive, not 0",
        ),
        (
            "sensitivity_tol = nan\n",
            "line 10: `sensitivity_tol` must be a finite number",
        ),
        (
            "sensitivity_tol = [1e-6]\n",
            "line 10: `sensitivity_tol` must be a finite number",
        ),
    ] {
        let e = parse_sweep(&format!("{HEAD}[output]\n{paths}{body}")).unwrap_err();
        assert_eq!(e.to_string(), want, "{body}");
    }
    for (body, want) in [
        (
            "sensitivity_steps = [1]\n",
            "line 9: `sensitivity_steps` needs `sensitivities`",
        ),
        (
            "columns = [\"CL\"]\nsensitivity_tol = 1\nsensitivity_steps = [1]\n",
            "line 10: `sensitivity_tol` needs `sensitivities`",
        ),
        (
            "sensitivities = []\nsensitivity_tol = 1\n",
            "line 10: `sensitivity_tol` needs `sensitivities`",
        ),
        (
            "sensitivities = [\"Sref\"]\nsensitivity_steps = [1, 2]\n",
            "line 10: `sensitivity_steps` has 2 steps for 1 sensitivity path",
        ),
    ] {
        let e = parse_sweep(&format!("{HEAD}[output]\n{body}")).unwrap_err();
        assert_eq!(e.to_string(), want, "{body}");
    }
}
