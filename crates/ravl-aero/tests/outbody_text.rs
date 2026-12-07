//! T361: the listing of the `FB` command (OUTBODY: the run case's state
//! and one line per body) against AVL's own listing of the first run case
//! of the six solver samples (`reference/outputs/<case>/text/fb-1.txt`;
//! T360). bd and supra have a body; the other four give the heads alone.
//!
//! AVL's numbers come in full precision from the same session: the bodies'
//! lines from `mrf/fb-1.txt`, the state (which the MRF body listing does
//! not hold) from the session's `mrf/sb-1.txt`, run right after it. They
//! must give AVL's text byte for byte. RAVL's own listing must equal it in
//! every line but for the sign of a printed zero, with the lines equal
//! byte for byte counted and pinned.

mod common;

use common::assert_lines_covered;

use common::{load_case, mrf_titles, mrf_values, printed_point, solved, unsigned_zeros};
use ravl_aero::{
    AxisOptions, BodyForceHeader, BodyForceRow, body_force_row, body_forces_text, references,
    total_force_values,
};
use ravl_testdata::{CommandFormat, SOLVER_CASES, command_output, parse_mrf, reference_case};

/// Lines of the six listings, and how many of them RAVL's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (92, 92);

/// The samples with bodies, and how many.
const WITH_BODIES: [(&str, usize); 2] = [("bd", 1), ("supra", 1)];

/// AVL's numbers of each body line of `mrf/fb-1.txt`: Ibdy, Length,
/// Asurf, Vol, CL, CD, Cm, CY, Cn, Cl.
fn mrf_rows(name: &str) -> Vec<[f64; 10]> {
    let raw = command_output(name, CommandFormat::Mrf, "fb")
        .unwrap()
        .replace("\r\n", "\n");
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
fn check(name: &str) -> (usize, usize) {
    let (case, mesh) = load_case(name);
    let text = command_output(name, CommandFormat::Text, "fb")
        .unwrap()
        .replace("\r\n", "\n");
    let sb = parse_mrf(&command_output(name, CommandFormat::Mrf, "sb").unwrap())
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let refs = references(&case.avl.header);
    let s = |k: &str| sb.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    let (_, run_title) = mrf_titles(name, "mrf/sb-1.txt");
    let axes = AxisOptions::default();
    let head = BodyForceHeader {
        refs,
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        axes,
        run_title: &run_title,
    };

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let avl = mrf_rows(name);
    let n_bodies = WITH_BODIES
        .iter()
        .find(|(n, _)| *n == name)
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

    // RAVL's own listing at the state AVL printed.
    let st = &reference_case(name).unwrap().stability[0];
    let p = printed_point(&case, st, 0, name);
    let sol = solved(&case, &mesh, &p, 0, true).unwrap();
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
    let mine = body_forces_text(
        &own_head,
        &total_force_values(&p, &sol, refs, axes),
        &own_rows,
    );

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
        let (lines, exact) = check(name);
        eprintln!("{name}: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED);
}
