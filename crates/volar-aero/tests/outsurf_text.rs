//! T348: the listing of the `FN` command (OUTSURF: each surface's loads
//! referred to the configuration's reference values, then to the
//! surface's own area and mean chord) against AVL's own listing of the
//! first run case of the six solver samples
//! (`reference/outputs/<case>/text/fn-1.txt`; T360).
//!
//! AVL's numbers come in full precision from the same session's
//! `mrf/fn-1.txt` (MRFSURF). They must give AVL's text byte for byte; the
//! machine-readable file has `CYSURF` where the text prints `CFSURF(2)`,
//! so the side force through the writer also shows the two agree. VOLAR's
//! own listing must equal AVL's text in every line but for the sign of a
//! printed zero, with the lines equal byte for byte counted and pinned.
//!
//! T388 adds the MRF writer (MRFSURF): AVL's numbers through it give
//! `mrf/fn-1.txt` byte for byte, and VOLAR's own file equals AVL's line for
//! line, numbers to 1e-10 of the largest on their line.

mod common;

use common::assert_lines_covered;

use common::{Source, compare_mrf, load_case, printed_point, solved, unsigned_zeros};
use volar_aero::{
    AxisOptions, Listing, SolvedState, SurfaceForceRow, references, surface_force_rows,
    surface_forces_mrf, surface_forces_text,
};
use volar_testdata::{CASE2_CASES, CommandFormat, SIDESLIP_CASES, SOLVER_CASES};

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (146, 140);
/// The same at the sideslipped state (vanilla and bd).
const COVERED_S: (usize, usize) = (46, 46);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (50, 48);

/// VOLAR's MRF numbers against AVL's (T388): a part of the largest number
/// on the line.
const MRF_TOL: f64 = 1e-10;

/// AVL's surfaces in `mrf/fn-1.txt`: (name, the ten numbers n, Area, CL,
/// CD, Cm, CY, Cn, Cl, CDi, CDv, the six numbers n, Ssurf, Cave, cl, cd,
/// cdv), and the reference point.
#[allow(clippy::type_complexity)]
fn mrf_surfaces(src: Source) -> (Vec<(String, Vec<f64>, Vec<f64>)>, [f64; 3]) {
    let name = &src.label();
    let raw = src.output(CommandFormat::Mrf, "fn");
    let lines: Vec<&str> = raw.lines().collect();
    assert_eq!(&lines[..2], ["SURF", "VERSION 1.0"], "{name}");
    let nums = |l: &str| -> Vec<f64> {
        l.split('|')
            .next()
            .unwrap()
            .split_whitespace()
            .map(|t| t.parse().unwrap())
            .collect()
    };
    let xyz = nums(lines[4]);
    assert!(lines[4].ends_with("| Xref, Yref, Zref"), "{name}");
    let n: usize = nums(lines[5])[0] as usize;
    let mut out = Vec::new();
    for k in 0..n {
        let at = 6 + 4 * k;
        assert_eq!(lines[at], "SURFACE", "{name}");
        let (a, b) = (nums(lines[at + 2]), nums(lines[at + 3]));
        assert_eq!((a.len(), b.len()), (10, 6), "{name}");
        assert_eq!((a[0], b[0]), ((k + 1) as f64, (k + 1) as f64), "{name}");
        out.push((lines[at + 1].to_string(), a, b));
    }
    assert_eq!(lines.len(), 6 + 4 * n, "{name}");
    (out, [xyz[0], xyz[1], xyz[2]])
}

/// (lines, lines equal byte for byte) for one sample.
fn check(src: Source) -> (usize, usize) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    let text = src.output(CommandFormat::Text, "fn");
    let refs = references(&case.avl.header);
    let axes = AxisOptions::default();

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let (avl, xyz_ref) = mrf_surfaces(src);
    assert_eq!(avl.len(), mesh.surfaces.len(), "{name}");
    let rows: Vec<SurfaceForceRow> = avl
        .iter()
        .map(|(n, a, b)| {
            assert_eq!(a[1], b[1], "{name}: Area and Ssurf");
            // CDi is CD - CDv as AVL computes it.
            assert_eq!(a[8], a[3] - a[9], "{name}: CDi");
            SurfaceForceRow {
                name: n,
                area: a[1],
                mean_chord: b[2],
                cl: a[2],
                cd: a[3],
                cm: a[4],
                cy: a[5],
                cy_stability: a[5],
                cn: a[6],
                cl_roll: a[7],
                cdv: a[9],
                cl_local: b[3],
                cd_local: b[4],
            }
        })
        .collect();
    let written = surface_forces_text(refs, xyz_ref, axes, &rows);
    // T388: and through the MRF writer, AVL's MRF file byte for byte.
    let mrf_raw = src.output(CommandFormat::Mrf, "fn");
    assert_eq!(
        surface_forces_mrf(refs, xyz_ref, axes, &rows),
        mrf_raw,
        "{name}: AVL's numbers through the MRF writer"
    );
    assert_eq!(written, text, "{name}: AVL's numbers through the writer");
    // The local viscous drag AVL prints is CDVSURF*SREF/SSURF.
    for (n, a, b) in &avl {
        assert_eq!(b[5], a[9] * refs.sref / a[1], "{name} {n}: local cdv");
    }

    // VOLAR's own listing at the state AVL printed.
    let st = &src.st();
    let p = printed_point(&case, st, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
    assert_eq!(p.xyz_ref, xyz_ref, "{name}");
    let own_rows = surface_force_rows(&mesh, &sol, axes.dir());
    let mine = surface_forces_text(refs, p.xyz_ref, axes, &own_rows);
    // T388: VOLAR's own MRF file against AVL's.
    compare_mrf(
        &format!("{name} mrf/fn"),
        &surface_forces_mrf(refs, p.xyz_ref, axes, &own_rows),
        &mrf_raw,
        MRF_TOL,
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
    assert_eq!(state.text(Listing::Fn), mine, "{name}: the listing builder");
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
fn the_surface_force_listing_is_avls() {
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
fn the_sideslipped_surface_force_listing_is_avls() {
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
fn the_sideslipped_surface_force_listing_is_avls_at_run_case_2() {
    let mut total = (0, 0);
    for name in CASE2_CASES {
        let (lines, exact) = check(Source::second_case(name));
        eprintln!("{name} -2: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
}
