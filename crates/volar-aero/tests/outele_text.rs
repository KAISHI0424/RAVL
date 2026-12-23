//! T349: the listing of the `FE` command (OUTELE: each surface's loads,
//! then each strip's geometry and loads and each vortex's loading `dCp`)
//! against AVL's own listing of the first run case of the six solver
//! samples (`reference/outputs/<case>/text/fe-1.txt`; T360).
//!
//! AVL's numbers come in full precision from the same session's
//! `mrf/fe-1.txt` (MRFELE) and must give AVL's text byte for byte. VOLAR's
//! own listing must equal AVL's text in every line but for the sign of a
//! printed zero, with the lines equal byte for byte counted and pinned.

mod common;

use common::assert_lines_covered;

use common::{Source, compare_mrf, load_case, printed_point, solved, unsigned_zeros};
use volar_aero::{
    AxisOptions, ElementRow, ElementStrip, ElementSurface, Listing, SolvedState, SurfaceForceRow,
    element_blocks, element_forces_mrf, element_forces_text, references,
};
use volar_testdata::{CASE2_CASES, CommandFormat, SIDESLIP_CASES, SOLVER_CASES};

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (8180, 7897);
/// The same at the sideslipped state (vanilla and bd).
const COVERED_S: (usize, usize) = (2284, 2284);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (3137, 3069);

/// VOLAR's own MRF file against AVL's: every number to this part of its
/// line's largest (labels and layout byte for byte).
const MRF_TOL: f64 = 1e-10;

fn nums(l: &str) -> Vec<f64> {
    l.split('|')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|t| t.parse().unwrap())
        .collect()
}

/// `mrf/fe-1.txt` as the writer's blocks; `names` keeps the surface
/// names the blocks borrow, and the vortex numbers are checked on the way.
fn mrf_blocks<'a>(name: &str, lines: &[&str], names: &'a [String]) -> Vec<ElementSurface<'a>> {
    assert_eq!(&lines[..2], ["ELE", "VERSION 1.0"], "{name}");
    assert!(lines[6].ends_with("| # surfaces"), "{name}");
    let n = nums(lines[6])[0] as usize;
    assert_eq!(names.len(), n, "{name}");
    let mut at = 7;
    let mut vortex = 1.0;
    let mut out = Vec::new();
    for (k, sname) in names.iter().enumerate() {
        assert_eq!(lines[at], "SURFACE", "{name}");
        assert_eq!(lines[at + 1].trim_end(), sname, "{name}");
        let counts = nums(lines[at + 2]);
        assert_eq!(counts[0], (k + 1) as f64, "{name}");
        let (nk, ns, j1) = (counts[1] as usize, counts[2] as usize, counts[3] as usize);
        let size = nums(lines[at + 3]);
        let l = nums(lines[at + 4]);
        let local = nums(lines[at + 5]);
        assert_eq!(l[6], l[4] - l[7], "{name}: CDi");
        at += 6;
        let mut strips = Vec::new();
        for jj in 0..ns {
            assert_eq!(lines[at], "STRIP", "{name}");
            // '(3(I4),2X,A)': fixed fields, which run together past 999.
            let fixed = |a: usize| -> f64 { lines[at + 1][a..a + 4].trim().parse().unwrap() };
            let head = [fixed(0), fixed(4), fixed(8)];
            assert_eq!(
                head,
                [(j1 + jj) as f64, nk as f64, vortex],
                "{name}: strip head"
            );
            let g = nums(lines[at + 2]);
            let v = nums(lines[at + 3]);
            assert_eq!((g.len(), v.len()), (8, 9), "{name}");
            let elements: Vec<ElementRow> = (0..nk)
                .map(|ii| {
                    let e = nums(lines[at + 4 + ii]);
                    assert_eq!(e[0], vortex + ii as f64, "{name}");
                    ElementRow {
                        mid: [e[1], e[2], e[3]],
                        dx: e[4],
                        slope: e[5],
                        dcp: e[6],
                    }
                })
                .collect();
            vortex += nk as f64;
            strips.push(ElementStrip {
                le: [g[0], g[3], g[6]],
                chord: g[1],
                incidence: g[2],
                width: g[4],
                area: g[5],
                dihedral: g[7],
                cl: v[0],
                cd: v[1],
                cdv: v[2],
                cn: v[3],
                ca: v[4],
                cnc: v[5],
                dwwake: v[6],
                cm_le: v[7],
                cm_c4: v[8],
                elements,
            });
            at += 4 + nk;
        }
        out.push(ElementSurface {
            surface: SurfaceForceRow {
                name: sname,
                area: size[0],
                mean_chord: size[1],
                cl: l[0],
                cl_roll: l[1],
                cy: l[2],
                cy_stability: l[2],
                cm: l[3],
                cd: l[4],
                cn: l[5],
                cdv: l[7],
                cl_local: local[0],
                cd_local: local[1],
            },
            n_chord: nk,
            n_span: ns,
            first_strip: j1,
            strips,
        });
    }
    assert_eq!(lines.len(), at, "{name}");
    out
}

/// (lines, lines equal byte for byte) for one sample.
fn check(src: Source) -> (usize, usize) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    let text = src.output(CommandFormat::Text, "fe");
    let axes = AxisOptions::default();

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let raw = src.output(CommandFormat::Mrf, "fe");
    let lines: Vec<&str> = raw.lines().collect();
    let names: Vec<String> = lines
        .iter()
        .zip(lines.iter().skip(1))
        .filter(|(a, _)| **a == "SURFACE")
        .map(|(_, b)| b.trim_end().to_string())
        .collect();
    let blocks = mrf_blocks(name, &lines, &names);
    let written = element_forces_text(axes, &blocks);
    assert_eq!(written, text, "{name}: AVL's numbers through the writer");
    // T389: and through the MRF writer, AVL's MRF file byte for byte.
    let refs = references(&case.avl.header);
    let r = nums(lines[3]);
    assert_eq!(r, [refs.sref, refs.cref, refs.bref], "{name}: references");
    let x = nums(lines[4]);
    let xyz_ref = [x[0], x[1], x[2]];
    assert_eq!(
        element_forces_mrf(refs, xyz_ref, axes, &blocks),
        raw,
        "{name}: AVL's numbers through the MRF writer"
    );

    // VOLAR's own listing at the state AVL printed.
    let st = &src.st();
    let p = printed_point(&case, st, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
    assert_eq!(p.xyz_ref, xyz_ref, "{name}");
    let own_blocks = element_blocks(&mesh, &sol, p.xyz_ref, axes.dir());
    let mine = element_forces_text(axes, &own_blocks);
    // T389: VOLAR's own MRF file against AVL's.
    let worst = compare_mrf(
        &format!("{name} mrf/fe-1"),
        &element_forces_mrf(refs, p.xyz_ref, axes, &own_blocks),
        &raw,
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
    assert_eq!(state.text(Listing::Fe), mine, "{name}: the listing builder");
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
fn the_element_force_listing_is_avls() {
    let mut total = (0, 0);
    for name in SOLVER_CASES {
        let (lines, exact) = check(Source::first(name));
        eprintln!("{name}: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED);
}

/// T725/T726: the same checks at the sideslipped state of T390 (vanilla
/// and bd at beta 4 deg with roll and yaw rates and the rudder at 5 deg).
#[test]
fn the_sideslipped_element_force_listing_is_avls() {
    let mut total = (0, 0);
    for name in SIDESLIP_CASES {
        let (lines, exact) = check(Source::sideslipped(name));
        eprintln!("{name} -s: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_S);
}

/// T1284: run case 2 of bd and supra (T727's `<cmd>-2.txt`), as the
/// first run case is checked.
#[test]
fn the_sideslipped_element_force_listing_is_avls_at_run_case_2() {
    let mut total = (0, 0);
    for name in CASE2_CASES {
        let (lines, exact) = check(Source::second_case(name));
        eprintln!("{name} -2: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
}
