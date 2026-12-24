//! T1884: the values AVL starts with, field by field.
//!
//! - Every assignment of AVL's `DEFINI` (avl.f), `MASINI` (amass.f) and
//!   `VARINI` (avl.f), read from the pinned source, against the VOLAR default
//!   that stands for it; the names VOLAR has no value for (print unit
//!   lengths, plot data, arrays kept as `Option`) are listed with why, and no
//!   assignment is left out.
//! - The recorded session `tests/data/startup/testdes-fresh` (a sample with
//!   neither `.mass` nor `.run` file: OPER's `O`, `M`, `DE` and `RE` menus,
//!   MODE's `T`, `MSET 0`, `MSHO`, then `X`, `FT` and `I`) shows them; it is
//!   replayed from its first line by `volar-cli`'s
//!   `every_recorded_session_matches_or_is_known`.

use std::collections::BTreeMap;

use volar_aero::exec::{AxisOptions, Session, TRIM_ITERATIONS};
use volar_aero::operx::OperSolver;
use volar_aero::options::OperOptions;
use volar_io::avl::{VortexCore, parse_avl};
use volar_io::run::mass::MassValues;
use volar_io::run::read::RunTables;
use volar_testdata::workspace_root;

/// A Fortran constant, or a VOLAR value.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Flag(bool),
    Number(f64),
    Text(String),
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Flag(b)
    }
}
impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Number(v)
    }
}
impl From<usize> for Value {
    fn from(n: usize) -> Self {
        Value::Number(f64::from(u32::try_from(n).unwrap()))
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Text(s.trim_end_matches(' ').to_string())
    }
}

/// The assignments of subroutine `name` in `file`: the left side as written
/// without blanks, and the constant. A later one to the same name wins, as
/// `RINER0(K,K) = 1.0` does after the zeros of its row.
fn assignments(file: &str, name: &str) -> Vec<(String, Value)> {
    let path = workspace_root().join("reference/avl-3.52/src").join(file);
    let text = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&text).replace("\r\n", "\n");
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.split('\n') {
        let words = line.trim();
        if words == format!("SUBROUTINE {name}") {
            inside = true;
            continue;
        }
        if !inside || line.starts_with(['C', 'c']) {
            continue;
        }
        if words == "END" || words.starts_with("END !") {
            break;
        }
        let words = words.split('!').next().unwrap().trim();
        if words.starts_with("DO ") {
            continue;
        }
        let Some((left, right)) = words.split_once('=') else {
            continue;
        };
        let right = right.trim();
        let value = match right {
            ".TRUE." => Value::Flag(true),
            ".FALSE." => Value::Flag(false),
            _ => match right.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
                Some(s) => Value::from(s),
                None => Value::Number(
                    right
                        .parse()
                        .unwrap_or_else(|_| panic!("{name}: {right:?} is not a constant")),
                ),
            },
        };
        out.push((left.replace(' ', ""), value));
    }
    assert!(!out.is_empty(), "{name} not found in {file}");
    out
}

/// Every assignment is VOLAR's value in `ours`, or its name is in `none`;
/// nothing in the two lists is without an assignment.
fn check(routine: &str, avl: &[(String, Value)], ours: &[(&str, Value)], none: &[(&str, &str)]) {
    let ours: BTreeMap<&str, &Value> = ours.iter().map(|(k, v)| (*k, v)).collect();
    let none: BTreeMap<&str, &str> = none.iter().copied().collect();
    for (name, value) in avl {
        match (ours.get(name.as_str()), none.get(name.as_str())) {
            (Some(v), None) => assert_eq!(*v, value, "{routine}: {name}"),
            (None, Some(_)) => {}
            (Some(_), Some(_)) => panic!("{routine}: {name} is in both lists"),
            (None, None) => panic!("{routine}: {name} = {value:?} is not checked"),
        }
    }
    for name in ours.keys().chain(none.keys()) {
        assert!(
            avl.iter().any(|(n, _)| n == name),
            "{routine} does not set {name}"
        );
    }
}

/// A configuration without a `CORE` or `CDCL` line: what the file does not
/// set stays as `DEFINI` left it.
const PLAIN: &str = "Plain\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n1 1 1 1\n\
                     SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\n";

/// [`PLAIN`] with a control and a design variable, as a solved case.
fn solver() -> OperSolver {
    let text = format!("{PLAIN}CONTROL\nc 1 0.5\nDESIGN\nd 1\n");
    let dir = std::env::temp_dir().join(format!("volar-start-up-{}", volar_testdata::test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("plain.avl");
    std::fs::write(&path, text).unwrap();
    let case = volar_io::case::load(&path).unwrap();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    OperSolver::new(case, mesh)
}

#[test]
fn defini_is_volars_defaults() {
    let file = parse_avl(PLAIN).unwrap();
    let o = OperOptions::new(&file);
    let axes = AxisOptions::default();
    let mass = volar_io::mass::MassFile::default();
    let values = MassValues::default();
    let core = VortexCore::default();
    let solver = solver();
    assert_eq!(o.axes, axes);
    assert_eq!(solver.axes, axes);
    assert_eq!(
        o.cores,
        [core.chord_factor, core.width_factor, core.source_factor]
    );
    assert_eq!(solver.span_axis, o.span_axis);
    assert_eq!(volar_geom::normals::SAXFR, o.span_axis);
    assert_eq!(values.length_unit, mass.length_unit.value);
    let tables = RunTables::zeroed(0);
    let ours: Vec<(&str, Value)> = vec![
        ("LNASA_SA", axes.standard_axes.into()),
        ("LSA_RATES", axes.stability_axis_rates.into()),
        ("LPTOT", o.print[0].into()),
        ("LPSURF", o.print[1].into()),
        ("LPSTRP", o.print[2].into()),
        ("LPELE", o.print[3].into()),
        ("LPHINGE", o.print_hinges.into()),
        ("LPDERIV", o.print_derivatives.into()),
        ("LSRD", solver.session.body_reference().is_some().into()),
        ("LSOL", solver.last.is_some().into()),
        ("LAIC", solver.session.kept_setup().is_some().into()),
        ("LVEL", solver.session.kept_setup().is_some().into()),
        ("LBFORCE", o.body_forces.into()),
        ("LNFLD_WV", o.near_field_body_velocity.into()),
        ("LTRFORCE", o.trailing_leg_forces.into()),
        ("NITMAX", TRIM_ITERATIONS.into()),
        ("SAXFR", o.span_axis.into()),
        ("VRCOREC", o.cores[0].into()),
        ("VRCOREW", o.cores[1].into()),
        ("SRCORE", o.cores[2].into()),
        ("UNITL", mass.length_unit.value.into()),
        ("UNITM", mass.mass_unit.value.into()),
        ("UNITT", mass.time_unit.value.into()),
        ("UNCHL", mass.length_unit.unit.as_str().into()),
        ("UNCHM", mass.mass_unit.unit.as_str().into()),
        ("UNCHT", mass.time_unit.unit.as_str().into()),
        ("NUL", mass.length_unit.unit.len().into()),
        ("NUM", mass.mass_unit.unit.len().into()),
        ("NUT", mass.time_unit.unit.len().into()),
        ("RHO0", values.density.into()),
        ("GEE0", values.gravity.into()),
        ("NRUN", tables.nrun.into()),
    ];
    let none = [
        ("LGEO", "a loaded file is a value, not a flag"),
        ("LENC", "a mesh always has its normals"),
        ("LSEN", "the derivatives come with a solution"),
        (
            "LOBAIC",
            "Survey::default has no matrices (off_body_menu.rs)",
        ),
        ("NOB", "Survey::default has no points (off_body_menu.rs)"),
        ("LVISC", "INPUT sets it again for every file"),
        ("LMWAIT", "plotting"),
        ("MATSYM", "never read in AVL 3.52"),
        ("FEVDEF", "MODE names its .eig file from the configuration"),
        ("NEIGENDAT(IR)", "no overlay is an empty list"),
        ("IRUN", "the menus' callers hold it, from 1"),
        ("NTLEV", "TIME is not in AVL 3.52"),
        ("DELTAT", "TIME is not in AVL 3.52"),
        ("NTSTEPS", "TIME is not in AVL 3.52"),
    ];
    let avl = assignments("avl.f", "DEFINI");
    check("DEFINI", &avl, &ours, &none);
    assert_eq!(avl.len(), 46);

    // INPUT: LVISC is false, and true at a CDCL line.
    assert!(!o.viscous);
    let polar = PLAIN.replace("1 1 1 1\nSEC", "1 1 1 1\nCDCL\n0 1 1 1 2 2\nSEC");
    assert_ne!(polar, PLAIN);
    assert!(OperOptions::new(&parse_avl(&polar).unwrap()).viscous);
}

#[test]
fn masini_is_the_mass_values_default() {
    let m = MassValues::default();
    assert_eq!(MassValues::from_file(None), m);
    let mut ours: Vec<(&str, Value)> = vec![("RMASS0", m.mass.into())];
    for (k, inertia) in m.inertia.iter().enumerate() {
        for (j, v) in inertia.iter().enumerate() {
            let want = if j == k { m.inertia[0][0] } else { 0.0 };
            assert_eq!(v.to_bits(), want.to_bits());
        }
    }
    ours.push(("RINER0(K,K)", m.inertia[0][0].into()));
    for (name, v) in ["XYZMASS0(1)", "XYZMASS0(2)", "XYZMASS0(3)"]
        .into_iter()
        .zip(m.cg)
    {
        ours.push((name, v.into()));
    }
    let row = "a row before its diagonal is set, checked above";
    let apparent = "no mass file, no apparent mass (msho_default_bytes)";
    let none = [
        ("RINER0(K,1)", row),
        ("RINER0(K,2)", row),
        ("RINER0(K,3)", row),
        ("AMASS(K,1)", apparent),
        ("AMASS(K,2)", apparent),
        ("AMASS(K,3)", apparent),
        ("AINER(K,1)", apparent),
        ("AINER(K,2)", apparent),
        ("AINER(K,3)", apparent),
        ("LMASS", "a mass file is an Option"),
    ];
    check("MASINI", &assignments("amass.f", "MASINI"), &ours, &none);
}

#[test]
fn varini_is_a_new_session() {
    let fresh = Session::new();
    let solver = solver();
    assert_eq!(solver.deldes, [0.0]);
    let (alpha, beta, wrot) = fresh.flight_state();
    let ours: Vec<(&str, Value)> = vec![
        ("ALFA", alpha.into()),
        ("BETA", beta.into()),
        ("WROT(1)", wrot[0].into()),
        ("WROT(2)", wrot[1].into()),
        ("WROT(3)", wrot[2].into()),
        // No entry stands for zero.
        (
            "DELCON(N)",
            fresh.deflections().first().copied().unwrap_or(0.0).into(),
        ),
        ("DELDES(N)", solver.deldes[0].into()),
        ("LSOL", solver.last.is_some().into()),
    ];
    check("VARINI", &assignments("avl.f", "VARINI"), &ours, &[]);
    // `clear_state` (OPER's I, the top-level CASE) goes back to it.
    let mut used = Session::new();
    used.set_flight_state(0.1, -0.2, [1.0, 2.0, 3.0]);
    assert_eq!(used.flight_state(), (0.1, -0.2, [1.0, 2.0, 3.0]));
    assert_ne!(used, fresh);
    used.clear_state();
    assert_eq!(used, fresh);
}
