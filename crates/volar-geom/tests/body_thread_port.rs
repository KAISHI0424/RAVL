//! T201: `body_thread_line` against the BFILE block of AVL 3.52's INPUT
//! (probe `body_thread`: READBL, then GETCAM with LNORM false and 50 points)
//! on the sample bodies and the BFILE scenarios' shapes, and the thread-line
//! lengths against the body lengths AVL printed (FB) for every scenario in
//! `tests/data/avl-quirks/bfile.txt`.
//!
//! On Linux, where Rust and gfortran share the C library's `cos`, every value
//! must match bit for bit; elsewhere to 1e-12 relative to the shape's size.

use volar_geom::airfoil::{BODY_STATIONS, body_thread_line};
use volar_io::avl::{BodyShape, parse_avl_in, read_body_shapes};
use volar_io::coords::{read_body_shape, read_coordinates};
use volar_testdata::{probe_rows, workspace_root};

const FILES: [&str; 8] = [
    "reference/avl-3.52/runs/fuseBD.dat",
    "reference/avl-3.52/runs/fuseSupra.dat",
    "tests/data/avl-quirks/bfile/pod.dat",
    "tests/data/avl-quirks/bfile/pod2.dat",
    "tests/data/avl-quirks/bfile/p3.dat",
    "tests/data/avl-quirks/bfile/foil.dat",
    "tests/data/avl-quirks/bfile/noname.dat",
    "tests/data/avl-quirks/bfile/sep999.dat",
];

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn matches_avl_on_every_body_file() {
    let rows = probe_rows("body_thread").unwrap();
    assert_eq!(rows.len(), FILES.len());
    for (k, r) in rows.iter().enumerate() {
        assert_eq!(r[0] as usize, k + 1);
        let f = read_body_shape(&read(FILES[k])).unwrap();
        assert_eq!(f.points.len(), r[1] as usize, "{}: NB", FILES[k]);
        assert_eq!(r[2] as usize, BODY_STATIONS);
        assert_eq!(r.len(), 3 + 3 * BODY_STATIONS);
        let (x, y): (Vec<f64>, Vec<f64>) = f.points.iter().map(|p| (p[0], p[1])).unzip();
        let scale = x.iter().chain(&y).fold(0.0f64, |m, v| m.max(v.abs()));
        let c = body_thread_line(&x, &y).unwrap();
        assert!(c.le_found && c.failed_inversions == 0, "{}", FILES[k]);
        let got = c.x.iter().chain(&c.y).chain(&c.t);
        for (i, (g, w)) in got.zip(&r[3..]).enumerate() {
            let ok = if volar_testdata::GLIBC_MATH {
                g.to_bits() == w.to_bits()
            } else {
                (g - w).abs() <= 1e-12 * scale
            };
            let col = ["XBOD", "YBOD", "TBOD"][i / BODY_STATIONS];
            assert!(ok, "{}: {col}({}) {g:e} vs AVL {w:e}", FILES[k], i % 50 + 1);
        }
    }
}

/// The scenario shapes run from the nose at x = 0 to the tail, and the thread
/// line of a shape symmetric about y = 0 stays on y = 0 with thickness 2r.
#[test]
fn symmetric_pod() {
    let f = read_coordinates(&read(FILES[2])).unwrap();
    let (x, y): (Vec<f64>, Vec<f64>) = f.points.iter().map(|p| (p[0], p[1])).unzip();
    let c = body_thread_line(&x, &y).unwrap();
    assert_eq!((c.x[0], c.x[49]), (0.0, 4.0));
    assert!(c.y.iter().all(|v| v.abs() < 1e-6), "{:?}", c.y);
    // pod.dat is an ellipse of semi-axes 2 and 0.3 centred at x = 2, given
    // by 41 points: away from the blunt ends the spline follows it to 2e-3.
    for (x, t) in
        c.x.iter()
            .zip(&c.t)
            .filter(|(x, _)| (0.1..3.9).contains(*x))
    {
        let r = 0.3 * (1.0 - ((x - 2.0) / 2.0).powi(2)).max(0.0).sqrt();
        assert!(
            (t.abs() - 2.0 * r).abs() < 2e-3,
            "x {x}: t {t} vs 2r {}",
            2.0 * r
        );
    }
}

/// Bodies AVL built from points left over from an earlier file, which VOLAR
/// drops (see `volar-io`'s `bfile` test): (scenario, index of the body).
const STALE: &[(&str, usize)] = &[
    ("b03_missing_after_afile", 0),
    ("b09_read_error_after_afile", 0),
    ("b19_missing_after_good_body", 1),
];

/// One scenario as AVL ran it: name, (length, name) of each body it built,
/// and whether it loaded the file.
type AvlRun = (String, Vec<(String, String)>, bool);

/// Every body length AVL printed for the BFILE scenarios is the thread line's
/// length, XBOD(NBOD) - XBOD(1), to AVL's 6 decimals: the 3-point body's
/// 3.078016 included. Bodies without a BFILE have length 0.
#[test]
fn lengths_match_avl_fb() {
    let dir = workspace_root().join("tests/data/avl-quirks/bfile");
    let mut avl: Vec<AvlRun> = Vec::new();
    for line in read("tests/data/avl-quirks/bfile.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let (name, rest) = line.split_once(' ').unwrap();
        if avl.last().is_none_or(|(n, _, _)| n != name) {
            avl.push((name.to_string(), Vec::new(), false));
        }
        let run = avl.last_mut().unwrap();
        if rest.starts_with("bodies ") {
            run.2 = true;
        }
        if let Some(b) = rest.strip_prefix("body ") {
            let f: Vec<&str> = b.splitn(3, ' ').collect();
            run.1.push((f[1].to_string(), f[2].to_string()));
        }
    }
    assert_eq!(avl.len(), 28);

    let (mut checked, mut from_files) = (0, 0);
    for (name, mut expected, loaded) in avl {
        let src = read(&format!("tests/data/avl-quirks/bfile/{name}.avl"));
        let Ok(file) = parse_avl_in(&src, &dir) else {
            assert!(!loaded, "{name}: AVL loaded it");
            continue;
        };
        if let Some(&(_, i)) = STALE.iter().find(|(n, _)| *n == name) {
            expected.remove(i);
        }
        let mut volar = Vec::new();
        for (body, shape) in file.bodies.iter().zip(read_body_shapes(&file, &dir)) {
            let length = match shape {
                BodyShape::Shape(c) => {
                    let (x, y): (Vec<f64>, Vec<f64>) =
                        c.points.iter().map(|p| (p[0], p[1])).unzip();
                    let t = body_thread_line(&x, &y).unwrap();
                    from_files += 1;
                    t.x[BODY_STATIONS - 1] - t.x[0]
                }
                BodyShape::Missing => 0.0,
                BodyShape::Dropped(w) => panic!("{name}: parse_avl_in kept a dropped body: {w}"),
            };
            volar.push((format!("{length:.6}"), body.name.clone()));
            if body.y_duplicate.is_some() {
                volar.push((format!("{length:.6}"), body.name.clone()));
            }
        }
        assert_eq!(
            volar.len(),
            expected.len(),
            "{name}: {volar:?} vs AVL {expected:?}"
        );
        for (r, e) in volar.iter().zip(&expected) {
            assert_eq!(r.0, e.0, "{name}: length of {}", r.1);
            checked += 1;
        }
    }
    assert_eq!((checked, from_files), (19, 14));
}
