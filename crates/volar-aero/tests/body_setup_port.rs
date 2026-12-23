//! T240: the body velocities of AVL's `SETUP` (`WCSRD_U` at the control
//! points, `WVSRD_U` at the bound-vortex midpoints) equal the probe
//! `setup_bodies` (AVL 3.52's own INPUT, then SETUP's SRDSET and VSRD calls)
//! on the 7 samples with bodies and surfaces and 7 body scenario files, at
//! the file's Mach and XYZREF, at Mach 0.5 with a moved XYZREF, and the
//! same with a y-symmetry plane (IYSYM = 1, SRDSET's half area): every
//! printed vortex's six unit velocities at both points, and each unit's sum
//! over all vortices (added in order), bit for bit on Linux and within 1e-12
//! of the file's largest value elsewhere (a NaN, as AVL gets on a
//! degenerate body file, must be a NaN).

use volar_aero::{UNIT_COMPONENTS, body_velocities, image_planes, source_core};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{probe_text, runs_dir, workspace_root};

struct Variant {
    file: String,
    nvor: usize,
    nbody: usize,
    nrows: usize,
    iysym: i32,
    beta: f64,
    xyzref: [f64; 3],
    /// (key WC/WV/SC/SV, vortex (0 for sums), unit, value).
    rows: Vec<(String, usize, usize, [f64; 3])>,
}

fn variants() -> Vec<Variant> {
    let text = probe_text("setup_bodies").unwrap().replace("\r\n", "\n");
    let mut out: Vec<Variant> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first().copied() {
            Some("FILE") => {
                assert_eq!(f[3], "0", "{line}");
                let num = |k: usize| f[k].parse::<f64>().unwrap();
                out.push(Variant {
                    file: f[1].to_string(),
                    nvor: f[4].parse().unwrap(),
                    nbody: f[5].parse().unwrap(),
                    nrows: f[7].parse().unwrap(),
                    iysym: f[8].parse().unwrap(),
                    beta: num(9),
                    xyzref: [num(10), num(11), num(12)],
                    rows: Vec::new(),
                });
            }
            Some(k @ ("WC" | "WV")) => {
                let v = out.last_mut().unwrap();
                let x: Vec<f64> = f[3..].iter().map(|w| w.parse().unwrap()).collect();
                v.rows.push((
                    k.to_string(),
                    f[1].parse().unwrap(),
                    f[2].parse().unwrap(),
                    [x[0], x[1], x[2]],
                ));
            }
            Some(k @ ("SC" | "SV")) => {
                let v = out.last_mut().unwrap();
                let x: Vec<f64> = f[2..].iter().map(|w| w.parse().unwrap()).collect();
                v.rows
                    .push((k.to_string(), 0, f[1].parse().unwrap(), [x[0], x[1], x[2]]));
            }
            _ => {}
        }
    }
    out
}

fn load(file: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let (label, name) = file.split_once('/').unwrap();
    let dir = if label == "runs" {
        runs_dir()
    } else {
        workspace_root().join("tests/data/avl-quirks").join(label)
    };
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let f = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{file}: {e}"));
    let m = Mesh::from_avl(&f, &dir, latin1).unwrap_or_else(|e| panic!("{file}: {e}"));
    (f, m)
}

#[test]
fn every_probed_files_body_velocities_are_avls() {
    let (mut checked, mut values) = (0, 0);
    let mut nan_files = Vec::new();
    for v in variants() {
        let (f, m) = load(&v.file);
        assert_eq!(
            (m.vortices.len(), m.bodies.len()),
            (v.nvor, v.nbody),
            "{}",
            v.file
        );
        let xyzref = Vec3::new(v.xyzref[0], v.xyzref[1], v.xyzref[2]);
        let mut planes = image_planes(&f.header);
        planes.iysym = v.iysym;
        let w = body_velocities(&m, v.beta, &planes, source_core(&f.header), xyzref);
        assert_eq!(w.at_control.len(), v.nvor * UNIT_COMPONENTS);
        let peak = w
            .at_control
            .iter()
            .chain(&w.at_bound)
            .flat_map(|p| [p.x.abs(), p.y.abs(), p.z.abs()])
            .fold(0.0f64, f64::max);
        let tol = 1e-12 * peak.max(1e-300);
        let mut printed = std::collections::BTreeSet::new();
        for (key, i, iu, want) in &v.rows {
            let got = match key.as_str() {
                "WC" => w.at_control[(i - 1) * 6 + iu - 1],
                "WV" => w.at_bound[(i - 1) * 6 + iu - 1],
                _ => {
                    let src = if key == "SC" {
                        &w.at_control
                    } else {
                        &w.at_bound
                    };
                    (0..v.nvor).fold(Vec3::ZERO, |s, k| {
                        let p = src[k * 6 + iu - 1];
                        Vec3::new(s.x + p.x, s.y + p.y, s.z + p.z)
                    })
                }
            };
            if *i > 0 {
                printed.insert(*i);
            }
            for (k, (g, x)) in [got.x, got.y, got.z].into_iter().zip(want).enumerate() {
                // A NaN matches a NaN: AVL's own NaN on a degenerate body.
                let ok = if g.is_nan() || x.is_nan() {
                    g.is_nan() && x.is_nan()
                } else if volar_testdata::GLIBC_MATH {
                    g.to_bits() == x.to_bits()
                } else {
                    (g - x).abs() <= tol * if *i == 0 { v.nvor as f64 } else { 1.0 }
                };
                assert!(
                    ok,
                    "{} beta {}: {key} {i} {iu} [{k}]: {g:e} vs {x:e}",
                    v.file, v.beta
                );
                values += 1;
            }
        }
        assert_eq!(printed.len(), v.nrows, "{}", v.file);
        let nan = w.at_control.iter().any(|p| p.x.is_nan());
        if nan {
            nan_files.push(v.file.clone());
        } else {
            assert!(v.nbody == 0 || peak > 0.0, "{}: no body velocity", v.file);
        }
        checked += 1;
    }
    // Only b24's body (no BFILE after a good body) gives NaN, as in AVL.
    assert_eq!(nan_files, ["bfile/b24_no_bfile_after_good_body.avl"; 3]);
    // 14 files, 3 variants each.
    assert_eq!(checked, 42);
    assert!(values > 30_000, "{values}");
}
