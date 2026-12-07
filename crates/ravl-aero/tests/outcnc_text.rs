//! T386: the spanloading file of the `CN` command (OUTCNC: one line of
//! eight numbers per strip) against AVL's own file of the first run case
//! of the six solver samples (`reference/outputs/<case>/text/cn-1.txt`;
//! T360), with AVL's numbers in full precision from the same session's
//! `mrf/cn-1.txt`.
//!
//! AVL's numbers through the writer must give AVL's text byte for byte.
//! RAVL's own values must equal AVL's to 1e-10 of each column's largest,
//! and its text AVL's in every line but for the sign of a printed zero,
//! with the lines equal byte for byte counted and pinned.

mod common;

use common::assert_lines_covered;

use common::{compare_mrf, load_case, printed_point, solved, unsigned_zeros};
use ravl_aero::{
    AxisOptions, Listing, SolvedState, SpanloadRow, spanload_mrf, spanload_rows, spanload_text,
};
use ravl_testdata::{CommandFormat, SOLVER_CASES, command_output, reference_case};

/// Lines of the six files, and how many of them RAVL's own text equals
/// byte for byte.
const COVERED: (usize, usize) = (421, 409);

const TOL: f64 = 1e-10;

/// AVL's rows of `mrf/cn-1.txt`.
fn mrf_rows(name: &str) -> Vec<SpanloadRow> {
    let raw = command_output(name, CommandFormat::Mrf, "cn")
        .unwrap()
        .replace("\r\n", "\n");
    let lines: Vec<&str> = raw.lines().collect();
    assert_eq!(
        &lines[..3],
        [
            "CNC",
            "VERSION 1.0",
            "Strip Loadings:  XM, YM, ZM, CNCM, CLM, CHM, DYM, ASM"
        ],
        "{name}"
    );
    assert!(lines[3].ends_with("| # strips"), "{name}");
    let n: usize = lines[3].split('|').next().unwrap().trim().parse().unwrap();
    assert_eq!(lines.len(), 4 + n, "{name}");
    lines[4..]
        .iter()
        .map(|l| {
            let v: Vec<f64> = l.split_whitespace().map(|t| t.parse().unwrap()).collect();
            assert_eq!(v.len(), 8, "{name}");
            SpanloadRow {
                mid: [v[0], v[1], v[2]],
                cnc: v[3],
                cl: v[4],
                chord: v[5],
                width: v[6],
                area: v[7],
            }
        })
        .collect()
}

/// (lines, lines equal byte for byte, worst value error) for one sample.
fn check(name: &str) -> (usize, usize, f64) {
    let (case, mesh) = load_case(name);
    let text = command_output(name, CommandFormat::Text, "cn")
        .unwrap()
        .replace("\r\n", "\n");

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let avl = mrf_rows(name);
    assert_eq!(avl.len(), mesh.strips.len(), "{name}");
    assert_eq!(
        spanload_text(&avl),
        text,
        "{name}: AVL's numbers through the writer"
    );

    // T711: and through the MRF writer, AVL's MRF file byte for byte.
    let raw = command_output(name, CommandFormat::Mrf, "cn")
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(
        spanload_mrf(&avl),
        raw,
        "{name}: AVL's numbers through the MRF writer"
    );

    // RAVL's own values and text at the state AVL printed.
    let st = &reference_case(name).unwrap().stability[0];
    let p = printed_point(&case, st, 0, name);
    let sol = solved(&case, &mesh, &p, 0, true).unwrap();
    let mine = spanload_rows(&mesh, &sol, p.xyz_ref);
    // A column AVL has all zero (no lift at zero incidence: testdes) is
    // measured against the file's largest value instead.
    let file_peak = avl
        .iter()
        .flat_map(|r| r.values())
        .fold(0.0f64, |m, v| m.max(v.abs()));
    let mut worst = 0.0f64;
    for c in 0..8 {
        let peak = avl.iter().fold(0.0f64, |m, r| m.max(r.values()[c].abs()));
        let scale = if peak > 0.0 { peak } else { file_peak };
        for (j, (g, w)) in mine.iter().zip(&avl).enumerate() {
            let err = (g.values()[c] - w.values()[c]).abs() / scale;
            assert!(
                err <= TOL,
                "{name} strip {} column {c}: {} vs {} ({err:e})",
                j + 1,
                g.values()[c],
                w.values()[c]
            );
            if peak > 0.0 {
                worst = worst.max(err);
            }
        }
    }
    // T711: RAVL's own MRF file against AVL's, each number to TOL of its
    // line's largest (the columns were checked above).
    compare_mrf(&format!("{name} mrf/cn-1"), &spanload_mrf(&mine), &raw, TOL);
    let own = spanload_text(&mine);
    // T723: the listing builder gives the same text.
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &p,
        solution: &sol,
        run_case: 0,
        axes: AxisOptions::default(),
    };
    assert_eq!(
        state.listing(Listing::Cn, false),
        spanload_text(&mine),
        "{name}: the listing builder"
    );
    let want: Vec<&str> = text.lines().collect();
    let got: Vec<&str> = own.lines().collect();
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
    (want.len(), exact, worst)
}

#[test]
fn the_spanloading_file_is_avls() {
    let mut total = (0, 0);
    for name in SOLVER_CASES {
        let (lines, exact, worst) = check(name);
        eprintln!("{name}: {exact} of {lines} lines byte for byte, worst {worst:e}");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED);
}
