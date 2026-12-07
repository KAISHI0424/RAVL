//! T359: the total-forces listing of the `FT` command (`OUTTOT`) against
//! AVL's own listing of the first run case of the six solver samples
//! (`reference/outputs/<case>/text/ft-1.txt`; T360), with AVL's numbers in
//! full precision from the main session's MRF file (`ft-1.txt`).
//!
//! AVL's listings hold rounding noise (a roll moment of 1e-19 printed as
//! `-0.00000`) that no other program repeats sign for sign. So the format
//! is checked by writing the listing from AVL's own full-precision
//! numbers, which must give AVL's text byte for byte, and RAVL's own
//! listing must equal AVL's in every line none of whose numbers is noise.

mod common;

use common::{load_case, printed_point, solved};
use ravl_aero::{
    AxisOptions, TotalForceHeader, TotalForceValues, references, total_force_values,
    total_forces_text,
};
use ravl_testdata::{
    CommandFormat, MrfFile, SOLVER_CASES, command_output, reference_case, workspace_root,
};

/// A number below this (and not zero) is rounding noise.
const NOISE: f64 = 1e-9;

/// Lines of the six listings, and how many of them RAVL's own text
/// equals byte for byte (the rest hold noise and equal it but for the
/// sign of a printed zero).
const COVERED: (usize, usize) = (210, 170);

fn mrf_values(ft: &MrfFile, what: &str) -> TotalForceValues {
    let s = |k: &str| ft.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    TotalForceValues {
        alpha: s("Alpha"),
        pb2v: s("pb/2V"),
        pb2v_s: s("p'b/2V"),
        beta: s("Beta"),
        qc2v: s("qc/2V"),
        mach: s("Mach"),
        rb2v: s("rb/2V"),
        rb2v_s: s("r'b/2V"),
        cx: s("CXtot"),
        cl_roll: s("Cltot"),
        cl_roll_s: s("Cl'tot"),
        cy: s("CYtot"),
        cm: s("Cmtot"),
        cz: s("CZtot"),
        cn: s("Cntot"),
        cn_s: s("Cn'tot"),
        cl: s("CLtot"),
        cd: s("CDtot"),
        cdv: s("CDvis"),
        cdi: s("CDind"),
        clff: s("CLff"),
        cdff: s("CDff"),
        cyff: s("CYff"),
        e: s("e"),
    }
}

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

fn as_refs(list: &[(String, f64)]) -> Vec<(&str, f64)> {
    list.iter().map(|(n, v)| (n.as_str(), *v)).collect()
}

/// A line with each printed negative zero (`-0.00000` and the like)
/// turned into a positive one.
fn unsigned_zeros(line: &str) -> String {
    ["-0.0000000", "-0.00000", "-0.0000", "-0.000"]
        .iter()
        .fold(line.to_string(), |l, z| {
            let plus = format!(" {}", &z[1..]);
            l.split(z)
                .enumerate()
                .map(|(i, part)| {
                    // Only a whole field: the zero must not go on with a digit.
                    if i > 0 && part.starts_with(|c: char| c.is_ascii_digit()) {
                        format!("{z}{part}")
                    } else if i > 0 {
                        format!("{plus}{part}")
                    } else {
                        part.to_string()
                    }
                })
                .collect()
        })
}

fn noisy(x: f64) -> bool {
    x != 0.0 && x.abs() < NOISE
}

/// (lines, lines compared on RAVL's own text) for one sample.
fn check(name: &str) -> (usize, usize) {
    let (case, mesh) = load_case(name);
    let main = reference_case(name).unwrap();
    let ft = &main.forces[0];
    let text = command_output(name, CommandFormat::Text, "ft")
        .unwrap()
        .replace("\r\n", "\n");
    let refs = references(&case.avl.header);
    let s = |k: &str| ft.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    // The MRF parser trims its text lines; the titles' leading blanks
    // count, so they come from the file itself.
    let raw = std::fs::read_to_string(
        workspace_root().join(format!("reference/outputs/{name}/ft-1.txt")),
    )
    .unwrap()
    .replace("\r\n", "\n");
    let raw: Vec<&str> = raw.lines().collect();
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

    // RAVL's own listing at the state AVL printed.
    let p = printed_point(&case, ft, 0, name);
    let sol = solved(&case, &mesh, &p, 0, true).unwrap();
    let own = total_force_values(&p, &sol, refs, AxisOptions::default());
    let run_name = match &case.run {
        ravl_io::case::RunFile::Read { tables, .. } => tables.titles[0]
            .clone()
            .unwrap_or_else(|| "-unnamed-".to_string()),
        _ => ravl_io::run::tables::UNNAMED.to_string(),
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
        let (lines, compared) = check(name);
        eprintln!("{name}: {compared} of {lines} lines compared");
        total = (total.0 + lines, total.1 + compared);
    }
    assert_eq!(total, COVERED);
}
