//! T366: zero, negative and non-finite reference values (`Sref`, `Cref`,
//! `Bref` of the `.avl` header) in the totals, against AVL sessions on
//! the plane sample with its reference line changed
//! (`tests/data/refvalues/`, see its README).
//!
//! - A value of zero or less: AVL uses 1 (INPUT), and so does VOLAR. The
//!   `X` of the session (alpha 3, beta 2, p'b/2V 0.05, qc/2V 0.02,
//!   r'b/2V 0.03) gives AVL's total-forces listing: byte for byte with
//!   glibc's libm; elsewhere the reference-value line byte for byte and
//!   every number to its printed digits.
//! - A NaN area gives NaN coefficients in AVL and an infinite span NaN trim
//!   steps ("Cannot trim"); VOLAR refuses both with a clear error.

mod common;

use common::load_case;
use volar_aero::{
    AxisOptions, Session, SolveError, TRIM_ITERATIONS, TotalForceHeader, TrimError,
    case_constraints, references, total_force_values, total_forces_text,
};
use volar_geom::mesh::Mesh;
use volar_io::case::load;
use volar_io::run::tables::{Constraint, Variable};
use volar_testdata::{GLIBC_MATH, workspace_root};

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/refvalues")
}

/// AVL's total-forces block of a session log: from the rule line before
/// "Vortex Lattice Output -- Total Forces" to the next rule line.
fn logged_listing(log: &str) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let k = lines
        .iter()
        .position(|l| l.trim_end() == " Vortex Lattice Output -- Total Forces")
        .expect("no total forces");
    let end = k + lines[k..]
        .iter()
        .position(|l| l.starts_with(" ------"))
        .expect("no closing rule");
    let mut out = String::new();
    for l in &lines[k - 1..=end] {
        out += l;
        out += "\n";
    }
    out
}

/// Every number of a line, as printed.
fn numbers(line: &str) -> Vec<f64> {
    line.split(|c: char| c.is_whitespace() || c == '=')
        .filter_map(|w| w.parse::<f64>().ok())
        .collect()
}

/// VOLAR's run of the session: the constraints typed, then `X`.
fn run(name: &str) -> (Result<volar_aero::Trimmed, TrimError>, String, Mesh) {
    let path = dir().join(format!("{name}.avl"));
    let case = load(&path).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let mesh = Mesh::from_avl(&case.avl, &dir(), false).unwrap();
    let mut c = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    for (v, k, x) in [
        (Variable::Alpha, Constraint::Alpha, 3.0),
        (Variable::Beta, Constraint::Beta, 2.0),
        (Variable::RollRate, Constraint::RollRate, 0.05),
        (Variable::PitchRate, Constraint::PitchRate, 0.02),
        (Variable::YawRate, Constraint::YawRate, 0.03),
    ] {
        c.icon[v.index() - 1] = k.index();
        c.conval[k.index() - 1] = x;
    }
    let r = Session::new().exec(
        &case.avl,
        &mesh,
        &c,
        &[],
        TRIM_ITERATIONS,
        AxisOptions::default(),
    );
    let Ok(t) = &r else {
        return (r, String::new(), mesh);
    };
    let refs = references(&case.avl.header);
    let head = TotalForceHeader {
        title: &case.avl.header.title,
        n_surfaces: mesh.surfaces.len(),
        n_strips: mesh.strips.len(),
        n_vortices: mesh.vortices.len(),
        refs,
        xyz_ref: t.point.xyz_ref,
        axes: AxisOptions::default(),
        run_title: volar_io::run::tables::UNNAMED,
    };
    let v = total_force_values(&t.point, &t.solution, refs, AxisOptions::default());
    let names = case.avl.control_names();
    let controls: Vec<(&str, f64)> = names
        .iter()
        .copied()
        .zip(t.point.delcon.iter().copied())
        .collect();
    let text = total_forces_text(&head, &v, &controls, &[]);
    (r, text, mesh)
}

#[test]
fn zero_or_negative_values_mean_one_as_in_avl() {
    let cases = [
        (
            "plane-sref0",
            "  Sref =  1.0000       Cref =  1.0000       Bref =  15.000    ",
        ),
        (
            "plane-cref0",
            "  Sref =  12.000       Cref =  1.0000       Bref =  15.000    ",
        ),
        (
            "plane-bref0",
            "  Sref =  12.000       Cref =  1.0000       Bref =  1.0000    ",
        ),
        (
            "plane-negative",
            "  Sref =  1.0000       Cref =  1.0000       Bref =  1.0000    ",
        ),
    ];
    for (name, refs_line) in cases {
        let log = std::fs::read_to_string(dir().join(format!("{name}.log")))
            .unwrap()
            .replace("\r\n", "\n");
        let avl = logged_listing(&log);
        let (r, ours, _) = run(name);
        assert!(r.is_ok(), "{name}: {r:?}");
        assert!(avl.lines().any(|l| l == refs_line), "{name}: AVL's line");
        assert!(
            ours.lines().any(|l| l == refs_line),
            "{name}: VOLAR's line\n{ours}"
        );
        if GLIBC_MATH {
            assert_eq!(ours, avl, "{name}");
        } else {
            let (a, o): (Vec<&str>, Vec<&str>) = (avl.lines().collect(), ours.lines().collect());
            assert_eq!(a.len(), o.len(), "{name}");
            for (la, lo) in a.iter().zip(&o) {
                let (na, no) = (numbers(la), numbers(lo));
                assert_eq!(na.len(), no.len(), "{name}: {la} / {lo}");
                for (x, y) in na.iter().zip(&no) {
                    // Equal to the printed digits: at most one unit of the
                    // last place (5 significant digits or 5 decimals).
                    assert!(
                        (x - y).abs() <= 1e-5 * x.abs().max(1.0),
                        "{name}: {la} / {lo}"
                    );
                }
            }
        }
    }
}

#[test]
fn non_finite_values_are_refused() {
    // AVL's own behaviour, pinned by its logs.
    let log = |n: &str| std::fs::read_to_string(dir().join(format!("{n}.log"))).unwrap();
    let nan = log("plane-sref-nan");
    assert!(nan.contains("  Sref =         NaN   Cref =  1.0000       Bref =  15.000"));
    assert!(nan.contains("  CLtot =       NaN"));
    let inf = log("plane-bref-inf");
    assert!(inf.contains(" Cannot trim.  Pitch rate too large."));
    assert!(!inf.contains("Total Forces"));

    for (name, field, sign) in [
        ("plane-sref-nan", "Sref", None),
        ("plane-bref-inf", "Bref", Some(1.0)),
    ] {
        let (r, _, _) = run(name);
        let Err(TrimError::Solve(e @ SolveError::Reference { name: n, value })) = &r else {
            panic!("{name}: {r:?}")
        };
        assert_eq!(*n, field, "{name}");
        match sign {
            None => assert!(value.is_nan(), "{name}"),
            Some(s) => assert_eq!(*value, s * f64::INFINITY, "{name}"),
        }
        let want = format!(
            "the reference value {field} in the .avl header is {}; it must be a finite number (0 or less means 1)",
            if sign.is_none() { "NaN" } else { "inf" }
        );
        assert_eq!(e.to_string(), want, "{name}");
    }
}

#[test]
fn the_plane_sample_is_unchanged() {
    // The scenarios differ from plane.avl in the reference line only.
    let plane = std::fs::read_to_string(workspace_root().join("reference/avl-3.52/runs/plane.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    let (_, mesh0) = load_case("plane");
    for name in [
        "plane-sref0",
        "plane-cref0",
        "plane-bref0",
        "plane-negative",
        "plane-sref-nan",
        "plane-bref-inf",
    ] {
        let s = std::fs::read_to_string(dir().join(format!("{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        let diff: Vec<usize> = plane
            .lines()
            .zip(s.lines())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(k, _)| k + 1)
            .collect();
        assert_eq!(diff, [10], "{name}");
        assert_eq!(plane.lines().count(), s.lines().count(), "{name}");
        let (_, _, mesh) = run(name);
        assert_eq!(mesh.vortices.len(), mesh0.vortices.len(), "{name}");
    }
}
