//! T358: the hinge-moment table of the `HM` command (`OUTHINGE`) against
//! AVL's own tables for the first run case of the six solver samples
//! (`reference/outputs/<case>/text/hm-1.txt` and, in full precision,
//! `mrf/hm-1.txt`; T360), and against one AVL session with unit velocity
//! and density (`tests/data/hinge-table`), where AVL prints no moments.
//!
//! AVL's tables hold numbers that are rounding noise (an aileron's hinge
//! moment of 1e-18 in symmetric flight), which no other program repeats
//! digit for digit. So the format is checked by writing the table from
//! AVL's own full-precision numbers, which must give AVL's text byte for
//! byte; VOLAR's hinge moments are checked against the full-precision
//! ones; and VOLAR's own table must equal AVL's in every line whose
//! numbers are not noise.

mod common;

use common::{compare_mrf, load_case, printed_point};

use volar_aero::{
    AxisOptions, HingeRow, OperatingPoint, References, hinge_moments_mrf, hinge_table, references,
    solve,
};
use volar_geom::mesh::Mesh;
use volar_io::case::{Case, RunFile};
use volar_io::run::tables::Parameter;
use volar_testdata::{
    CommandFormat, SIDESLIP_CASES, SOLVER_CASES, command_output, parse_mrf, reference_case,
    sideslip_output, workspace_root,
};

/// The limit for a hinge moment, as a part of the sample's largest.
const TOL: f64 = 1e-12;

/// A parameter of run case 1, or AVL's default without a run file.
fn parameter(case: &Case, which: Parameter, default: f64) -> f64 {
    match &case.run {
        RunFile::Read { tables, .. } => tables.parval[0][which as usize],
        _ => default,
    }
}

/// Density and velocity of run case 1 (`RUNINI`: 1 and 0 without a run
/// file).
fn density_velocity(case: &Case) -> (f64, f64) {
    (
        parameter(case, Parameter::Density, 1.0),
        parameter(case, Parameter::Velocity, 0.0),
    )
}

/// AVL's full-precision hinge moments: (name as written, `Chinge`) from
/// an MRF `HINGE` listing.
fn mrf_hinges(text: &str, what: &str) -> Vec<(String, f64)> {
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("HINGE"), "{what}");
    assert_eq!(lines.next(), Some("VERSION 1.0"), "{what}");
    let count_line = lines
        .find(|l| l.ends_with("| # controls"))
        .unwrap_or_else(|| panic!("{what}: no count"));
    let n: usize = count_line
        .split('|')
        .next()
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let rows: Vec<(String, f64)> = lines
        .map(|l| {
            // ES23.15, two blanks, the 16-byte name, two blanks, the label.
            let value: f64 = l[..23]
                .trim()
                .parse()
                .unwrap_or_else(|e| panic!("{what}: {l:?}: {e}"));
            assert!(
                l[43..].starts_with("| Control Hinge Moments"),
                "{what}: {l:?}"
            );
            (l[25..41].trim_end().to_string(), value)
        })
        .collect();
    assert_eq!(rows.len(), n, "{what}");
    rows
}

struct Sample {
    case: Case,
    mesh: Mesh,
    refs: References,
    /// AVL's table.
    text: String,
    /// AVL's hinge moments in full precision.
    avl: Vec<(String, f64)>,
    /// The deflections AVL trimmed to, in full precision (degrees).
    deflections: Vec<f64>,
    point: OperatingPoint,
}

fn sample(name: &str) -> Sample {
    sample_at(name, false)
}

/// A sample at its first run case's state, or (`sideslip`) at the
/// sideslipped state of T390, whose ST listing gives the state.
fn sample_at(name: &str, sideslip: bool) -> Sample {
    let (case, mesh) = load_case(name);
    let output = |format, c| {
        if sideslip {
            sideslip_output(name, format, c).unwrap()
        } else {
            command_output(name, format, c).unwrap()
        }
    };
    let main = reference_case(name).unwrap();
    let st = if sideslip {
        parse_mrf(&output(CommandFormat::Mrf, "st")).unwrap()
    } else {
        main.stability[0].clone()
    };
    let point = printed_point(&case, &st, 0, name);
    let avl = mrf_hinges(&output(CommandFormat::Mrf, "hm"), name);
    let deflections: Vec<f64> = if sideslip {
        st.controls.iter().map(|c| c.1).collect()
    } else {
        main.forces[0].controls.iter().map(|c| c.1).collect()
    };
    assert_eq!(deflections.len(), avl.len(), "{name}");
    assert_eq!(mesh.n_controls, avl.len(), "{name}");
    // The names of the listing are the file's.
    let names: Vec<String> = case
        .avl
        .control_names()
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        names,
        avl.iter().map(|r| r.0.clone()).collect::<Vec<_>>(),
        "{name}"
    );
    Sample {
        refs: references(&case.avl.header),
        text: output(CommandFormat::Text, "hm"),
        case,
        mesh,
        avl,
        deflections,
        point,
    }
}

fn rows<'a>(names: &'a [(String, f64)], chinge: &[f64], deflections: &[f64]) -> Vec<HingeRow<'a>> {
    names
        .iter()
        .zip(chinge)
        .zip(deflections)
        .map(|((n, c), d)| HingeRow {
            name: &n.0,
            chinge: *c,
            deflection: *d,
        })
        .collect()
}

/// The format: AVL's own numbers through VOLAR's writer are AVL's table,
/// byte for byte, for all six samples (18 controls; testdes has none).
#[test]
fn avls_numbers_through_the_writer_are_avls_table() {
    let mut controls = 0;
    for name in SOLVER_CASES {
        let s = sample(name);
        let chinge: Vec<f64> = s.avl.iter().map(|r| r.1).collect();
        let (density, velocity) = density_velocity(&s.case);
        let ours = hinge_table(
            s.refs,
            &rows(&s.avl, &chinge, &s.deflections),
            density,
            velocity,
        );
        assert_eq!(ours, s.text, "{name}");
        assert!(
            s.text.contains("Moment(N-m)"),
            "{name}: the run case has units"
        );
        controls += s.avl.len();
        // Each ingredient matters: another density, velocity, reference
        // chord or deflection gives another table (where there is a
        // control to print).
        if !s.avl.is_empty() {
            let table =
                |refs, d: &[f64], rho, v| hinge_table(refs, &rows(&s.avl, &chinge, d), rho, v);
            assert_ne!(
                table(s.refs, &s.deflections, density * 1.01, velocity),
                s.text,
                "{name}"
            );
            assert_ne!(
                table(s.refs, &s.deflections, density, velocity * 1.01 + 0.5),
                s.text,
                "{name}"
            );
            let wider = References {
                cref: s.refs.cref * 1.01,
                ..s.refs
            };
            assert_ne!(
                table(wider, &s.deflections, density, velocity),
                s.text,
                "{name}"
            );
            let moved: Vec<f64> = s.deflections.iter().map(|d| d + 0.5).collect();
            assert_ne!(table(s.refs, &moved, density, velocity), s.text, "{name}");
        }
    }
    assert_eq!(controls, 18);
}

/// The values: VOLAR's hinge moments at the state AVL printed.
#[test]
fn volars_hinge_moments_are_avls() {
    let mut worst = (0.0f64, String::new());
    for name in SOLVER_CASES {
        let s = sample(name);
        let sol = solve(&s.case.avl, &s.mesh, &s.point, &vec![0.0; s.mesh.n_designs]).unwrap();
        assert_eq!(sol.hinges.len(), s.avl.len(), "{name}");
        let peak = s.avl.iter().fold(0.0f64, |m, r| m.max(r.1.abs()));
        for (h, (control, want)) in sol.hinges.iter().zip(&s.avl) {
            let err = (h.value - want).abs() / peak;
            assert!(
                err <= TOL,
                "{name} {control}: {:e} vs {want:e} (error {err:e})",
                h.value
            );
            // Ten times the limit would be caught.
            assert!((h.value + 10.0 * TOL * peak - want).abs() / peak > TOL);
            if err > worst.0 {
                worst = (err, format!("{name} {control}"));
            }
        }
    }
    eprintln!("worst {:e} ({})", worst.0, worst.1);
}

/// T393: the MRF writer. AVL's own numbers through it are AVL's
/// `mrf/hm-1.txt` byte for byte; VOLAR's own file equals AVL's line for
/// line, the layout byte for byte and each hinge moment to `TOL` of the
/// sample's largest.
#[test]
fn the_mrf_listing_is_avls() {
    let axes = AxisOptions::default();
    for name in SOLVER_CASES {
        let s = sample(name);
        let raw = command_output(name, CommandFormat::Mrf, "hm")
            .unwrap()
            .replace("\r\n", "\n");
        let chinge: Vec<f64> = s.avl.iter().map(|r| r.1).collect();
        assert_eq!(
            hinge_moments_mrf(s.refs, axes, &rows(&s.avl, &chinge, &s.deflections)),
            raw,
            "{name}: AVL's numbers through the MRF writer"
        );
        let sol = solve(&s.case.avl, &s.mesh, &s.point, &vec![0.0; s.mesh.n_designs]).unwrap();
        let own: Vec<f64> = sol.hinges.iter().map(|h| h.value).collect();
        let peak = s.avl.iter().fold(0.0f64, |m, r| m.max(r.1.abs()));
        // Hinge moments are below 1, so compare_mrf's scale (the line's
        // largest, at least 1) makes this an absolute limit.
        assert!(chinge.iter().all(|c| c.abs() < 1.0), "{name}");
        let worst = compare_mrf(
            &format!("{name} mrf/hm-1"),
            &hinge_moments_mrf(s.refs, axes, &rows(&s.avl, &own, &s.point.delcon)),
            &raw,
            TOL * peak,
        );
        eprintln!("{name}: own MRF file to {worst:e}");
    }
}

/// T390: the sideslipped state of vanilla and bd (rudder at 5 degrees,
/// roll and yaw rates): AVL's numbers through the writer are AVL's table
/// byte for byte, VOLAR's hinge moments are AVL's to `TOL` of the largest,
/// and VOLAR's own table is AVL's byte for byte (no hinge moment is
/// rounding noise there).
#[test]
fn the_sideslipped_state_gives_avls_hinge_moments() {
    let mut lines = 0;
    for name in SIDESLIP_CASES {
        let s = sample_at(name, true);
        let chinge: Vec<f64> = s.avl.iter().map(|r| r.1).collect();
        let (density, velocity) = density_velocity(&s.case);
        let table =
            |c: &[f64], d: &[f64]| hinge_table(s.refs, &rows(&s.avl, c, d), density, velocity);
        assert_eq!(table(&chinge, &s.deflections), s.text, "{name}");
        let sol = solve(&s.case.avl, &s.mesh, &s.point, &vec![0.0; s.mesh.n_designs]).unwrap();
        let own: Vec<f64> = sol.hinges.iter().map(|h| h.value).collect();
        let peak = chinge.iter().fold(0.0f64, |m, c| m.max(c.abs()));
        for ((g, w), (n, _)) in own.iter().zip(&chinge).zip(&s.avl) {
            assert!((g - w).abs() <= TOL * peak, "{name} {n}: {g:e} vs {w:e}");
            // Every control carries a load here.
            assert!(w.abs() > 1e-6 * peak, "{name} {n}: {w:e}");
        }
        assert_eq!(
            table(&own, &s.point.delcon),
            s.text,
            "{name}: VOLAR's own table"
        );
        lines += s.avl.len();
    }
    assert_eq!(lines, 6);
}

/// End to end: VOLAR's own table. A line is AVL's byte for byte unless one
/// of its numbers is rounding noise in AVL (below 1e-10 of the sample's
/// largest hinge moment, or a deflection below 1e-10 degrees that is not
/// an exact zero); such a line still has the name and the layout.
#[test]
fn volars_own_table_is_avls_except_for_rounding_noise() {
    let (mut exact, mut noisy) = (0, 0);
    for name in SOLVER_CASES {
        let s = sample(name);
        let sol = solve(&s.case.avl, &s.mesh, &s.point, &vec![0.0; s.mesh.n_designs]).unwrap();
        let chinge: Vec<f64> = sol.hinges.iter().map(|h| h.value).collect();
        let (density, velocity) = density_velocity(&s.case);
        let ours = hinge_table(
            s.refs,
            &rows(&s.avl, &chinge, &s.point.delcon),
            density,
            velocity,
        );
        let (ours, avl): (Vec<&str>, Vec<&str>) =
            (ours.lines().collect(), s.text.lines().collect());
        assert_eq!(ours.len(), avl.len(), "{name}");
        let peak = s.avl.iter().fold(0.0f64, |m, r| m.max(r.1.abs()));
        for (k, (a, b)) in ours.iter().zip(&avl).enumerate() {
            // Six lines of frame, then one per control, then the rule.
            let control = k.checked_sub(6).filter(|c| *c < s.avl.len());
            let noise = control.is_some_and(|c| {
                let d = s.deflections[c];
                s.avl[c].1.abs() < 1e-10 * peak || (d != 0.0 && d.abs() < 1e-10)
            });
            if noise {
                assert_eq!(a.len(), b.len(), "{name} line {k}");
                assert_eq!(a[..17], b[..17], "{name} line {k}");
                noisy += 1;
            } else {
                assert_eq!(a, b, "{name} line {k}");
                exact += usize::from(control.is_some());
            }
        }
    }
    eprintln!("{exact} control lines byte for byte, {noisy} with noise");
    assert_eq!((exact, noisy), LINES);
}

/// Control lines equal byte for byte, and lines AVL filled with noise.
const LINES: (usize, usize) = (9, 9);

/// With velocity and density both 1 AVL prints no moment column.
#[test]
fn unit_velocity_and_density_leave_the_moments_out() {
    let dir = workspace_root().join("tests/data/hinge-table");
    let read = |f: &str| {
        std::fs::read_to_string(dir.join(f))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let table = read("vanilla-unit.hm.txt");
    // That session solved the same case as the reference one.
    assert_eq!(
        read("vanilla-unit.hm.mrf.txt"),
        command_output("vanilla", CommandFormat::Mrf, "hm").unwrap()
    );
    let s = sample("vanilla");
    let chinge: Vec<f64> = s.avl.iter().map(|r| r.1).collect();
    let ours = hinge_table(s.refs, &rows(&s.avl, &chinge, &s.deflections), 1.0, 1.0);
    assert_eq!(ours, table);
    assert!(!table.contains("Moment(N-m)"));
    // The same numbers with the run case's own units are the reference table.
    let (density, velocity) = density_velocity(&s.case);
    assert_ne!((density, velocity), (1.0, 1.0));
    assert_eq!(
        hinge_table(
            s.refs,
            &rows(&s.avl, &chinge, &s.deflections),
            density,
            velocity
        ),
        s.text
    );
}
