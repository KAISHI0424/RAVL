//! T369: the listing of the `SB` command (OUTTOT's total forces, then
//! DERMATB's body-axis derivatives) against AVL's own listing of the
//! first run case of the six solver samples
//! (`reference/outputs/<case>/text/sb-1.txt`; T360), with AVL's numbers in
//! full precision from the same session's MRF listing (`mrf/sb-1.txt`).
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
use volar_aero::{
    AxisOptions, BodyAxisDeriv, BodyAxisDerivatives, Listing, SolvedState, TotalForceHeader,
    body_axis_derivatives, body_axis_derivatives_mrf, body_axis_derivatives_text, references,
    total_force_values, total_forces_mrf, total_forces_text,
};
use volar_testdata::{
    CASE2_CASES, CommandFormat, MrfFile, SOLVER_CASES, parse_mrf, reference_case,
};

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (407, 336);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (142, 123);

/// VOLAR's own MRF file against AVL's: every number to this part of its
/// line's largest (labels and layout byte for byte).
const MRF_TOL: f64 = 1e-12;

const ROWS: [&str; 6] = ["CX", "CY", "CZ", "Cl", "Cm", "Cn"];

/// AVL's six values for a state variable (`u` ... `r`).
fn state(sb: &MrfFile, s: char, what: &str) -> BodyAxisDeriv {
    let v = ROWS.map(|q| {
        sb.scalar(&format!("{q}{s}"))
            .unwrap_or_else(|| panic!("{what}: no {q}{s}"))
    });
    BodyAxisDeriv {
        cx: v[0],
        cy: v[1],
        cz: v[2],
        cl: v[3],
        cm: v[4],
        cn: v[5],
    }
}

/// AVL's columns for the controls (`d`) or designs (`g`).
fn variables(sb: &MrfFile, n: usize, letter: char, what: &str) -> Vec<BodyAxisDeriv> {
    let get = |q: &str| -> Vec<f64> {
        let key = format!("{q}{letter}*");
        let v = match sb.vector(&key) {
            Some(v) => v.to_vec(),
            None if n == 0 => Vec::new(),
            None => vec![
                sb.scalar(&key)
                    .unwrap_or_else(|| panic!("{what}: no {key}")),
            ],
        };
        assert_eq!(v.len(), n, "{what}: {key}");
        v
    };
    let rows = ROWS.map(get);
    (0..n)
        .map(|k| BodyAxisDeriv {
            cx: rows[0][k],
            cy: rows[1][k],
            cz: rows[2][k],
            cl: rows[3][k],
            cm: rows[4][k],
            cn: rows[5][k],
        })
        .collect()
}

/// (lines, lines equal byte for byte) for one sample.
fn check(src: Source) -> (usize, usize) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    let text = src.output(CommandFormat::Text, "sb").replace("\r\n", "\n");
    let sb = parse_mrf(&src.output(CommandFormat::Mrf, "sb"))
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert_eq!(sb.kind, "DERMATB", "{name}");
    let refs = references(&case.avl.header);
    let s = |k: &str| sb.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    let (title, run_title) = mrf_titles(src.name, &format!("mrf/sb-{}.txt", src.tag()));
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
    let avl = BodyAxisDerivatives {
        velocity: ['u', 'v', 'w'].map(|c| state(&sb, c, name)),
        rate: ['p', 'q', 'r'].map(|c| state(&sb, c, name)),
        controls: variables(&sb, sb.control_names.len(), 'd', name),
        designs: variables(&sb, sb.design_names.len(), 'g', name),
    };
    let control_names: Vec<&str> = sb.control_names.iter().map(String::as_str).collect();
    let design_names: Vec<&str> = sb.design_names.iter().map(String::as_str).collect();
    let written = total_forces_text(
        &head,
        &mrf_values(&sb, name),
        &as_refs(&sb.controls),
        &as_refs(&sb.designs),
    ) + &body_axis_derivatives_text(&avl, &control_names, &design_names);
    assert_eq!(written, text, "{name}: AVL's numbers through the writers");
    // T398: and through the MRF writers, AVL's MRF file byte for byte.
    let mrf_raw = src.output(CommandFormat::Mrf, "sb").replace("\r\n", "\n");
    let planes = image_planes(&case.avl.header);
    assert_eq!(
        total_forces_mrf(
            "DERMATB",
            &head,
            planes,
            &mrf_values(&sb, name),
            &as_refs(&sb.controls),
            &as_refs(&sb.designs),
        ) + &body_axis_derivatives_mrf(&avl, &control_names, &design_names),
        mrf_raw,
        "{name}: AVL's numbers through the MRF writers"
    );

    // VOLAR's own listing at the state AVL printed (the SB session's state
    // is the main session's ST state bit for bit: T360).
    let st = &reference_case(src.name).unwrap().stability[src.run_index()];
    let p = printed_point(&case, st, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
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
    let own_control_names = case.avl.control_names();
    let own_design_names = case.avl.design_names();
    let own_controls: Vec<(&str, f64)> = own_control_names
        .iter()
        .copied()
        .zip(p.delcon.iter().copied())
        .collect();
    let own_designs: Vec<(&str, f64)> = own_design_names.iter().map(|n| (*n, 0.0)).collect();
    assert!(
        sb.designs.iter().all(|d| d.1 == 0.0),
        "{name}: designs at zero"
    );
    let mine = total_forces_text(
        &own_head,
        &total_force_values(&p, &sol, refs, axes),
        &own_controls,
        &own_designs,
    ) + &body_axis_derivatives_text(
        &body_axis_derivatives(&sol.totals, axes.dir(), refs),
        &own_control_names,
        &own_design_names,
    );
    // T398: VOLAR's own MRF file against AVL's.
    let own_matrix = body_axis_derivatives(&sol.totals, axes.dir(), refs);
    let worst = compare_mrf(
        &format!("{name} mrf/sb-1"),
        &(total_forces_mrf(
            "DERMATB",
            &own_head,
            planes,
            &total_force_values(&p, &sol, refs, axes),
            &own_controls,
            &own_designs,
        ) + &body_axis_derivatives_mrf(&own_matrix, &own_control_names, &own_design_names)),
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
    assert_eq!(state.text(Listing::Sb), mine, "{name}: the listing builder");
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
fn the_body_axis_listing_is_avls() {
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
fn the_body_axis_listing_is_avls_at_run_case_2() {
    let mut total = (0, 0);
    for name in CASE2_CASES {
        let (lines, exact) = check(Source::second_case(name));
        eprintln!("{name} -2: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
}
