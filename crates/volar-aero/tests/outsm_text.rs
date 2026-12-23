//! T392: the listing of the `SM` command (OUTTOT's total forces, then
//! DERMATM's derivatives: forces in stability axes, moments about the
//! body axes) against AVL's own listing of the first run case of the six
//! solver samples (`reference/outputs/<case>/text/sm-1.txt`; T360), with
//! AVL's numbers in full precision from the same session's MRF listing
//! (`mrf/sm-1.txt`).
//!
//! AVL's machine-readable SM listing has no `CDg*` row, which the text
//! prints: those numbers come from the main session's ST listing
//! (`st-1.txt`), whose drag derivatives are DERMATM's own (the forces are
//! in stability axes in both) at the same state bit for bit (T360).
//!
//! As for T359 and T368: AVL's own numbers through the writers must give
//! AVL's text byte for byte, and VOLAR's own listing must equal it in every
//! line but for the sign of a printed zero (rounding noise), with the
//! lines that are equal byte for byte counted and pinned.

mod common;

use common::assert_lines_covered;

use common::{
    Source, as_refs, compare_mrf, load_case, mrf_titles, mrf_values, printed_point, solved,
    unsigned_zeros,
};
use volar_aero::aic::image_planes;
use volar_aero::tpforc::FarFieldValues;
use volar_aero::{
    AxisOptions, ForceDerivatives, Listing, MomentDerivatives, SolvedState, StabilityDeriv,
    StabilitySummary, TotalForceHeader, VariableColumn, VariableDerivative,
    body_moment_derivatives, body_moment_derivatives_mrf, body_moment_derivatives_text, references,
    stability_rates, total_force_values, total_forces_mrf, total_forces_text, vinfab,
};
use volar_testdata::{
    CASE2_CASES, CommandFormat, MrfFile, SOLVER_CASES, parse_mrf, reference_case,
};

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (437, 361);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (154, 133);

/// VOLAR's own MRF file against AVL's: every number to this part of its
/// line's largest (labels and layout byte for byte).
const MRF_TOL: f64 = 1e-12;

const XNP: &str = "Neutral point Xnp";
const SPIRAL: &str = "Clb Cnr / Clr Cnb ( > 1 if spirally stable )";

fn row(m: &MrfFile, q: &str, what: &str) -> StabilityDeriv {
    let s = |k: String| m.scalar(&k).unwrap_or_else(|| panic!("{what}: no {k}"));
    StabilityDeriv {
        alpha: s(format!("{q}a")),
        beta: s(format!("{q}b")),
        p: s(format!("{q}p")),
        q: s(format!("{q}q")),
        r: s(format!("{q}r")),
    }
}

fn per_variable(m: &MrfFile, key: &str, n: usize, what: &str) -> Vec<f64> {
    let v = match m.vector(key) {
        Some(v) => v.to_vec(),
        None => vec![m.scalar(key).unwrap_or_else(|| panic!("{what}: no {key}"))],
    };
    assert_eq!(v.len(), n, "{what}: {key}");
    v
}

/// AVL's columns for the controls (`d`) or designs (`g`); the drag row
/// comes from `drag`'s listing.
fn mrf_columns<'a>(
    sm: &MrfFile,
    drag: &MrfFile,
    names: &'a [String],
    letter: char,
    what: &str,
) -> Vec<VariableColumn<'a>> {
    let n = names.len();
    if n == 0 {
        return Vec::new();
    }
    let get = |q: &str| per_variable(sm, &format!("{q}{letter}*"), n, what);
    let (cl, cy, roll, pitch, yaw, cdff, e) = (
        get("CL"),
        get("CY"),
        get("Cl"),
        get("Cm"),
        get("Cn"),
        get("CDff"),
        get("e"),
    );
    let cd = per_variable(drag, &format!("CD{letter}*"), n, what);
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
    let st = &reference_case(src.name).unwrap().stability[src.run_index()];
    let text = src.output(CommandFormat::Text, "sm").replace("\r\n", "\n");
    let sm = parse_mrf(&src.output(CommandFormat::Mrf, "sm"))
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert_eq!(sm.kind, "DERMATM", "{name}");
    assert!(
        sm.vector("CDg*").is_none() && sm.scalar("CDg*").is_none(),
        "{name}: the MRF listing has no CDg* row"
    );
    let refs = references(&case.avl.header);
    let s = |k: &str| sm.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    let (title, run_title) = mrf_titles(src.name, &format!("mrf/sm-{}.txt", src.tag()));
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
    let force = ForceDerivatives {
        cl: row(&sm, "CL", name),
        cy: row(&sm, "CY", name),
        cd: row(&sm, "CD", name),
    };
    let moment = MomentDerivatives {
        cl: row(&sm, "Cl", name),
        cm: row(&sm, "Cm", name),
        cn: row(&sm, "Cn", name),
    };
    let summary = StabilitySummary {
        neutral_point: missing(s(XNP)),
        spiral: missing(s(SPIRAL)),
    };
    let controls = mrf_columns(&sm, &sm, &sm.control_names, 'd', name);
    let designs = mrf_columns(&sm, st, &sm.design_names, 'g', name);
    let written = total_forces_text(
        &head,
        &mrf_values(&sm, name),
        &as_refs(&sm.controls),
        &as_refs(&sm.designs),
    ) + &body_moment_derivatives_text(&force, &moment, &controls, &designs, &summary);
    assert_eq!(written, text, "{name}: AVL's numbers through the writers");
    // T397: and through the MRF writers, AVL's MRF file byte for byte.
    let mrf_raw = src.output(CommandFormat::Mrf, "sm").replace("\r\n", "\n");
    let planes = image_planes(&case.avl.header);
    assert_eq!(
        total_forces_mrf(
            "DERMATM",
            &head,
            planes,
            &mrf_values(&sm, name),
            &as_refs(&sm.controls),
            &as_refs(&sm.designs),
        ) + &body_moment_derivatives_mrf(&force, &moment, &controls, &designs, &summary),
        mrf_raw,
        "{name}: AVL's numbers through the MRF writers"
    );

    // VOLAR's own listing at the state AVL printed.
    let p = printed_point(&case, st, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
    let dir = axes.dir();
    let m = body_moment_derivatives(
        &sol.totals,
        &vinfab(p.alpha, p.beta),
        &stability_rates(p.wrot, p.alpha, dir),
        dir,
        p.xyz_ref[0],
        refs,
    );
    let own_head = TotalForceHeader {
        title: &case.avl.header.title,
        n_surfaces: mesh.surfaces.len(),
        n_strips: mesh.strips.len(),
        n_vortices: mesh.vortices.len(),
        refs,
        xyz_ref: p.xyz_ref,
        axes,
        run_title: &run_title,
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
        sm.designs.iter().all(|d| d.1 == 0.0),
        "{name}: designs at zero"
    );
    let own_control_columns: Vec<VariableColumn> = control_names
        .iter()
        .zip(&m.controls)
        .zip(&sol.far_field.d)
        .map(|((n, d), f)| VariableColumn {
            name: n,
            derivs: *d,
            far_field: *f,
        })
        .collect();
    let own_design_columns: Vec<VariableColumn> = design_names
        .iter()
        .zip(&m.designs)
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
    ) + &body_moment_derivatives_text(
        &m.forces,
        &m.moments,
        &own_control_columns,
        &own_design_columns,
        &m.summary,
    );
    // T397: VOLAR's own MRF file against AVL's.
    let worst = compare_mrf(
        &format!("{name} mrf/sm-1"),
        &(total_forces_mrf(
            "DERMATM",
            &own_head,
            planes,
            &total_force_values(&p, &sol, refs, axes),
            &own_controls,
            &own_designs,
        ) + &body_moment_derivatives_mrf(
            &m.forces,
            &m.moments,
            &own_control_columns,
            &own_design_columns,
            &m.summary,
        )),
        &mrf_raw,
        MRF_TOL,
    );
    eprintln!("{name}: own MRF file to {worst:e} of each line's largest");

    // T723: the listing builder gives the same text.
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &p,
        solution: &sol,
        run_case: src.run_index(),
        axes: AxisOptions::default(),
    };
    assert_eq!(state.text(Listing::Sm), mine, "{name}: the listing builder");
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
fn the_mixed_axis_listing_is_avls() {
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
fn the_mixed_axis_listing_is_avls_at_run_case_2() {
    let mut total = (0, 0);
    for name in CASE2_CASES {
        let (lines, exact) = check(Source::second_case(name));
        eprintln!("{name} -2: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
}
