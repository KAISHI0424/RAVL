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
