//! T347: the listing of the `FS` command (OUTSTRP: each surface's loads,
//! then each of its strips') against AVL's own listing of the first run
//! case of the six solver samples (`reference/outputs/<case>/text/fs-1.txt`;
//! T360).
//!
//! AVL's numbers come in full precision from the same session's
//! `mrf/fs-1.txt` (MRFSTRP) and must give AVL's text byte for byte; the
//! centre of pressure is the writer's own (`0.25 - cm_c4/cl` with AVL's
//! 999 fallback) from those numbers, and must equal the file's last column
//! to rounding (that column keeps values outside (-1, 2), which the text
//! prints as 999). VOLAR's own listing must equal AVL's text in every line but
//! for the sign of a printed zero, with the lines equal byte for byte
//! counted and pinned.
//!
//! T388 adds the MRF writer (MRFSTRP): AVL's numbers through it give
//! `mrf/fs-1.txt` byte for byte, and VOLAR's own file equals AVL's line for
//! line, numbers to 1e-10 of the largest on their line.

mod common;

use common::{Source, assert_glibc_count, assert_lines_covered};

use common::{compare_mrf, load_case, printed_point, solved, unsigned_zeros};
use volar_aero::{
    AxisOptions, Listing, SolvedState, StripForceRow, SurfaceForceRow, SurfaceStrips, references,
    strip_force_blocks, strip_forces_mrf, strip_forces_text,
};
use volar_testdata::{CASE2_CASES, CommandFormat, SIDESLIP_CASES, SOLVER_CASES};

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (1035, 972);
/// The same at the sideslipped state (vanilla and bd).
const COVERED_S: (usize, usize) = (306, 306);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (387, 371);
/// The sideslipped state's noisy and last-digit C.P. lines (text, MRF,
/// last digit).
const CP_S: (usize, usize, usize) = (0, 0, 9);
/// The same at run case 2 of bd and supra (T1284).
const CP_2: (usize, usize, usize) = (12, 12, 17);

/// VOLAR's MRF numbers against AVL's (T388): a part of the largest number
/// on the line.
const MRF_TOL: f64 = 1e-10;

/// Strip lines whose centre of pressure is noise over noise and differs.
/// MRF strip lines (AVL's numbers through the writer) whose recomputed
/// C.P. differs from AVL's in the last of 16 digits.
const LAST_DIGIT_CP: usize = 59;

/// VOLAR's own MRF strip lines whose C.P. on a noise strip differs from
/// AVL's (the text's NOISY_CP for the MRF file).
const NOISY_MRF_CP: usize = 57;

const NOISY_CP: usize = 51;

fn nums(l: &str) -> Vec<f64> {
    l.split('|')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|t| t.parse().unwrap())
        .collect()
}

/// One surface of `mrf/fs-1.txt`: the name, the counts line, the area and
/// chord, the eight surface loads, the two local ones and the strip rows.
struct MrfSurface {
    name: String,
    counts: Vec<f64>,
    size: Vec<f64>,
    loads: Vec<f64>,
    local: Vec<f64>,
    strips: Vec<Vec<f64>>,
}

fn mrf_surfaces(src: Source) -> (Vec<MrfSurface>, [f64; 3]) {
    let name = &src.label();
    let raw = src.output(CommandFormat::Mrf, "fs");
    let lines: Vec<&str> = raw.lines().collect();
    assert_eq!(&lines[..2], ["STRP", "VERSION 1.0"], "{name}");
    assert!(lines[4].ends_with("| Xref, Yref, Zref"), "{name}");
    let xyz = nums(lines[4]);
    assert!(lines[6].ends_with("| surfaces"), "{name}");
    let n = nums(lines[6])[0] as usize;
    let mut at = 7;
    let mut out = Vec::new();
    for _ in 0..n {
        assert_eq!(lines[at], "SURFACE", "{name}");
        let counts = nums(lines[at + 2]);
        let ns = counts[2] as usize;
        assert_eq!(lines[at + 6], "Strip Forces referred to Strip Area, Chord");
        let strips: Vec<Vec<f64>> = (0..ns).map(|k| nums(lines[at + 8 + k])).collect();
        assert!(strips.iter().all(|r| r.len() == 15), "{name}");
        out.push(MrfSurface {
            name: lines[at + 1].trim_end().to_string(),
            counts,
            size: nums(lines[at + 3]),
            loads: nums(lines[at + 4]),
            local: nums(lines[at + 5]),
            strips,
        });
        at += 8 + ns;
    }
    assert_eq!(lines.len(), at, "{name}");
    (out, [xyz[0], xyz[1], xyz[2]])
}

/// (lines, lines equal byte for byte) for one sample.
fn check(
    src: Source,
    noisy_cp: &mut usize,
    noisy_mrf_cp: &mut usize,
    last_digit: &mut usize,
) -> (usize, usize) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    let text = src.output(CommandFormat::Text, "fs");
    let refs = references(&case.avl.header);
    let axes = AxisOptions::default();

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let (avl, xyz_ref) = mrf_surfaces(src);
    assert_eq!(avl.len(), mesh.surfaces.len(), "{name}");
    let mut worst_xcp = 0.0f64;
    let mut outside = 0;
    let blocks: Vec<SurfaceStrips> = avl
        .iter()
        .enumerate()
        .map(|(k, m)| {
            assert_eq!(m.counts[0], (k + 1) as f64, "{name}");
            let l = &m.loads;
            let strips: Vec<StripForceRow> = m
                .strips
                .iter()
                .enumerate()
                .map(|(jj, r)| {
                    assert_eq!(r[0], m.counts[3] + jj as f64, "{name}");
                    let row = StripForceRow {
                        le: [r[1], r[2], r[3]],
                        chord: r[4],
                        area: r[5],
                        cnc: r[6],
                        dwwake: r[7],
                        cl_perp: r[8],
                        cl: r[9],
                        cd: r[10],
                        cdv: r[11],
                        cm_c4: r[12],
                        cm_le: r[13],
                    };
                    // MRFSTRP writes the raw value (999 only for cl = 0);
                    // the text falls back to 999 outside (-1, 2).
                    let raw = r[14];
                    let want = if raw < 2.0 && raw > -1.0 { raw } else { 999.0 };
                    if raw != want {
                        outside += 1;
                    }
                    worst_xcp = worst_xcp.max((row.xcp() - want).abs());
                    row
                })
                .collect();
            SurfaceStrips {
                surface: SurfaceForceRow {
                    name: &m.name,
                    area: m.size[0],
                    mean_chord: m.size[1],
                    cl: l[0],
                    cl_roll: l[1],
                    cy: l[2],
                    cy_stability: l[2],
                    cm: l[3],
                    cd: l[4],
                    cn: l[5],
                    cdv: l[7],
                    cl_local: m.local[0],
                    cd_local: m.local[1],
                },
                n_chord: m.counts[1] as usize,
                n_span: m.counts[2] as usize,
                first_strip: m.counts[3] as usize,
                strips,
            }
        })
        .collect();
    assert!(worst_xcp < 1e-12, "{name}: C.P. {worst_xcp:e}");
    eprintln!("{name}: {outside} strips with the C.P. outside (-1, 2)");
    for m in &avl {
        assert_eq!(m.loads[6], m.loads[4] - m.loads[7], "{name}: CDi");
    }
    let written = strip_forces_text(refs, xyz_ref, axes, &blocks);
    // T388: and through the MRF writer, AVL's MRF file byte for byte.
    let mrf_raw = src.output(CommandFormat::Mrf, "fs");
    // The C.P. column is recomputed (0.25 - cm_c4/cl) from the 16-digit
    // cl and cm_c4, so it
    // may differ from AVL's in the last printed digit; every other byte
    // must be AVL's.
    let through = strip_forces_mrf(refs, xyz_ref, axes, &blocks);
    let (got_mrf, want_mrf): (Vec<&str>, Vec<&str>) =
        (through.lines().collect(), mrf_raw.lines().collect());
    assert_eq!(got_mrf.len(), want_mrf.len(), "{name}: MRF lines");
    assert_eq!(through.ends_with('\n'), mrf_raw.ends_with('\n'), "{name}");
    for (i, (g, w)) in got_mrf.iter().zip(&want_mrf).enumerate() {
        if g == w {
            continue;
        }
        assert_eq!(w.len(), 4 + 14 * 23, "{name}: MRF line {} {w}", i + 1);
        let cut = w.len() - 23;
        assert_eq!(g[..cut], w[..cut], "{name}: MRF line {}", i + 1);
        let (a, b): (f64, f64) = (
            g[cut..].trim().parse().unwrap(),
            w[cut..].trim().parse().unwrap(),
        );
        assert!(
            (a - b).abs() <= 1e-15 * (0.25 + b.abs()),
            "{name}: MRF line {} C.P. {a:e} vs {b:e}",
            i + 1
        );
        *last_digit += 1;
    }
    assert_eq!(written, text, "{name}: AVL's numbers through the writer");

    // VOLAR's own listing at the state AVL printed.
    let st = &src.st();
    let p = printed_point(&case, st, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
    assert_eq!(p.xyz_ref, xyz_ref, "{name}");
    let own_blocks = strip_force_blocks(&mesh, &sol, p.xyz_ref, axes.dir());
    let mine = strip_forces_text(refs, p.xyz_ref, axes, &own_blocks);
    // Strips whose lift is rounding noise in AVL (a fin at zero sideslip)
    // print a centre of pressure that is noise over noise: there the last
    // field is left out of the comparison.
    let noise: Vec<usize> = avl
        .iter()
        .flat_map(|m| &m.strips)
        .filter(|r| r[9].abs() < 1e-12)
        .map(|r| r[0] as usize)
        .collect();
    // T388: VOLAR's own MRF file against AVL's, with AVL's C.P. put in on
    // the noise strips.
    let own_mrf = strip_forces_mrf(refs, p.xyz_ref, axes, &own_blocks);
    let mut patched = String::new();
    for (g, w) in own_mrf.lines().zip(mrf_raw.lines()) {
        let strip = (w.len() == 4 + 14 * 23)
            .then(|| w[..4].trim().parse::<usize>().ok())
            .flatten();
        if g != w && strip.is_some_and(|j| noise.contains(&j)) && g.len() == w.len() {
            let cut = w.len() - 23;
            patched += &g[..cut];
            patched += &w[cut..];
            *noisy_mrf_cp += 1;
        } else {
            patched += g;
        }
        patched.push('\n');
    }
    compare_mrf(&format!("{name} mrf/fs"), &patched, &mrf_raw, MRF_TOL);

    // T723: the listing builder gives the same text.
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &p,
        solution: &sol,
        run_case: src.run_index(),
        axes: AxisOptions::default(),
    };
    assert_eq!(state.text(Listing::Fs), mine, "{name}: the listing builder");
    assert_eq!(
        state.mrf(Listing::Fs).unwrap(),
        own_mrf,
        "{name}: the listing builder's MRF file"
    );
    let want: Vec<&str> = text.lines().collect();
    let got: Vec<&str> = mine.lines().collect();
    assert_eq!(got.len(), want.len(), "{name}");
    let strip_of = |line: &str| -> Option<usize> {
        let head = line.get(..6)?;
        (line.len() == 6 + 13 * 9 + 9 && head.starts_with("  "))
            .then(|| head.trim().parse().ok())
            .flatten()
    };
    let mut exact = 0;
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        if g == w {
            exact += 1;
        } else if strip_of(w).is_some_and(|j| noise.contains(&j)) {
            let cut = w.len() - 9;
            assert_eq!(
                unsigned_zeros(&g[..cut]),
                unsigned_zeros(&w[..cut]),
                "{name}: line {}",
                i + 1
            );
            *noisy_cp += 1;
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
fn the_strip_force_listing_is_avls() {
    let mut total = (0, 0);
    let mut noisy_cp = 0;
    let mut last_digit = 0;
    let mut noisy_mrf_cp = 0;
    for name in SOLVER_CASES {
        let (lines, exact) = check(
            Source::first(name),
            &mut noisy_cp,
            &mut noisy_mrf_cp,
            &mut last_digit,
        );
        eprintln!("{name}: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED);
    assert_glibc_count("noisy C.P. lines", noisy_cp, NOISY_CP);
    assert_glibc_count("noisy MRF C.P. lines", noisy_mrf_cp, NOISY_MRF_CP);
    eprintln!("{last_digit} MRF strip lines differ in the C.P.'s last digit");
    assert_eq!(last_digit, LAST_DIGIT_CP);
}

/// T725/T726: the same checks at the sideslipped state of T390 (vanilla
/// and bd at beta 4 deg with roll and yaw rates and the rudder at 5 deg).
#[test]
fn the_sideslipped_strip_force_listing_is_avls() {
    let mut total = (0, 0);
    let (mut noisy_cp, mut noisy_mrf_cp, mut last_digit) = (0, 0, 0);
    for name in SIDESLIP_CASES {
        let src = Source::sideslipped(name);
        let (lines, exact) = check(src, &mut noisy_cp, &mut noisy_mrf_cp, &mut last_digit);
        eprintln!("{name} -s: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_S);
    eprintln!("C.P. lines: {noisy_cp} noisy, {noisy_mrf_cp} noisy in MRF, {last_digit} last digit");
    assert_glibc_count("noisy C.P. lines", noisy_cp, CP_S.0);
    assert_glibc_count("noisy MRF C.P. lines", noisy_mrf_cp, CP_S.1);
    assert_eq!(last_digit, CP_S.2);
}

/// T1284: run case 2 of bd and supra (T727's `<cmd>-2.txt`), as the
/// first run case is checked.
#[test]
fn the_sideslipped_strip_force_listing_is_avls_at_run_case_2() {
    let mut total = (0, 0);
    let (mut noisy_cp, mut noisy_mrf_cp, mut last_digit) = (0, 0, 0);
    for name in CASE2_CASES {
        let src = Source::second_case(name);
        let (lines, exact) = check(src, &mut noisy_cp, &mut noisy_mrf_cp, &mut last_digit);
        eprintln!("{name} -2: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
    eprintln!("C.P. lines: {noisy_cp} noisy, {noisy_mrf_cp} noisy in MRF, {last_digit} last digit");
    assert_glibc_count("noisy C.P. lines", noisy_cp, CP_2.0);
    assert_glibc_count("noisy MRF C.P. lines", noisy_mrf_cp, CP_2.1);
    assert_eq!(last_digit, CP_2.2);
}
