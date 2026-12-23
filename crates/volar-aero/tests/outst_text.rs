//! T368: the listing of the `ST` command (OUTTOT's total forces, then
//! DERMATS's stability derivatives) against AVL's own listing of the
//! first run case of the six solver samples
//! (`reference/outputs/<case>/text/st-1.txt`; T360), with AVL's numbers in
//! full precision from the main session's MRF file (`st-1.txt`).
//!
//! As for T359: AVL's own numbers through the writers must give AVL's
//! text byte for byte, and VOLAR's own listing must equal it in every line
//! but for the sign of a printed zero (rounding noise), with the lines
//! that are equal byte for byte counted and pinned.

mod common;

use common::assert_lines_covered;

use common::{
    Source, as_refs, load_case, mrf_titles, mrf_values, printed_point, solved, unsigned_zeros,
};
use volar_aero::tpforc::FarFieldValues;
use volar_aero::{
    AxisOptions, ForceDerivatives, Listing, MomentDerivatives, SolvedState, StabilityDeriv,
    StabilitySummary, TotalForceHeader, VariableColumn, VariableDerivative, force_derivatives,
    moment_derivatives, references, stability_derivatives_text, stability_rates, stability_summary,
    total_force_values, total_forces_text, variable_derivatives, vinfab,
};
use volar_testdata::{CASE2_CASES, CommandFormat, MrfFile, SOLVER_CASES};

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (443, 368);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (156, 135);

const XNP: &str = "Neutral point Xnp";
const SPIRAL: &str = "Clb Cnr / Clr Cnb ( > 1 if spirally stable )";

fn row(st: &MrfFile, q: &str, what: &str) -> StabilityDeriv {
    let s = |k: String| st.scalar(&k).unwrap_or_else(|| panic!("{what}: no {k}"));
    StabilityDeriv {
        alpha: s(format!("{q}a")),
        beta: s(format!("{q}b")),
        p: s(format!("{q}p")),
        q: s(format!("{q}q")),
        r: s(format!("{q}r")),
    }
}

fn per_variable(st: &MrfFile, key: &str, n: usize, what: &str) -> Vec<f64> {
    let v = match st.vector(key) {
        Some(v) => v.to_vec(),
        None => vec![st.scalar(key).unwrap_or_else(|| panic!("{what}: no {key}"))],
    };
    assert_eq!(v.len(), n, "{what}: {key}");
    v
}

/// AVL's columns for the controls (`d`) or designs (`g`).
fn mrf_columns<'a>(
    st: &MrfFile,
    names: &'a [String],
    letter: char,
    what: &str,
) -> Vec<VariableColumn<'a>> {
    let n = names.len();
    if n == 0 {
        return Vec::new();
    }
    let get = |q: &str| per_variable(st, &format!("{q}{letter}*"), n, what);
    let (cl, cy, cd, roll, pitch, yaw, cdff, e) = (
        get("CL"),
        get("CY"),
        get("CD"),
        get("Cl"),
        get("Cm"),
        get("Cn"),
        get("CDff"),
        get("e"),
    );
    (0..n)
        .map(|k| VariableColumn {
            name: &names[k],
            derivs: VariableDerivative {
                cl: cl[k],
                cy: cy[k],
                cd: cd[k],
                roll: roll[k],
                pitch: pitch[k],
                yaw: yaw[k],
            },
            far_field: FarFieldValues {
                cl: 0.0,
                cy: 0.0,
                cd: cdff[k],
                spanef: e[k],
            },
        })
        .collect()
}

fn missing(x: f64) -> Option<f64> {
    (x != StabilitySummary::MISSING).then_some(x)
}

/// (lines, lines equal byte for byte) for one sample.
fn check(src: Source) -> (usize, usize) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    // Run case 1: the main session's ST file; run case 2: the command
    // session's own (its printed noise signs go with its text).
    let st = &src.st();
    let text = src.output(CommandFormat::Text, "st").replace("\r\n", "\n");
    let refs = references(&case.avl.header);
    let s = |k: &str| st.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    let (title, run_title) = mrf_titles(
        src.name,
        if src.second {
            "mrf/st-2.txt"
        } else {
            "st-1.txt"
        },
    );
    let axes = AxisOptions::default();

    // AVL's numbers through the writers: AVL's text, byte for byte.
    let head = TotalForceHeader {
        title: &title,
        n_surfaces: s("# surfaces") as usize,
        n_strips: s("# strips") as usize,
        n_vortices: s("# vortices") as usize,
        refs,
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        axes,
        run_title: &run_title,
    };
    let control_values: Vec<(String, f64)> = st.controls.clone();
    let design_values: Vec<(String, f64)> = st.designs.clone();
    let force = ForceDerivatives {
        cl: row(st, "CL", name),
        cy: row(st, "CY", name),
        cd: row(st, "CD", name),
    };
    let moment = MomentDerivatives {
        cl: row(st, "Cl", name),
        cm: row(st, "Cm", name),
        cn: row(st, "Cn", name),
    };
    let summary = StabilitySummary {
        neutral_point: missing(s(XNP)),
        spiral: missing(s(SPIRAL)),
    };
    let controls = mrf_columns(st, &st.control_names, 'd', name);
    let designs = mrf_columns(st, &st.design_names, 'g', name);
    let written = total_forces_text(
        &head,
        &mrf_values(st, name),
        &as_refs(&control_values),
        &as_refs(&design_values),
    ) + &stability_derivatives_text(&force, &moment, &controls, &designs, &summary);
    assert_eq!(written, text, "{name}: AVL's numbers through the writers");

    // VOLAR's own listing at the state AVL printed.
    let p = printed_point(&case, st, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
    let dir = axes.dir();
    let fs = vinfab(p.alpha, p.beta);
    let rates = stability_rates(p.wrot, p.alpha, dir);
    let t = &sol.totals;
    let run_name = match &case.run {
        volar_io::case::RunFile::Read { tables, .. } => tables.titles[src.run_index()]
            .clone()
            .unwrap_or_else(|| volar_io::run::tables::UNNAMED.to_string()),
        _ => volar_io::run::tables::UNNAMED.to_string(),
    };
    let own_head = TotalForceHeader {
        title: &case.avl.header.title,
        n_surfaces: mesh.surfaces.len(),
        n_strips: mesh.strips.len(),
        n_vortices: mesh.vortices.len(),
        refs,
        xyz_ref: p.xyz_ref,
        axes,
        run_title: &run_name,
    };
    let control_names = case.avl.control_names();
    let design_names = case.avl.design_names();
    let own_controls: Vec<(&str, f64)> = control_names
        .iter()
        .copied()
        .zip(p.delcon.iter().copied())
        .collect();
    let own_designs: Vec<(&str, f64)> = design_names.iter().map(|n| (*n, 0.0)).collect();
    assert!(
        st.designs.iter().all(|d| d.1 == 0.0),
        "{name}: designs at zero"
    );
    let (dc, dg) = variable_derivatives(t, p.alpha, dir);
    let own_control_columns: Vec<VariableColumn> = control_names
        .iter()
        .zip(&dc)
        .zip(&sol.far_field.d)
        .map(|((n, d), f)| VariableColumn {
            name: n,
            derivs: *d,
            far_field: *f,
        })
        .collect();
    let own_design_columns: Vec<VariableColumn> = design_names
        .iter()
        .zip(&dg)
        .zip(&sol.far_field.g)
        .map(|((n, d), f)| VariableColumn {
            name: n,
            derivs: *d,
            far_field: *f,
        })
        .collect();
    let mine = total_forces_text(
        &own_head,
        &total_force_values(&p, &sol, refs, axes),
        &own_controls,
        &own_designs,
    ) + &stability_derivatives_text(
        &force_derivatives(t, &fs, &rates, refs),
        &moment_derivatives(t, &fs, &rates, p.alpha, dir, refs),
        &own_control_columns,
        &own_design_columns,
        &stability_summary(t, &fs, &rates, p.alpha, p.xyz_ref[0], refs),
    );

    // T723: the listing builder gives the same text.
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &p,
        solution: &sol,
        run_case: src.run_index(),
        axes: AxisOptions::default(),
    };
    assert_eq!(state.text(Listing::St), mine, "{name}: the listing builder");
    let want: Vec<&str> = text.lines().collect();
    let got: Vec<&str> = mine.lines().collect();
    assert_eq!(got.len(), want.len(), "{name}");
    let mut exact = 0;
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        if g == w {
            exact += 1;
        } else {
            assert_eq!(
                unsigned_zeros(g),
                unsigned_zeros(w),
                "{name}: line {}",
                i + 1
            );
        }
    }
    (want.len(), exact)
}

#[test]
fn the_stability_listing_is_avls() {
    let mut total = (0, 0);
    for name in SOLVER_CASES {
        let (lines, exact) = check(Source::first(name));
        eprintln!("{name}: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED);
}

/// T1284: run case 2 of bd and supra (T727's `<cmd>-2.txt`), as the
/// first run case is checked.
#[test]
fn the_stability_listing_is_avls_at_run_case_2() {
    let mut total = (0, 0);
    for name in CASE2_CASES {
        let (lines, exact) = check(Source::second_case(name));
        eprintln!("{name} -2: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
}
