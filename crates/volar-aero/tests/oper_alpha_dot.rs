//! T1063: VOLAR's alpha-dot block after OPER's `ST` listing, off unless
//! the `O` menu's VOLAR item `AD` turns it on.
//!
//! - Off (the default) the `O` listing and every `ST` are AVL's text:
//!   a session with `AD` toggled on and off again prints the same `ST` as
//!   one that never touched it, and the listing is the same.
//! - On, `ST` prints its text unchanged followed by the block, whose
//!   numbers equal `volar_aero::lag::alpha_dot_derivatives` at the last
//!   solution's state to the printed digits: on plane and on a generated
//!   wing-tail model (direct at alpha 3, where the axis turn matters).
//! - `alpha_dot_text` turns the moments into ST's stability axes with
//!   ST's sign, on hand-made values (exact text), in both columns.
//! - T1110: the beta-dot column equals `beta_dot_derivatives` turned the
//!   same way, to the printed digits; its CL, CD and Cm are zero on the
//!   symmetric models at zero sideslip.

mod common;

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::lag::{LagDerivatives, alpha_dot_derivatives, beta_dot_derivatives};
use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::{OperSolver, alpha_dot_listing, alpha_dot_text};
use volar_aero::options::{OperOptions, options_listing, options_menu};
use volar_geom::mesh::Mesh;
use volar_io::case::{Case, RunFile};
use volar_io::run::tables::UnitNames;
use volar_testdata::runs_dir;

/// Replays OPER `keys` (without the leading `oper` line) on `case` with
/// fresh options and a fresh solver: the text, and the solver.
fn session(case: &Case, mesh: &Mesh, keys: &str) -> (String, OperSolver) {
    let mut tables = common::runini_tables(&case.avl, mesh.n_controls);
    let units = UnitNames::default();
    let mut options = OperOptions::new(&case.avl);
    let (mut irun, mut irune) = (1, 0);
    let mut solver = OperSolver::new(case.clone(), mesh.clone());
    let mut lines = keys.lines();
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: None,
            mass: None,
            options: Some(&mut options),
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()), "{keys:?}");
    (String::from_utf8(text).unwrap(), solver)
}

/// The text of the last `ST` in a session's output: from its listing's
/// first line to the next OPER menu (with the menu's leading new line).
fn last_st(text: &str) -> &str {
    let start = text
        .rfind(" Stability-axis derivatives...")
        .expect("an ST listing");
    let end = text[start..]
        .find(" Operation of run case")
        .expect("the menu after ST");
    &text[start..start + end]
}

/// The block's six values as printed.
fn block_values(st: &str) -> Vec<String> {
    let start = st
        .find(" VOLAR: alpha-dot and beta-dot derivatives")
        .expect("the block");
    st[start..]
        .lines()
        .flat_map(|l| l.split(" =").skip(1).map(|v| v[..11].to_string()))
        .collect()
}

/// The library's six values at the solver's last state, as the block
/// prints them.
fn library_values(s: &OperSolver) -> Vec<String> {
    let (t, axes) = s.last.as_ref().expect("a solution");
    let p: &OperatingPoint = &t.point;
    let prep = Prepared::new(&s.case.avl, &s.mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
    let a = alpha_dot_derivatives(&prep, &s.case.avl, &s.mesh, p, &s.deldes).unwrap();
    let b = beta_dot_derivatives(&prep, &s.case.avl, &s.mesh, p, &s.deldes).unwrap();
    let (ca, sa, dir) = (p.alpha.cos(), p.alpha.sin(), axes.dir());
    let column = |d: &LagDerivatives| {
        let [mx, my, mz] = d.cm;
        [
            d.cl,
            d.cy,
            d.cd,
            dir * (mx * ca + mz * sa),
            my,
            dir * (mz * ca - mx * sa),
        ]
    };
    // Row by row: the alpha-dot value, then the beta-dot one.
    column(&a)
        .into_iter()
        .zip(column(&b))
        .flat_map(|(x, y)| [x, y])
        .map(|v| format!("{v:11.6}"))
        .collect()
}

fn generated_case() -> (Case, Mesh) {
    let src = "Wing and tail\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
               SURFACE\nWing\n8 1.0 16 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
               SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
               SURFACE\nTail\n6 1.0 8 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
               SECTION\n4 0 0.3 0.5 0\nSECTION\n4 1.5 0.3 0.5 0\n";
    let avl = volar_io::avl::parse_avl(src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    let dir = std::env::temp_dir();
    let case = Case {
        avl_path: dir.join("wingtail.avl"),
        avl,
        mass_path: dir.join("wingtail.mass"),
        mass: None,
        run_path: dir.join("wingtail.run"),
        run: RunFile::Missing,
    };
    (case, mesh)
}

#[test]
fn off_by_default_and_avls_text_when_off() {
    let (case, mesh) = common::load_case("plane");
    let mut o = OperOptions::new(&case.avl);
    assert!(!o.alpha_dot);
    let avl = options_listing(&o);
    assert!(!avl.contains("VOLAR"), "{avl}");
    // AD on, listed; AD off again, the listing as before.
    let mut out = String::new();
    let mut keys = ["AD", "", ""].into_iter();
    options_menu(&mut o, &mut keys, &mut out).unwrap();
    assert!(o.alpha_dot);
    assert!(out.contains(
        "\n ..Select item to change   c>   VOLAR: ST will also print the alpha-dot derivatives\n"
    ));
    assert_eq!(
        options_listing(&o),
        avl.clone() + "    AD alpha-dot block after ST (VOLAR):  T\n"
    );
    let mut out = String::new();
    let mut keys = ["ad", ""].into_iter();
    options_menu(&mut o, &mut keys, &mut out).unwrap();
    assert!(!o.alpha_dot);
    assert!(out.contains(" VOLAR: ST will not print the alpha-dot derivatives\n"));
    assert_eq!(options_listing(&o), avl);
    // ST's text: never touched, and toggled on then off, the same.
    let (plain, _) = session(&case, &mesh, "x\nst\n\n\n");
    let (toggled, _) = session(&case, &mesh, "o\nad\nad\n\nx\nst\n\n\n");
    assert_eq!(last_st(&toggled), last_st(&plain));
    assert!(!plain.contains("VOLAR"));
}

#[test]
fn the_block_equals_the_librarys_derivatives() {
    let (plane, plane_mesh) = common::load_case("plane");
    let (wt, wt_mesh) = generated_case();
    for (name, case, mesh, x) in [
        ("plane", &plane, &plane_mesh, "x\n"),
        ("wing-tail", &wt, &wt_mesh, "a a 3\nx\n"),
    ] {
        let (plain, _) = session(case, mesh, &format!("{x}st\n\n\n"));
        let (on, solver) = session(case, mesh, &format!("o\nad\n\n{x}st\n\n\n"));
        let (plain_st, on_st) = (last_st(&plain), last_st(&on));
        // ST's own text first, unchanged; then the block (the menu's
        // blank line follows both).
        let st = plain_st.strip_suffix('\n').expect("the menu's blank line");
        let block = on_st
            .strip_prefix(st)
            .and_then(|b| b.strip_suffix('\n'))
            .expect("ST's text first");
        assert!(
            block.starts_with(
                "\n VOLAR: alpha-dot and beta-dot derivatives (lagged wake, not in AVL)...\n"
            ),
            "{name}: {block}"
        );
        assert_eq!(block.lines().count(), 11, "{name}: {block}");
        let got = block_values(on_st);
        assert_eq!(got.len(), 12, "{name}");
        assert_eq!(got, library_values(&solver), "{name}");
        // The listing function gives the block itself.
        assert_eq!(alpha_dot_listing(&solver).unwrap(), block, "{name}");
        // A pitching moment that damps (negative) and a lift that grows.
        let cm: f64 = got[8].trim().parse().unwrap();
        let cl: f64 = got[0].trim().parse().unwrap();
        assert!(cm < -0.5 && cl > 0.1, "{name}: {got:?}");
        // T1110: the beta-dot column of a symmetric model at zero
        // sideslip has no longitudinal terms (CL, CD, Cm); on plane the
        // fin's delayed sidewash gives a side force.
        for k in [0, 2, 4] {
            let v: f64 = got[2 * k + 1].trim().parse().unwrap();
            assert!(v == 0.0, "{name}: beta-dot row {k}: {got:?}");
        }
        if name == "plane" {
            let cy: f64 = got[3].trim().parse().unwrap();
            assert!(cy < -1e-4, "{got:?}");
        }
    }
    // The wing-tail state is alpha 3 (the axis turn is not trivial).
    let (_, solver) = session(&wt, &wt_mesh, "a a 3\nx\n\n");
    let (t, _) = solver.last.as_ref().unwrap();
    assert!((t.point.alpha.to_degrees() - 3.0).abs() < 1e-12);
}

#[test]
fn stability_axis_moments_and_layout() {
    let d = LagDerivatives {
        cf: [0.0; 3],
        cm: [1.0, -2.5, 0.0],
        cl: 1.25,
        cd: 0.0125,
        cy: 0.0,
    };
    let b = LagDerivatives {
        cf: [0.0; 3],
        cm: [0.0, 0.0, -0.5],
        cl: 0.0,
        cd: 0.0,
        cy: 0.375,
    };
    let want = "\n VOLAR: alpha-dot and beta-dot derivatives (lagged wake, not in AVL)...\n\n\
                \x20                       alpha-dot             beta-dot\n\
                \x20                 ----------------     ----------------\n\
                \x20z' force CL |   CLad =   1.250000    CLbd =   0.000000\n\
                \x20y  force CY |   CYad =   0.000000    CYbd =   0.375000\n\
                \x20x  force CD |   CDad =   0.012500    CDbd =   0.000000\n\
                \x20x' mom.  Cl'|   Clad =  -0.866025    Clbd =   0.250000\n\
                \x20y  mom.  Cm |   Cmad =  -2.500000    Cmbd =   0.000000\n\
                \x20z' mom.  Cn'|   Cnad =   0.500000    Cnbd =   0.433013\n";
    // ST's standard axes (dir -1) at 30 degrees: Cl' = -cos 30,
    // Cn' = +sin 30 from a pure geometry-axis roll moment; a pure yaw
    // moment -0.5 gives Cl' = 0.5 sin 30 and Cn' = 0.5 cos 30.
    assert_eq!(alpha_dot_text(&d, &b, 30f64.to_radians(), -1.0), want);
    // Geometric axes (dir +1) flip roll and yaw only.
    let geometric = alpha_dot_text(&d, &b, 30f64.to_radians(), 1.0);
    assert!(
        geometric.contains("Clad =   0.866025    Clbd =  -0.250000\n"),
        "{geometric}"
    );
    assert!(
        geometric.contains("Cnad =  -0.500000    Cnbd =  -0.433013\n"),
        "{geometric}"
    );
    assert!(
        geometric.contains("Cmad =  -2.500000    Cmbd =   0.000000\n"),
        "{geometric}"
    );
}
