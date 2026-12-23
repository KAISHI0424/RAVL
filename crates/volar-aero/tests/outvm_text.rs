//! T395: the shear and bending-moment listings of the `VM` command
//! (OUTVM's text, MRFVM's machine-readable file) against AVL's own files of
//! the first run case of the six solver samples
//! (`reference/outputs/<case>/{text,mrf}/vm-1.txt`, T360).
//!
//! AVL's numbers (the MRF file holds them all in full precision) through
//! VOLAR's writers must give both of AVL's files byte for byte. VOLAR's own
//! solve at the state AVL printed must give AVL's MRF file with every label
//! and layout byte equal and the numbers to 1e-10, and AVL's text in every
//! line but for the sign of a printed zero and the last digit of the
//! 17-digit y range, with the lines equal byte for byte counted and pinned.

mod common;

use common::{
    Source, assert_glibc_count, assert_lines_covered, compare_mrf, load_case, printed_point,
    solved, unsigned_zeros,
};
use volar_aero::{
    AxisOptions, Listing, References, ShearHeader, ShearStation, SolvedState, SurfaceShear,
    references, shear_bending, shear_bending_mrf, shear_bending_text, total_force_values,
};
use volar_io::fortran_fmt::fortran_es;
use volar_testdata::{CASE2_CASES, CommandFormat, IMAGE_CASES, SIDESLIP_CASES, SOLVER_CASES};

/// Lines of the six text files, and how many of them VOLAR's own text equals
/// byte for byte (with glibc).
const COVERED: (usize, usize) = (747, 683);
/// The same at the sideslipped state (vanilla and bd).
const COVERED_S: (usize, usize) = (222, 222);
/// The same at run case 2 of bd and supra (T1284).
const COVERED_2: (usize, usize) = (285, 272);

/// Curve rows of a surface without load, where VOLAR's and AVL's rounding
/// noise (below 1e-12 of the listing's largest value) print differently.
const NOISE: usize = 64;
/// The same at the sideslipped state.
const NOISE_S: usize = 0;
/// The same at run case 2 of bd and supra (T1284).
const NOISE_2: usize = 13;
/// Lines and noise rows of the Z-image sample (T724).
const COVERED_Z: (usize, usize) = (75, 75);
const NOISE_Z: usize = 0;

/// VOLAR's own MRF numbers against AVL's, relative to each line's largest
/// (at least 1).
const MRF_TOL: f64 = 1e-10;

/// The numbers before the `|` of an MRF line.
fn numbers(line: &str) -> Vec<f64> {
    line.split('|')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|t| t.parse().unwrap_or_else(|e| panic!("{line:?}: {e}")))
        .collect()
}

/// AVL's MRF listing read back: the title as written (60 bytes), the state
/// `[Mach, alpha, CLtot, beta, Sref, Bref]`, and per surface its name as
/// written (40 bytes) and curve.
#[derive(Clone)]
struct AvlVm {
    title: String,
    state: [f64; 6],
    surfaces: Vec<(String, SurfaceShear)>,
}

fn avl_listing(name: &str, raw: &str) -> AvlVm {
    let lines: Vec<&str> = raw.lines().collect();
    let state: [f64; 6] = numbers(lines[4]).try_into().unwrap();
    let n_surfaces = numbers(lines[5])[0] as usize;
    let station = |line: &str| {
        let v = numbers(line);
        assert_eq!(v.len(), 3, "{name}: {line:?}");
        ShearStation {
            y: v[0],
            shear: v[1],
            moment: v[2],
        }
    };
    let mut surfaces = Vec::new();
    let mut k = 6;
    for _ in 0..n_surfaces {
        assert_eq!(lines[k], "SURFACE", "{name} line {}", k + 1);
        let nj = numbers(lines[k + 2])[1] as usize;
        let range = numbers(lines[k + 3]);
        surfaces.push((
            lines[k + 1].to_string(),
            SurfaceShear {
                y_min: range[0],
                y_max: range[1],
                root: station(lines[k + 4]),
                strips: (0..nj).map(|j| station(lines[k + 5 + j])).collect(),
                tip: station(lines[k + 5 + nj]),
            },
        ));
        k += 6 + nj;
    }
    assert_eq!(k, lines.len(), "{name}: lines after the last surface");
    AvlVm {
        title: lines[3].to_string(),
        state,
        surfaces,
    }
}

fn header<'a>(title: &'a str, s: [f64; 6], cref: f64) -> ShearHeader<'a> {
    ShearHeader {
        title,
        mach: s[0],
        alpha: s[1],
        cl: s[2],
        beta: s[3],
        refs: References {
            sref: s[4],
            cref,
            bref: s[5],
        },
    }
}

fn named(list: &[(String, SurfaceShear)]) -> Vec<(&str, &SurfaceShear)> {
    list.iter().map(|(n, s)| (n.as_str(), s)).collect()
}

/// The text's list-directed y ranges, per surface.
fn text_y_ranges(text: &str) -> Vec<(f64, f64)> {
    let value = |prefix: &str| -> Vec<f64> {
        text.lines()
            .filter_map(|l| l.strip_prefix(prefix))
            .map(|v| v.trim().parse().unwrap())
            .collect()
    };
    let (min, max) = (value("     2Ymin/Bref = "), value("     2Ymax/Bref = "));
    assert_eq!(min.len(), max.len());
    min.into_iter().zip(max).collect()
}

/// A text line with the 17-digit numbers of the list-directed y-range
/// lines cut to 15 digits: VOLAR's own y range may differ from AVL's in the
/// last two of them (geometry to about 1e-15).
fn y_range_cut(line: &str) -> String {
    let Some(rest) = line
        .strip_prefix("     2Ymin/Bref = ")
        .or_else(|| line.strip_prefix("     2Ymax/Bref = "))
    else {
        return line.to_string();
    };
    let x: f64 = rest.trim().parse().unwrap();
    format!("{} {:.14e}", &line[..17], x)
}

/// The shear and moment of a curve row of the text (`F10.4,G14.6,3X,G14.6`).
fn curve_row(line: &str) -> Option<(&str, f64, f64)> {
    let y = line.get(..10)?;
    let v: Vec<f64> = line
        .get(10..)?
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    (v.len() == 2 && y.trim().parse::<f64>().is_ok()).then(|| (y, v[0], v[1]))
}

/// (lines, lines equal byte for byte, rows of rounding noise, worst MRF
/// error) for one sample.
fn check(src: Source) -> (usize, usize, usize, f64) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    let text = src.output(CommandFormat::Text, "vm");
    let raw = src.output(CommandFormat::Mrf, "vm");
    let refs = references(&case.avl.header);

    // AVL's numbers through the writers: AVL's files, byte for byte.
    let avl = avl_listing(name, &raw);
    assert_eq!(avl.surfaces.len(), mesh.surfaces.len(), "{name}");
    let head = header(&avl.title, avl.state, refs.cref);
    assert_eq!(
        shear_bending_mrf(&head, &named(&avl.surfaces)),
        raw,
        "{name}: AVL's numbers through the MRF writer"
    );
    // The MRF file gives the y range to 16 digits, the text's list-directed
    // lines to 17 (every double exactly): the text writer takes the text's,
    // which round to the MRF file's.
    let mut avl_text = avl.surfaces.clone();
    let ranges = text_y_ranges(&text);
    assert_eq!(ranges.len(), avl_text.len(), "{name}");
    for ((_, s), (y_min, y_max)) in avl_text.iter_mut().zip(ranges) {
        assert_eq!(
            fortran_es(y_min, 23, 15),
            fortran_es(s.y_min, 23, 15),
            "{name}"
        );
        assert_eq!(
            fortran_es(y_max, 23, 15),
            fortran_es(s.y_max, 23, 15),
            "{name}"
        );
        (s.y_min, s.y_max) = (y_min, y_max);
    }
    assert_eq!(
        shear_bending_text(&head, &named(&avl_text)),
        text,
        "{name}: AVL's numbers through the text writer"
    );

    // VOLAR's own at the state AVL printed.
    let st = &src.st();
    let p = printed_point(&case, st, src.run_index(), name);
    let sol = solved(&case, &mesh, &p, src.run_index(), true).unwrap();
    let cnc: Vec<f64> = sol.strips.iter().map(|s| s.cnc).collect();
    let curves = shear_bending(&mesh, &cnc, refs);
    let cl = total_force_values(&p, &sol, refs, AxisOptions::default()).cl;
    let own_head = ShearHeader {
        title: &case.avl.header.title,
        mach: p.mach,
        alpha: p.alpha.to_degrees(),
        cl,
        beta: p.beta.to_degrees(),
        refs,
    };
    let own: Vec<(&str, &SurfaceShear)> = mesh
        .surfaces
        .iter()
        .zip(&curves)
        .map(|(s, c)| (s.name.as_str(), c))
        .collect();
    let worst = compare_mrf(name, &shear_bending_mrf(&own_head, &own), &raw, MRF_TOL);

    let own_text = shear_bending_text(&own_head, &own);
    // T723: the listing builder gives the same text.
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &p,
        solution: &sol,
        run_case: src.run_index(),
        axes: AxisOptions::default(),
    };
    assert_eq!(
        state.text(Listing::Vm),
        own_text,
        "{name}: the listing builder"
    );
    let want: Vec<&str> = text.lines().collect();
    let got: Vec<&str> = own_text.lines().collect();
    assert_eq!(got.len(), want.len(), "{name}");
    // The listing's largest shear and moment: a surface without load (a
    // fin at zero sideslip) prints rounding noise far below them.
    let peaks = avl.surfaces.iter().fold((0.0f64, 0.0f64), |m, (_, s)| {
        std::iter::once(&s.root)
            .chain(&s.strips)
            .fold(m, |m, p| (m.0.max(p.shear.abs()), m.1.max(p.moment.abs())))
    });
    let (mut exact, mut noise) = (0, 0);
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        let at = format!("{name}: line {}", i + 1);
        if g == w {
            exact += 1;
        } else if unsigned_zeros(&y_range_cut(g)) == unsigned_zeros(&y_range_cut(w)) {
            continue;
        } else {
            // Rounding noise: same y, both values within 1e-12 of the
            // listing's largest (zero for a listing without load).
            let (gy, gv, gm) = curve_row(g).unwrap_or_else(|| panic!("{at}: {g:?} vs {w:?}"));
            let (wy, wv, wm) = curve_row(w).unwrap_or_else(|| panic!("{at}: {g:?} vs {w:?}"));
            assert_eq!(gy, wy, "{at}");
            assert!(
                (gv - wv).abs() <= 1e-12 * peaks.0 && (gm - wm).abs() <= 1e-12 * peaks.1,
                "{at}: {g:?} vs {w:?}"
            );
            noise += 1;
        }
    }
    (want.len(), exact, noise, worst)
}

#[test]
fn the_vm_listings_are_avls() {
    let (mut total, mut noise) = ((0, 0), 0);
    for name in SOLVER_CASES {
        let (lines, exact, n, worst) = check(Source::first(name));
        eprintln!(
            "{name}: {exact} of {lines} lines byte for byte, {n} of noise, worst MRF error {worst:e}"
        );
        total = (total.0 + lines, total.1 + exact);
        noise += n;
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED);
    assert_glibc_count("rows of rounding noise", noise, NOISE);
}

/// T725/T726: the same checks at the sideslipped state of T390 (vanilla
/// and bd at beta 4 deg with roll and yaw rates and the rudder at 5 deg).
#[test]
fn the_sideslipped_vm_listings_are_avls() {
    let (mut total, mut noise) = ((0, 0), 0);
    for name in SIDESLIP_CASES {
        let (lines, exact, n, worst) = check(Source::sideslipped(name));
        eprintln!(
            "{name} -s: {exact} of {lines} lines byte for byte, {n} of noise, worst MRF error {worst:e}"
        );
        total = (total.0 + lines, total.1 + exact);
        noise += n;
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_S);
    assert_glibc_count("rows of rounding noise", noise, NOISE_S);
}

/// T1284: run case 2 of bd and supra (T727's `<cmd>-2.txt`), as the
/// first run case is checked.
#[test]
fn the_sideslipped_vm_listings_are_avls_at_run_case_2() {
    let (mut total, mut noise) = ((0, 0), 0);
    for name in CASE2_CASES {
        let (lines, exact, n, worst) = check(Source::second_case(name));
        eprintln!(
            "{name} -2: {exact} of {lines} lines byte for byte, {n} of noise, worst MRF error {worst:e}"
        );
        total = (total.0 + lines, total.1 + exact);
        noise += n;
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_2);
    assert_glibc_count("rows of rounding noise", noise, NOISE_2);
}

/// T724: the same checks on a sample with an image plane: hers-zsym05, a
/// wing above a `Z` ground image (`IZSYM = 1`). (testdes, among the six
/// above, has a `Y` image, `IYSYM = 1`.)
#[test]
fn the_vm_listings_with_a_z_image_are_avls() {
    let (mut total, mut noise) = ((0, 0), 0);
    for name in IMAGE_CASES {
        let (lines, exact, n, worst) = check(Source::first(name));
        eprintln!(
            "{name}: {exact} of {lines} lines byte for byte, {n} of noise, worst MRF error {worst:e}"
        );
        total = (total.0 + lines, total.1 + exact);
        noise += n;
    }
    assert_lines_covered("byte-for-byte lines", total, COVERED_Z);
    assert_glibc_count("rows of rounding noise", noise, NOISE_Z);
}
