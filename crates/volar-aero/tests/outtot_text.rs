//! T359: the total-forces listing of the `FT` command (`OUTTOT`) against
//! AVL's own listing of the first run case of the six solver samples
//! (`reference/outputs/<case>/text/ft-1.txt`; T360), with AVL's numbers in
//! full precision from the main session's MRF file (`ft-1.txt`).
//!
//! AVL's listings hold rounding noise (a roll moment of 1e-19 printed as
//! `-0.00000`) that no other program repeats sign for sign. So the format
//! is checked by writing the listing from AVL's own full-precision
//! numbers, which must give AVL's text byte for byte, and VOLAR's own
//! listing must equal AVL's in every line none of whose numbers is noise.

mod common;

use common::assert_lines_covered;

use common::{Source, as_refs, load_case, mrf_values, printed_point, solved, unsigned_zeros};
use volar_aero::{
    AxisOptions, Listing, SolvedState, TotalForceHeader, TotalForceValues, references,
    total_force_values, total_forces_text,
};
use volar_testdata::{
    CASE2_CASES, CommandFormat, SIDESLIP_CASES, SOLVER_CASES, parse_mrf, workspace_root,
};

/// A number below this (and not zero) is rounding noise.
const NOISE: f64 = 1e-9;

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte (the rest hold noise and equal it but for the
/// sign of a printed zero).
const COVERED: (usize, usize) = (210, 170);
/// The same at the sideslipped state (vanilla and bd).
const COVERED_S: (usize, usize) = (68, 68);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (69, 56);

/// The numbers of each listing line, by line index (the lines that carry
/// numbers from [`TotalForceValues`] or the deflections).
fn line_numbers(v: &TotalForceValues, controls: &[f64], designs: &[f64]) -> Vec<(usize, Vec<f64>)> {
    let mut out = vec![
        (15, vec![v.alpha, v.pb2v, v.pb2v_s]),
        (16, vec![v.beta, v.qc2v]),
        (17, vec![v.mach, v.rb2v, v.rb2v_s]),
        (19, vec![v.cx, v.cl_roll, v.cl_roll_s]),
        (20, vec![v.cy, v.cm]),
        (21, vec![v.cz, v.cn, v.cn_s]),
        (23, vec![v.cl]),
        (24, vec![v.cd]),
        (25, vec![v.cdv, v.cdi]),
        (26, vec![v.clff, v.cdff]),
        (27, vec![v.cyff, v.e]),
    ];
    out.extend(controls.iter().enumerate().map(|(k, d)| (29 + k, vec![*d])));
    let first = 30 + controls.len();
    out.extend(
        designs
            .iter()
            .enumerate()
            .map(|(k, d)| (first + k, vec![*d])),
    );
    out
}

fn noisy(x: f64) -> bool {
    x != 0.0 && x.abs() < NOISE
}

/// (lines, lines compared on VOLAR's own text) for one sample.
fn check(src: Source) -> (usize, usize) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    // The MRF parser trims its text lines; the titles' leading blanks
    // count, so they come from the file itself.
    let ft_raw = if src.sideslip || src.second {
        src.output(CommandFormat::Mrf, "ft")
    } else {
        std::fs::read_to_string(
            workspace_root().join(format!("reference/outputs/{}/ft-1.txt", src.name)),
        )
        .unwrap()
        .replace("\r\n", "\n")
    };
    let ft = &parse_mrf(&ft_raw).unwrap();
    let text = src.output(CommandFormat::Text, "ft");
    let refs = references(&case.avl.header);
    let s = |k: &str| ft.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    let raw: Vec<&str> = ft_raw.lines().collect();
    assert_eq!(raw[3].trim(), ft.title, "{name}");
    let axis = raw
        .iter()
        .position(|l| l.starts_with("Standard axis"))
        .unwrap_or_else(|| panic!("{name}: no axis line"));
    let (title, run_title) = (raw[3], raw[axis + 1]);

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let avl_head = TotalForceHeader {
        title,
        n_surfaces: s("# surfaces") as usize,
        n_strips: s("# strips") as usize,
        n_vortices: s("# vortices") as usize,
        refs,
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        axes: AxisOptions::default(),
        run_title,
    };
    assert_eq!(
        [s("Sref"), s("Cref"), s("Bref")],
        [refs.sref, refs.cref, refs.bref]
    );
    let avl = mrf_values(ft, name);
    let (controls, designs) = (ft.controls.clone(), ft.designs.clone());
    let written = total_forces_text(&avl_head, &avl, &as_refs(&controls), &as_refs(&designs));
    assert_eq!(written, text, "{name}: AVL's numbers through the writer");

    // VOLAR's own listing at the state AVL printed.
    let p = printed_point(&case, ft, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
    let own = total_force_values(&p, &sol, refs, AxisOptions::default());
    let run_name = match &case.run {
        volar_io::case::RunFile::Read { tables, .. } => tables.titles[src.run_index()]
            .clone()
            .unwrap_or_else(|| "-unnamed-".to_string()),
        _ => volar_io::run::tables::UNNAMED.to_string(),
    };
    assert_eq!(run_name, run_title.trim_end(), "{name}");
    let head = TotalForceHeader {
        title: &case.avl.header.title,
        n_surfaces: mesh.surfaces.len(),
        n_strips: mesh.strips.len(),
        n_vortices: mesh.vortices.len(),
        refs,
        xyz_ref: p.xyz_ref,
        axes: AxisOptions::default(),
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
        ft.designs.iter().all(|d| d.1 == 0.0),
        "{name}: designs at zero"
    );
    let mine = total_forces_text(&head, &own, &own_controls, &own_designs);

    let control_values: Vec<f64> = controls.iter().map(|c| c.1).collect();
    let design_values: Vec<f64> = designs.iter().map(|c| c.1).collect();
    let own_control_values: Vec<f64> = own_controls.iter().map(|c| c.1).collect();
    let own_design_values = vec![0.0; own_designs.len()];
    let avl_numbers = line_numbers(&avl, &control_values, &design_values);
    let own_numbers = line_numbers(&own, &own_control_values, &own_design_values);
    let noise: Vec<usize> = avl_numbers
        .iter()
        .zip(&own_numbers)
        .filter(|((_, a), (_, b))| a.iter().chain(b).any(|x| noisy(*x)))
        .map(|((i, _), _)| *i)
        .collect();
    // T723: the listing builder gives the same text.
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &p,
        solution: &sol,
        run_case: src.run_index(),
        axes: AxisOptions::default(),
    };
    assert_eq!(state.text(Listing::Ft), mine, "{name}: the listing builder");
    let want: Vec<&str> = text.lines().collect();
    let got: Vec<&str> = mine.lines().collect();
    assert_eq!(got.len(), want.len(), "{name}");
    let mut compared = 0;
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        if noise.contains(&i) {
            // Noise prints as a signed zero: equal but for that sign.
            assert_eq!(
                unsigned_zeros(g),
                unsigned_zeros(w),
                "{name}: line {}",
                i + 1
            );
            continue;
        }
        assert_eq!(g, w, "{name}: line {}", i + 1);
        compared += 1;
    }
    assert!(mine.ends_with('\n'));
    (want.len(), compared)
}

#[test]
fn the_total_forces_listing_is_avls() {
    let mut total = (0, 0);
    for name in SOLVER_CASES {
        let (lines, compared) = check(Source::first(name));
        eprintln!("{name}: {compared} of {lines} lines compared");
        total = (total.0 + lines, total.1 + compared);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED);
}

/// T725/T726: the same checks at the sideslipped state of T390 (vanilla
/// and bd at beta 4 deg with roll and yaw rates and the rudder at 5 deg).
#[test]
fn the_sideslipped_total_forces_listing_is_avls() {
    let mut total = (0, 0);
    for name in SIDESLIP_CASES {
        let (lines, compared) = check(Source::sideslipped(name));
        eprintln!("{name} -s: {compared} of {lines} lines compared");
        total = (total.0 + lines, total.1 + compared);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_S);
}

/// T1284: run case 2 of bd and supra (T727's `<cmd>-2.txt`), as the
/// first run case is checked.
#[test]
fn the_sideslipped_total_forces_listing_is_avls_at_run_case_2() {
    let mut total = (0, 0);
    for name in CASE2_CASES {
        let (lines, compared) = check(Source::second_case(name));
        eprintln!("{name} -2: {compared} of {lines} lines compared");
        total = (total.0 + lines, total.1 + compared);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
}
