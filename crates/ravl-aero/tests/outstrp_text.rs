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
//! prints as 999). RAVL's own listing must equal AVL's text in every line but
//! for the sign of a printed zero, with the lines equal byte for byte
//! counted and pinned.

mod common;

use common::{load_case, printed_point, solved, unsigned_zeros};
use ravl_aero::{
    AxisOptions, StripForceRow, SurfaceForceRow, SurfaceStrips, references, strip_force_blocks,
    strip_forces_text,
};
use ravl_testdata::{CommandFormat, SOLVER_CASES, command_output, reference_case};

/// Lines of the six listings, and how many of them RAVL's own text
/// equals byte for byte.
const COVERED: (usize, usize) = (1035, 972);

/// Strip lines whose centre of pressure is noise over noise and differs.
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

fn mrf_surfaces(name: &str) -> (Vec<MrfSurface>, [f64; 3]) {
    let raw = command_output(name, CommandFormat::Mrf, "fs")
        .unwrap()
        .replace("\r\n", "\n");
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
fn check(name: &str, noisy_cp: &mut usize) -> (usize, usize) {
    let (case, mesh) = load_case(name);
    let text = command_output(name, CommandFormat::Text, "fs")
        .unwrap()
        .replace("\r\n", "\n");
    let refs = references(&case.avl.header);
    let axes = AxisOptions::default();

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let (avl, xyz_ref) = mrf_surfaces(name);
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
    assert_eq!(written, text, "{name}: AVL's numbers through the writer");

    // RAVL's own listing at the state AVL printed.
    let st = &reference_case(name).unwrap().stability[0];
    let p = printed_point(&case, st, 0, name);
    let sol = solved(&case, &mesh, &p, 0, true).unwrap();
    assert_eq!(p.xyz_ref, xyz_ref, "{name}");
    let mine = strip_forces_text(
        refs,
        p.xyz_ref,
        axes,
        &strip_force_blocks(&mesh, &sol, p.xyz_ref, axes.dir()),
    );

    let want: Vec<&str> = text.lines().collect();
    let got: Vec<&str> = mine.lines().collect();
    assert_eq!(got.len(), want.len(), "{name}");
    // Strips whose lift is rounding noise in AVL (a fin at zero sideslip)
    // print a centre of pressure that is noise over noise: there the last
    // field is left out of the comparison.
    let noise: Vec<usize> = avl
        .iter()
        .flat_map(|m| &m.strips)
        .filter(|r| r[9].abs() < 1e-12)
        .map(|r| r[0] as usize)
        .collect();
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
    for name in SOLVER_CASES {
        let (lines, exact) = check(name, &mut noisy_cp);
        eprintln!("{name}: {exact} of {lines} lines byte for byte");
        total = (total.0 + lines, total.1 + exact);
    }
    assert_eq!(total, COVERED);
    assert_eq!(noisy_cp, NOISY_CP);
}
