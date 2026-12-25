//! T385 and T715: the listing of the `FSB` command (OUTSTRPB: each
//! surface's body-axis forces, then each strip's body-axis forces and
//! moments about its quarter chord) against AVL's own listing of the first
//! run case of the six solver samples (`text/fsb-1.txt`, T360).
//!
//! AVL writes no MRF file for FSB, so AVL's numbers in full precision come
//! from the FSB probe (`reference/outputs/<case>/probe/fsb-1.txt`, T714).
//! They must give AVL's text byte for byte. VOLAR's own listing at the
//! state AVL printed must equal AVL's text in every line but for the sign
//! of a printed zero and lines whose numbers are rounding noise, and every
//! number must be AVL's (the probe's) to `TOL` of the largest of its
//! column in the sample; the lines equal byte for byte are counted and
//! pinned (with glibc's math library).

mod common;

use common::{
    Source, assert_glibc_count, assert_lines_covered, load_case, printed_point, solved,
    unsigned_zeros,
};
use volar_aero::{
    AxisOptions, BodyStripRow, BodyStripSurface, Listing, NoMrfFile, SolvedState,
    body_strip_blocks, references, strip_forces_body_text,
};
use volar_testdata::{CASE2_CASES, CommandFormat, SIDESLIP_CASES, SOLVER_CASES, workspace_root};

/// Lines of the six listings, and how many of them VOLAR's own text
/// equals byte for byte (with glibc).
const COVERED: (usize, usize) = (933, 855);
/// Lines that differ by more than signed zeros: rounding noise (a fin's
/// surface sums at zero sideslip, 1e-17 and below; the numbers are checked
/// against the probe's to `TOL` first).
const NOISY: usize = 78;
/// The same at the sideslipped state (vanilla and bd, T746).
const COVERED_S: (usize, usize) = (276, 276);
const NOISY_S: usize = 0;
/// The same at run case 2 (bd and supra, T1595).
const COVERED_2: (usize, usize) = (351, 336);
const NOISY_2: usize = 15;
/// VOLAR's numbers against the probe's: a part of the largest of the
/// column in the sample.
const TOL: f64 = 1e-12;

/// Is `f` (23 bytes) an ES23.15E3 field?
fn is_es(f: &[u8]) -> bool {
    f.len() == 23
        && (f[0] == b' ' || f[0] == b'-')
        && f[1].is_ascii_digit()
        && f[2] == b'.'
        && f[3..18].iter().all(u8::is_ascii_digit)
        && f[18] == b'E'
        && (f[19] == b'+' || f[19] == b'-')
        && f[20..23].iter().all(u8::is_ascii_digit)
}

/// The ES23.15E3 numbers of a probe line, in order.
fn numbers(line: &str) -> Vec<f64> {
    let b = line.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i + 23 <= b.len() {
        if is_es(&b[i..i + 23]) {
            out.push(line[i..i + 23].trim().parse().unwrap());
            i += 23;
        } else {
            i += 1;
        }
    }
    out
}

/// The integers of a line (the strip-count line).
fn ints(line: &str) -> Vec<usize> {
    line.split(|c: char| !c.is_ascii_digit())
        .filter(|t| !t.is_empty())
        .map(|t| t.parse().unwrap())
        .collect()
}

/// AVL's listing from the probe: the references, the reference point and
/// the blocks, with the numbers as AVL holds them (`DIR` undone).
struct Probe<'a> {
    refs: [f64; 3],
    xyz_ref: [f64; 3],
    blocks: Vec<BodyStripSurface<'a>>,
}

fn probe<'a>(name: &str, raw: &'a str, dir: f64) -> Probe<'a> {
    let lines: Vec<&str> = raw.lines().collect();
    let r = numbers(lines[3]);
    let x = numbers(lines[4]);
    assert_eq!((r.len(), x.len()), (3, 3), "{name}");
    let mut blocks = Vec::new();
    let mut at = 5;
    while at < lines.len() {
        if !lines[at].starts_with("  Surface #") {
            at += 1;
            continue;
        }
        let head = lines[at];
        let counts = ints(lines[at + 1]);
        let size = numbers(lines[at + 2]);
        assert_eq!((counts.len(), size.len()), (3, 2), "{name}");
        assert_eq!(
            lines[at + 4].trim(),
            "Body Axes Forces referred to Sref, Cref, Bref about Xref, Yref, Zref"
        );
        let fx = numbers(lines[at + 6]);
        let fy = numbers(lines[at + 7]);
        let fz = numbers(lines[at + 8]);
        let first = at + 13;
        let strips: Vec<BodyStripRow> = (0..counts[1])
            .map(|k| {
                let v = numbers(lines[first + k]);
                assert_eq!(v.len(), 15, "{name}: {}", lines[first + k]);
                BodyStripRow {
                    xc4: v[0],
                    y: v[1],
                    z: v[2],
                    chord: v[3],
                    area: v[4],
                    dihedral: v[5],
                    incidence: v[6],
                    cf: [dir * v[7], v[8], dir * v[9]],
                    cm: [dir * v[10], v[11], dir * v[12]],
                    cn: v[13],
                    ca: v[14],
                }
            })
            .collect();
        blocks.push(BodyStripSurface {
            name: &head[18..],
            n_chord: counts[0],
            n_span: counts[1],
            first_strip: counts[2],
            area: size[0],
            mean_chord: size[1],
            cf: [dir * fx[0], fy[0], dir * fz[0]],
            cm: [dir * fx[1], fy[1], dir * fz[1]],
            strips,
        });
        at = first + counts[1];
    }
    Probe {
        refs: [r[0], r[1], r[2]],
        xyz_ref: [x[0], x[1], x[2]],
        blocks,
    }
}

/// The 17 numbers of a block's surface sums and of each strip, in one
/// list per column: (surface CF and CM: 6) and (strip columns: 15).
fn columns(blocks: &[BodyStripSurface]) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let mut surf = vec![Vec::new(); 6];
    let mut strip = vec![Vec::new(); 15];
    for b in blocks {
        for (k, v) in b.cf.iter().chain(&b.cm).enumerate() {
            surf[k].push(*v);
        }
        for s in &b.strips {
            let row = [
                s.xc4,
                s.y,
                s.z,
                s.chord,
                s.area,
                s.dihedral,
                s.incidence,
                s.cf[0],
                s.cf[1],
                s.cf[2],
                s.cm[0],
                s.cm[1],
                s.cm[2],
                s.cn,
                s.ca,
            ];
            for (k, v) in row.iter().enumerate() {
                strip[k].push(*v);
            }
        }
    }
    (surf, strip)
}

/// (lines, lines equal byte for byte, noisy lines, worst error) for one
/// sample.
fn check(src: Source) -> (usize, usize, usize, f64) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    let text = src.output(CommandFormat::Text, "fsb");
    let raw = std::fs::read_to_string(workspace_root().join(format!(
        "reference/outputs/{}/probe/fsb-{}.txt",
        src.name,
        src.tag()
    )))
    .unwrap()
    .replace("\r\n", "\n");
    let axes = AxisOptions::default();
    let refs = references(&case.avl.header);

    // AVL's numbers through the writer: AVL's text, byte for byte.
    let avl = probe(name, &raw, axes.dir());
    assert_eq!(avl.refs, [refs.sref, refs.cref, refs.bref], "{name}");
    assert_eq!(avl.blocks.len(), mesh.surfaces.len(), "{name}");
    assert_eq!(
        strip_forces_body_text(refs, avl.xyz_ref, axes, &avl.blocks),
        text,
        "{name}: AVL's numbers through the writer"
    );

    // VOLAR's own at the state AVL printed.
    let index = src.run_index();
    let p = printed_point(&case, &src.st(), index, name);
    let sol = solved(&case, &mesh, &p, index, true).unwrap();
    assert_eq!(p.xyz_ref, avl.xyz_ref, "{name}");
    let own = body_strip_blocks(&mesh, &sol, p.xyz_ref);
    let mut worst = 0.0f64;
    let ((gs, gt), (ws, wt)) = (columns(&own), columns(&avl.blocks));
    for (what, g, w) in [("surface", &gs, &ws), ("strip", &gt, &wt)] {
        for (k, (gc, wc)) in g.iter().zip(w).enumerate() {
            assert_eq!(gc.len(), wc.len(), "{name}");
            let peak = wc.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            for (a, b) in gc.iter().zip(wc) {
                let err = (a - b).abs() / peak.max(f64::MIN_POSITIVE);
                assert!(
                    (a - b).abs() <= TOL * peak,
                    "{name} {what} column {k}: {a:e} vs {b:e}"
                );
                worst = worst.max(if peak > 0.0 { err } else { 0.0 });
            }
        }
    }
    let mine = strip_forces_body_text(refs, p.xyz_ref, axes, &own);
    // T744: the listing builder gives the same text and refuses an MRF file.
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &p,
        solution: &sol,
        run_case: index,
        axes,
    };
    assert_eq!(
        state.text(Listing::Fsb),
        mine,
        "{name}: the listing builder"
    );
    let refused = state.mrf(Listing::Fsb).unwrap_err();
    assert_eq!(refused, NoMrfFile(Listing::Fsb));
    assert_eq!(
        refused.to_string(),
        "AVL writes no machine-readable file for FSB"
    );
    let want: Vec<&str> = text.lines().collect();
    let got: Vec<&str> = mine.lines().collect();
    assert_eq!(got.len(), want.len(), "{name}");
    let (mut exact, mut noisy) = (0, 0);
    for (g, w) in got.iter().zip(&want) {
        if g == w {
            exact += 1;
        } else if unsigned_zeros(g) != unsigned_zeros(w) {
            noisy += 1;
        }
    }
    (want.len(), exact, noisy, worst)
}

#[test]
fn the_fsb_listing_is_avls() {
    let (mut total, mut noisy) = ((0, 0), 0);
    for name in SOLVER_CASES {
        let (lines, exact, n, worst) = check(Source::first(name));
        eprintln!("{name}: {exact} of {lines} lines byte for byte, {n} noisy, worst {worst:e}");
        total = (total.0 + lines, total.1 + exact);
        noisy += n;
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED);
    assert_glibc_count("noisy lines", noisy, NOISY);
}

/// T746: the same at the sideslipped state of T390 (the probe of T745).
#[test]
fn the_sideslipped_fsb_listing_is_avls() {
    let (mut total, mut noisy) = ((0, 0), 0);
    for name in SIDESLIP_CASES {
        let (lines, exact, n, worst) = check(Source::sideslipped(name));
        eprintln!("{name} -s: {exact} of {lines} lines byte for byte, {n} noisy, worst {worst:e}");
        total = (total.0 + lines, total.1 + exact);
        noisy += n;
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_S);
    assert_glibc_count("noisy lines", noisy, NOISY_S);
}

/// T1595: the same at run case 2 of a fresh session.
#[test]
fn the_second_run_cases_fsb_listing_is_avls() {
    let (mut total, mut noisy) = ((0, 0), 0);
    for name in CASE2_CASES {
        let (lines, exact, n, worst) = check(Source::second_case(name));
        eprintln!("{name} -2: {exact} of {lines} lines byte for byte, {n} noisy, worst {worst:e}");
        total = (total.0 + lines, total.1 + exact);
        noisy += n;
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
    assert_glibc_count("noisy lines", noisy, NOISY_2);
}

/// A surface's body-axis sums from its strips, as SFFORC adds them:
/// `CFSURF += CF_LSTRP SR/SREF` and `CMSURF += CMSTRP (SR/SREF)(CR/L)`,
/// with `CMSTRP = CM_LSTRP + CF x (RC4 - XYZREF)/CR` and `L` = `BREF` for
/// roll and yaw, `CREF` for pitch. `skip` leaves one strip out.
fn sums_from_strips(
    b: &BodyStripSurface,
    refs: [f64; 3],
    xyz_ref: [f64; 3],
    skip: Option<usize>,
) -> [f64; 6] {
    let [sref, cref, bref] = refs;
    let mut out = [0.0; 6];
    for (k, s) in b.strips.iter().enumerate() {
        if skip == Some(k) {
            continue;
        }
        let (cf, cr, sr) = (s.cf, s.chord, s.area);
        let r = [s.xc4 - xyz_ref[0], s.y - xyz_ref[1], s.z - xyz_ref[2]];
        let cm = [
            s.cm[0] + (cf[2] * r[1] - cf[1] * r[2]) / cr,
            s.cm[1] + (cf[0] * r[2] - cf[2] * r[0]) / cr,
            s.cm[2] + (cf[1] * r[0] - cf[0] * r[1]) / cr,
        ];
        for l in 0..3 {
            out[l] += cf[l] * sr / sref;
        }
        out[3] += cm[0] * (sr / sref) * (cr / bref);
        out[4] += cm[1] * (sr / sref) * (cr / cref);
        out[5] += cm[2] * (sr / sref) * (cr / bref);
    }
    out
}

/// The largest difference between a surface's sums and its strips' (and
/// the surface's largest sum), checked to `CONSISTENCY_TOL` of that.
fn consistent(what: &str, b: &BodyStripSurface, refs: [f64; 3], xyz_ref: [f64; 3]) -> f64 {
    let want = [b.cf[0], b.cf[1], b.cf[2], b.cm[0], b.cm[1], b.cm[2]];
    let got = sums_from_strips(b, refs, xyz_ref, None);
    let peak = want.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let err = got
        .iter()
        .zip(&want)
        .fold(0.0f64, |m, (g, w)| m.max((g - w).abs()));
    assert!(
        err <= CONSISTENCY_TOL * peak,
        "{what} {}: sums {want:?}, strips {got:?}",
        b.name.trim()
    );
    // Leaving out the strip with the largest force breaks it, for a
    // surface that carries a load.
    if peak > 1e-6 {
        let big = (0..b.strips.len())
            .max_by(|&i, &j| {
                let f = |k: usize| b.strips[k].cf[2].abs() * b.strips[k].area;
                f(i).total_cmp(&f(j))
            })
            .unwrap();
        let short = sums_from_strips(b, refs, xyz_ref, Some(big));
        let miss = short
            .iter()
            .zip(&want)
            .fold(0.0f64, |m, (g, w)| m.max((g - w).abs()));
        assert!(miss > 1e3 * CONSISTENCY_TOL * peak, "{what}: strip {big}");
    }
    err / peak.max(f64::MIN_POSITIVE)
}

/// Each surface's body-axis sums against its strips (T747).
const CONSISTENCY_TOL: f64 = 1e-12;

/// T747: every surface's FSB sums are its strips' forces and moments
/// moved to the reference point, for AVL's numbers (the probe) and for
/// VOLAR's own.
#[test]
fn the_surface_sums_are_the_strips() {
    let mut surfaces = 0;
    let first = SOLVER_CASES.iter().map(|name| Source::first(name));
    let second = CASE2_CASES.iter().map(|name| Source::second_case(name));
    for src in first.chain(second) {
        let name = &src.label();
        let (case, mesh) = load_case(src.name);
        let raw = std::fs::read_to_string(workspace_root().join(format!(
            "reference/outputs/{}/probe/fsb-{}.txt",
            src.name,
            src.tag()
        )))
        .unwrap()
        .replace("\r\n", "\n");
        let refs = references(&case.avl.header);
        let refs = [refs.sref, refs.cref, refs.bref];
        let avl = probe(name, &raw, AxisOptions::default().dir());
        let index = src.run_index();
        let p = printed_point(&case, &src.st(), index, name);
        let sol = solved(&case, &mesh, &p, index, true).unwrap();
        let own = body_strip_blocks(&mesh, &sol, p.xyz_ref);
        let (mut worst_avl, mut worst_own) = (0.0f64, 0.0f64);
        for (a, o) in avl.blocks.iter().zip(&own) {
            worst_avl = worst_avl.max(consistent(&format!("{name} AVL"), a, refs, avl.xyz_ref));
            worst_own = worst_own.max(consistent(&format!("{name} VOLAR"), o, refs, p.xyz_ref));
            surfaces += 1;
        }
        eprintln!("{name}: worst {worst_avl:e} (AVL), {worst_own:e} (VOLAR)");
    }
    assert_eq!(surfaces, 46);
}
