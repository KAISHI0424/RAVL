//! T361: the listing of the `FB` command (OUTBODY: the run case's state
//! and one line per body) against AVL's own listing of the first run case
//! of the six solver samples (`reference/outputs/<case>/text/fb-1.txt`;
//! T360). bd and supra have a body; the other four give the heads alone.
//!
//! AVL's numbers come in full precision from the same session: the bodies'
//! lines from `mrf/fb-1.txt`, the state (which the MRF body listing does
//! not hold) from the session's `mrf/sb-1.txt`, run right after it. They
//! must give AVL's text byte for byte. VOLAR's own listing must equal it in
//! every line but for the sign of a printed zero, with the lines equal
//! byte for byte counted and pinned.

mod common;

use common::assert_lines_covered;

use common::{
    Source, compare_mrf, load_case, mrf_titles, mrf_values, printed_point, solved, unsigned_zeros,
};
use volar_aero::{
    AxisOptions, BodyForceHeader, BodyForceRow, Listing, SolvedState, body_force_row,
    body_forces_mrf, body_forces_text, references, total_force_values,
};
use volar_testdata::{CASE2_CASES, CommandFormat, SIDESLIP_CASES, SOLVER_CASES, parse_mrf};

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (92, 92);
/// The same at the sideslipped state (vanilla and bd).
const COVERED_S: (usize, usize) = (31, 31);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (32, 32);

/// VOLAR's own MRF file against AVL's: every number to this part of its
/// line's largest (labels and layout byte for byte).
const MRF_TOL: f64 = 1e-10;

/// AVL's `mrf/fb-1.txt` with the name lines put right: MRFBODY writes
/// `BTITLE(N)` with an `N` it never sets, which gave 40 NUL bytes in every
/// reference file; VOLAR writes the body's name (stripped) there. Checks
/// that each such line is exactly the 40 NULs.
fn mrf_with_names(name: &str, raw: &str, names: &[&str]) -> String {
    let lines: Vec<&str> = raw.lines().collect();
    let mut out = String::new();
    let mut k = 0;
    for (i, l) in lines.iter().enumerate() {
        if i > 5 && lines[i - 1] == "BODY" {
            assert_eq!(*l, "\0".repeat(40), "{name}: AVL's body name line");
            out += names[k].trim_matches(' ');
            k += 1;
        } else {
            out += l;
        }
        out.push('\n');
    }
    assert_eq!(k, names.len(), "{name}: body name lines");
    out
}

/// The samples with bodies, and how many.
const WITH_BODIES: [(&str, usize); 2] = [("bd", 1), ("supra", 1)];

/// AVL's numbers of each body line of `mrf/fb-1.txt`: Ibdy, Length,
/// Asurf, Vol, CL, CD, Cm, CY, Cn, Cl.
fn mrf_rows(src: Source) -> Vec<[f64; 10]> {
    let name = &src.label();
    let raw = src.output(CommandFormat::Mrf, "fb");
    assert!(raw.starts_with("BODY\n"), "{name}");
    raw.lines()
        .filter(|l| l.contains("| Body Forces"))
        .map(|l| {
            let nums: Vec<f64> = l
                .split('|')
                .next()
                .unwrap()
                .split_whitespace()
                .map(|t| t.parse().unwrap())
                .collect();
            nums.try_into().unwrap_or_else(|v| panic!("{name}: {v:?}"))
        })
        .collect()
}

/// (lines, lines equal byte for byte) for one sample.
fn check(src: Source) -> (usize, usize) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    let text = src.output(CommandFormat::Text, "fb");
    let sb = parse_mrf(&src.output(CommandFormat::Mrf, "sb"))
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let refs = references(&case.avl.header);
    let s = |k: &str| sb.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    let (_, run_title) = mrf_titles(src.name, &format!("mrf/sb-{}.txt", src.tag()));
    let axes = AxisOptions::default();
    let head = BodyForceHeader {
        refs,
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        axes,
        run_title: &run_title,
    };

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let avl = mrf_rows(src);
    let n_bodies = WITH_BODIES
        .iter()
        .find(|(n, _)| *n == src.name)
        .map_or(0, |(_, k)| *k);
    assert_eq!(
        (avl.len(), mesh.bodies.len()),
        (n_bodies, n_bodies),
        "{name}"
    );
    let rows: Vec<BodyForceRow> = avl
        .iter()
        .zip(&mesh.bodies)
        .enumerate()
        .map(|(ib, (v, body))| {
            assert_eq!(v[0], (ib + 1) as f64, "{name}");
            BodyForceRow {
                name: &body.name,
                length: v[1],
                surface_area: v[2],
                volume: v[3],
                cl: v[4],
                cd: v[5],
                cm: v[6],
                cy: v[7],
                cn: v[8],
                cl_roll: v[9],
            }
        })
        .collect();
    let written = body_forces_text(&head, &mrf_values(&sb, name), &rows);
    assert_eq!(written, text, "{name}: AVL's numbers through the writer");
    // T389: and through the MRF writer, AVL's MRF file byte for byte but
    // for the body names AVL fails to write.
    let raw = src.output(CommandFormat::Mrf, "fb");
    let body_names: Vec<&str> = mesh.bodies.iter().map(|b| b.name.as_str()).collect();
    let want_mrf = mrf_with_names(name, &raw, &body_names);
    assert_eq!(
        body_forces_mrf(refs, head.xyz_ref, axes, &rows),
        want_mrf,
        "{name}: AVL's numbers through the MRF writer"
    );

    // VOLAR's own listing at the state AVL printed.
    let st = &src.st();
    let p = printed_point(&case, st, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
    let own_head = BodyForceHeader {
        xyz_ref: p.xyz_ref,
        ..head.clone()
    };
    let own_rows: Vec<BodyForceRow> = mesh
        .bodies
        .iter()
        .zip(&sol.bodies)
        .map(|(b, f)| body_force_row(b, f, axes.dir()))
        .collect();
    // T389: VOLAR's own MRF file against AVL's.
    let worst = compare_mrf(
        &format!("{name} mrf/fb"),
        &body_forces_mrf(refs, p.xyz_ref, axes, &own_rows),
        &want_mrf,
        MRF_TOL,
    );
    eprintln!("{name}: own MRF file to {worst:e} of each line's largest");
    let mine = body_forces_text(
        &own_head,
        &total_force_values(&p, &sol, refs, axes),
        &own_rows,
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
    assert_eq!(state.text(Listing::Fb), mine, "{name}: the listing builder");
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
fn the_body_force_listing_is_avls() {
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
fn the_sideslipped_body_force_listing_is_avls() {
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
fn the_sideslipped_body_force_listing_is_avls_at_run_case_2() {
    let mut total = (0, 0);
    for name in CASE2_CASES {
        let (lines, exact) = check(Source::second_case(name));
        eprintln!("{name} -2: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
}
