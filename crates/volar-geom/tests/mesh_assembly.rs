//! T305: `Mesh::from_avl` lays out every sample's surfaces, strips and
//! vortex elements as AVL's own `INPUT` does. Each value is compared with
//! the geometry dump `reference/outputs/<case>/geom.txt` (AVL 3.52's arrays
//! after `INPUT`, 17 digits): counts and indices exactly; positions, chords,
//! incidences and slopes bit for bit on Linux (the ports use libm's cos and
//! sin like gfortran), and within 1e-10 of the file's geometry size
//! elsewhere.
//!
//! T306 adds `ENCALC`'s results: the normals `ENC`, `ENV` and their control
//! derivatives `ENC_D`, `ENV_D` (from the dump; 1e-12 off Linux), and the
//! strip axes `ESS`, `ENSY`, `ENSZ`, `XSREF`..`ZSREF` (from the
//! `encalc_input` probe's A rows, which sample the strips).
//!
//! T307 adds the bodies and source-line nodes (`MAKEBODY`, `BDUPL`): every
//! BODY and NODE row of the dumps, and of the `input_bodies` probe on the
//! `bfile`, `brange` and `empty-bodies` scenario files (images with their
//! stray node, empty and shapeless bodies).
//!
//! T044 (geometry comparison across all samples): `every_sample_matches_avls_arrays`
//! is that comparison. Each of the 55 dumps holds every surface, strip,
//! vortex, body and node of its sample (no sampling), and `check` first
//! asserts the mesh has exactly the dump's counts, so every value of every
//! sample is compared: bit for bit on Linux, within 1e-10 of the geometry
//! size (1e-12 for unit normals) on Windows and macOS.

use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{GeomDump, outputs_dir, reference_geom, runs_dir};

fn mesh_of(case: &str) -> Mesh {
    let path = runs_dir().join(format!("{case}.avl"));
    let bytes = std::fs::read(&path).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &runs_dir()).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &runs_dir(), latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    mesh.validate().unwrap_or_else(|e| panic!("{case}: {e:?}"));
    mesh
}

struct Cmp<'a> {
    case: &'a str,
    tol: f64,
    values: usize,
}

impl Cmp<'_> {
    fn eq(&mut self, what: &str, got: f64, want: f64) {
        let tol = self.tol;
        self.eq_tol(what, got, want, tol);
    }
    /// Bit for bit on Linux (a NaN equals a NaN), within `tol` elsewhere.
    fn eq_tol(&mut self, what: &str, got: f64, want: f64, tol: f64) {
        let ok = if got.is_nan() || want.is_nan() {
            got.is_nan() && want.is_nan()
        } else if volar_testdata::GLIBC_MATH {
            got.to_bits() == want.to_bits()
        } else {
            (got - want).abs() <= tol
        };
        assert!(ok, "{}: {what}: VOLAR {got:e}, AVL {want:e}", self.case);
        self.values += 1;
    }
    fn v3(&mut self, what: &str, got: Vec3, want: [f64; 3]) {
        let tol = self.tol;
        self.v3_tol(what, got, want, tol);
    }
    fn v3_tol(&mut self, what: &str, got: Vec3, want: [f64; 3], tol: f64) {
        for (k, (g, w)) in [got.x, got.y, got.z].into_iter().zip(want).enumerate() {
            self.eq_tol(&format!("{what}[{}]", k + 1), g, w, tol);
        }
    }
}

/// The encalc_input probe's A rows for `runs/<case>.avl`: strip, IJFRST,
/// NVSTRP, then ESS(3), ENSY, ENSZ, XSREF, YSREF, ZSREF.
fn axis_rows(case: &str) -> Vec<(usize, usize, usize, [f64; 8])> {
    // Windows checks the probe text out with CRLF line ends.
    let text = volar_testdata::probe_text("encalc_input")
        .unwrap()
        .replace("\r\n", "\n");
    let head = format!("TRY runs/{case}.avl\n");
    let start = text
        .find(&head)
        .unwrap_or_else(|| panic!("encalc_input: no {case}"));
    let block = &text[start + head.len()..];
    let block = &block[..block.find("\nTRY ").unwrap_or(block.len())];
    block
        .lines()
        .filter_map(|l| l.strip_prefix("A "))
        .map(|r| {
            let f: Vec<&str> = r.split_whitespace().collect();
            assert_eq!(f.len(), 11, "{case}: {r}");
            let mut v = [0.0; 8];
            for (k, x) in f[3..].iter().enumerate() {
                v[k] = x.parse().unwrap();
            }
            (
                f[0].parse().unwrap(),
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                v,
            )
        })
        .collect()
}

/// The largest coordinate of the file's strip leading edges (and 1).
fn size(d: &GeomDump) -> f64 {
    d.strips
        .iter()
        .flat_map(|s| s.rle1.iter().chain(&s.rle2))
        .fold(1.0f64, |m, x| m.max(x.abs()))
}

/// Compare one sample; returns the number of values compared.
fn check(case: &str) -> usize {
    let d = reference_geom(case).unwrap();
    let m = mesh_of(case);
    assert_eq!(
        (
            m.surfaces.len(),
            m.strips.len(),
            m.vortices.len(),
            m.n_controls
        ),
        (
            d.surfaces.len(),
            d.strips.len(),
            d.vortices.len(),
            d.controls.len()
        ),
        "{case}: counts"
    );
    let mut c = Cmp {
        case,
        tol: 1e-10 * size(&d),
        values: 0,
    };
    for (n, (s, w)) in m.surfaces.iter().zip(&d.surfaces).enumerate() {
        let at = format!("{case}: surface {}", n + 1);
        assert_eq!(s.reflected, w.imags == -1, "{at}");
        assert_eq!(
            (s.first_strip + 1, s.n_span, s.first_vortex + 1, s.n_chord),
            (w.first_strip, w.strips, w.first_vortex, w.chordwise),
            "{at}"
        );
        // AVL prints names as raw bytes; compare the ones that are text.
        if !w.name.contains('\u{fffd}') {
            assert_eq!(s.name.trim_end(), w.name, "{at}");
        }
        // T303: ENCALC's SSURF, CAVESURF, LNCOMP and flags.
        assert_eq!(
            (
                usize::try_from(s.component).ok(),
                [s.sheds_wake, s.sees_freestream, s.in_total_loads]
            ),
            (Some(w.component), w.flags),
            "{at}"
        );
        c.eq_tol(
            &format!("surface {} SSURF", n + 1),
            s.area,
            w.area,
            1e-12 * w.area.abs().max(1.0),
        );
        c.eq_tol(
            &format!("surface {} CAVESURF", n + 1),
            s.mean_chord,
            w.mean_chord,
            1e-12 * w.mean_chord.abs().max(1.0),
        );
    }
    for (j, (s, w)) in m.strips.iter().zip(&d.strips).enumerate() {
        let at = format!("strip {}", j + 1);
        assert_eq!(
            (s.surface + 1, s.first_vortex + 1, s.n_vortices),
            (w.surface, w.first_vortex, w.vortices),
            "{case}: {at}"
        );
        c.v3(&format!("{at} RLE1"), s.le_left, w.rle1);
        c.v3(&format!("{at} RLE2"), s.le_right, w.rle2);
        c.v3(&format!("{at} RLE"), s.le, w.rle);
        c.eq(&format!("{at} CHORD1"), s.chord_left, w.chord1);
        c.eq(&format!("{at} CHORD2"), s.chord_right, w.chord2);
        c.eq(&format!("{at} CHORD"), s.chord, w.chord);
        c.eq(&format!("{at} WSTRIP"), s.width, w.width);
        c.eq(&format!("{at} AINC1"), s.incidence_edges[0], w.ainc1);
        c.eq(&format!("{at} AINC2"), s.incidence_edges[1], w.ainc2);
        c.eq(&format!("{at} AINC"), s.incidence, w.ainc);
        // T303: ENCALC's strip axes on every strip.
        c.v3_tol(&format!("{at} ESS"), s.spanwise, w.ess, 1e-12);
        c.eq_tol(&format!("{at} ENSY"), s.trefftz_normal_y, w.ens[0], 1e-12);
        c.eq_tol(&format!("{at} ENSZ"), s.trefftz_normal_z, w.ens[1], 1e-12);
        c.v3(&format!("{at} SREF"), s.reference_point, w.sref);
        // T302: AINC_G (the dump's zeros when it has no G row).
        assert_eq!(s.incidence_g.len(), d.designs, "{case}: {at}");
        for (n, (g, w)) in s.incidence_g.iter().zip(&w.ainc_g).enumerate() {
            c.eq(&format!("{at} AINC_G {}", n + 1), *g, *w);
        }
    }
    // ENCALC's strip axes, on the strips the encalc_input probe prints.
    for r in axis_rows(case) {
        let j = r.0;
        let s = &m.strips[j - 1];
        let at = format!("strip {j}");
        assert_eq!(
            (s.first_vortex + 1, s.n_vortices),
            (r.1, r.2),
            "{case}: {at}"
        );
        c.v3_tol(
            &format!("{at} ESS"),
            s.spanwise,
            [r.3[0], r.3[1], r.3[2]],
            1e-12,
        );
        c.eq_tol(&format!("{at} ENSY"), s.trefftz_normal_y, r.3[3], 1e-12);
        c.eq_tol(&format!("{at} ENSZ"), s.trefftz_normal_z, r.3[4], 1e-12);
        c.v3(
            &format!("{at} SREF"),
            s.reference_point,
            [r.3[5], r.3[6], r.3[7]],
        );
    }
    for (i, (v, w)) in m.vortices.iter().zip(&d.vortices).enumerate() {
        let at = format!("vortex {}", i + 1);
        assert_eq!(
            (
                usize::try_from(v.component).ok(),
                v.enforce_flow_tangency,
                v.sees_freestream
            ),
            (Some(w.component), w.enforce_normal, w.sees_freestream),
            "{case}: {at}"
        );
        c.v3(&format!("{at} RV1"), v.left, w.rv1);
        c.v3(&format!("{at} RV2"), v.right, w.rv2);
        c.v3(&format!("{at} RV"), v.center, w.rv);
        c.v3(&format!("{at} RC"), v.control_point, w.rc);
        c.v3(&format!("{at} RS"), v.source_point, w.rs);
        c.eq(&format!("{at} DXV"), v.dx, w.dxv);
        c.eq(&format!("{at} CHORDV"), v.strip_chord, w.chordv);
        c.eq(&format!("{at} SLOPEC"), v.slope_control, w.slopec);
        c.eq(&format!("{at} SLOPEV"), v.slope_vortex, w.slopev);
        assert_eq!(v.control_gain.len(), m.n_controls, "{case}: {at}");
        c.v3_tol(&format!("{at} ENC"), v.normal_control, w.enc, 1e-12);
        c.v3_tol(&format!("{at} ENV"), v.normal_vortex, w.env, 1e-12);
        for (n, g) in v.control_gain.iter().enumerate() {
            let what = format!("{at} control {}", n + 1);
            let (enc_d, env_d) = (v.normal_control_d[n], v.normal_vortex_d[n]);
            match d.gain(i + 1, n + 1) {
                Some(r) => {
                    c.eq(&format!("{what} DCONTROL"), *g, r.dcontrol);
                    c.v3_tol(&format!("{what} ENC_D"), enc_d, r.enc_d, 1e-12);
                    c.v3_tol(&format!("{what} ENV_D"), env_d, r.env_d, 1e-12);
                }
                // The dump leaves out all-zero rows, so the zero's sign is
                // not known there.
                None => {
                    let all = [*g, enc_d.x, enc_d.y, enc_d.z, env_d.x, env_d.y, env_d.z];
                    assert!(all.iter().all(|x| *x == 0.0), "{case}: {what}: {all:?}");
                    c.values += 7;
                }
            }
        }
        // T302: ENC_G, ENV_G.
        assert_eq!(v.normal_control_g.len(), d.designs, "{case}: {at}");
        for n in 0..d.designs {
            let what = format!("{at} design {}", n + 1);
            let (enc_g, env_g) = (v.normal_control_g[n], v.normal_vortex_g[n]);
            match d.design_gain(i + 1, n + 1) {
                Some(r) => {
                    c.v3_tol(&format!("{what} ENC_G"), enc_g, r.enc_g, 1e-12);
                    c.v3_tol(&format!("{what} ENV_G"), env_g, r.env_g, 1e-12);
                }
                None => {
                    let all = [enc_g.x, enc_g.y, enc_g.z, env_g.x, env_g.y, env_g.z];
                    assert!(all.iter().all(|x| *x == 0.0), "{case}: {what}: {all:?}");
                    c.values += 6;
                }
            }
        }
    }
    assert_eq!(
        (m.bodies.len(), m.body_nodes.len()),
        (d.bodies.len(), d.nodes.len()),
        "{case}: bodies"
    );
    for (b, (g, w)) in m.bodies.iter().zip(&d.bodies).enumerate() {
        let at = format!("body {}", b + 1);
        assert_eq!(
            (g.name.as_str(), g.first_node + 1, g.n_nodes),
            (w.name.as_str(), w.first_node, w.nodes),
            "{case}: {at}"
        );
        c.eq(&format!("{at} ELBDY"), g.length, w.length);
        c.eq(&format!("{at} SRFBDY"), g.surface_area, w.area);
        c.eq(&format!("{at} VOLBDY"), g.volume, w.volume);
    }
    for (l, (g, w)) in m.body_nodes.iter().zip(&d.nodes).enumerate() {
        c.v3(&format!("node {} RL", l + 1), g.point, [w[0], w[1], w[2]]);
        c.eq(&format!("node {} RADL", l + 1), g.radius, w[3]);
    }
    c.values
}

#[test]
fn vanilla_and_b737_match_avls_arrays() {
    // 41 strips x 16 values + 294 vortices x (19 + 6 normals + 7 x 4
    // controls) values, and the same for b737 (5 controls); plus 8 axis
    // values per strip the probe prints (it samples files over 40 strips);
    // plus (T303) the dump's 8 axis values per strip and 2 per surface.
    let axes = |case| 8 * axis_rows(case).len();
    assert_eq!(axes("vanilla"), 8 * 8);
    assert_eq!(
        check("vanilla"),
        41 * (16 + 8) + 5 * 2 + axes("vanilla") + 294 * (19 + 6 + 7 * 4)
    );
    assert_eq!(
        check("b737"),
        137 * (16 + 8) + 11 * 2 + axes("b737") + 1505 * (19 + 6 + 7 * 5)
    );
}

#[test]
fn every_sample_matches_avls_arrays() {
    let mut cases = 0;
    let mut values = 0;
    let mut images = 0;
    for entry in std::fs::read_dir(outputs_dir()).unwrap() {
        let dir = entry.unwrap().path();
        if !dir.join("geom.txt").is_file() {
            continue;
        }
        let case = dir.file_name().unwrap().to_string_lossy().into_owned();
        values += check(&case);
        images += reference_geom(&case)
            .unwrap()
            .surfaces
            .iter()
            .filter(|s| s.imags == -1)
            .count();
        cases += 1;
    }
    assert_eq!(cases, 55);
    assert!(values > 400_000, "{values}");
    assert!(images > 50, "{images}");
}

#[test]
fn a_file_without_surfaces_has_an_empty_mesh() {
    let m = mesh_of("supraf");
    assert!(m.surfaces.is_empty() && m.strips.is_empty() && m.vortices.is_empty());
    assert_eq!(
        m.n_controls,
        reference_geom("supraf").unwrap().controls.len()
    );
}

/// A surface with `Nchordwise 0` has strips without vortices, and AVL loads
/// it (T608). ENCALC reads such a strip's axes from the elements around it:
/// here none exist, so they are NaN (the `encalc_input` probe's `nvmax`
/// files check the case with elements around).
#[test]
fn a_surface_without_chordwise_vortices_builds_empty_strips() {
    let text = "Test\n0.0\n0 0 0.0\n1.0 1.0 2.0\n0.0 0.0 0.0\n\
                SURFACE\nWing\n0 1.0 4 1.0\n\
                SECTION\n0.0 0.0 0.0 1.0 0.0\n\
                SECTION\n0.0 2.0 0.0 1.0 0.0\n";
    let file = load_avl_bytes(text.as_bytes(), &runs_dir()).unwrap();
    let m = Mesh::from_avl(&file, &runs_dir(), false).unwrap();
    m.validate().unwrap();
    assert_eq!((m.surfaces[0].n_span, m.surfaces[0].n_chord), (4, 0));
    assert_eq!((m.strips.len(), m.vortices.len()), (4, 0));
    for s in &m.strips {
        assert_eq!((s.first_vortex, s.n_vortices), (0, 0));
        assert!(s.spanwise.is_nan() && s.trefftz_normal_y.is_nan());
        assert_eq!(s.reference_point, Vec3::ZERO);
    }
    // With one chordwise vortex the same file builds its elements.
    let one = text.replace("0 1.0 4 1.0", "1 1.0 4 1.0");
    let file = load_avl_bytes(one.as_bytes(), &runs_dir()).unwrap();
    let m = Mesh::from_avl(&file, &runs_dir(), false).unwrap();
    assert_eq!((m.strips.len(), m.vortices.len()), (4, 4));
    m.validate().unwrap();
}

/// One file of the `input_bodies` probe: label/name, body rows (name,
/// LFRST, NL, ELBDY, SRFBDY, VOLBDY) and node rows (RL, RADL). AVL keeps a
/// negative `Nbody` as NL.
struct BodyRun {
    file: String,
    bodies: Vec<(String, usize, i64, [f64; 3])>,
    nodes: Vec<[f64; 4]>,
}

fn body_runs() -> Vec<BodyRun> {
    let text = volar_testdata::probe_text("input_bodies").unwrap();
    let mut out: Vec<BodyRun> = Vec::new();
    let nums = |r: &str| -> Vec<f64> { r.split_whitespace().map(|x| x.parse().unwrap()).collect() };
    for line in text.lines() {
        if let Some(r) = line.strip_prefix("FILE ") {
            let f: Vec<&str> = r.split_whitespace().collect();
            if f[1] == "0" {
                out.push(BodyRun {
                    file: f[0].to_string(),
                    bodies: Vec::new(),
                    nodes: Vec::new(),
                });
            }
        } else if let Some(r) = line.strip_prefix("BODY ") {
            let (open, close) = (r.find('[').unwrap(), r.rfind(']').unwrap());
            let v = nums(&r[close + 1..]);
            out.last_mut().unwrap().bodies.push((
                r[open + 1..close].to_string(),
                v[0] as usize,
                v[1] as i64,
                [v[2], v[3], v[4]],
            ));
        } else if let Some(r) = line.strip_prefix("NODE ") {
            let v = nums(r);
            out.last_mut().unwrap().nodes.push([v[1], v[2], v[3], v[4]]);
        }
    }
    out
}

#[test]
fn every_probed_body_file_matches_avls_bodies() {
    // Bodies AVL builds from a previous file's stale point count: VOLAR drops
    // them (T186, as `build_bodies_port` does).
    const STALE: [&str; 3] = [
        "bfile/b03_missing_after_afile.avl",
        "bfile/b09_read_error_after_afile.avl",
        "bfile/b19_missing_after_good_body.avl",
    ];
    let runs = body_runs();
    let (mut files, mut images, mut strays, mut values) = (0, 0, 0, 0);
    for r in &runs {
        if STALE.contains(&r.file.as_str()) {
            continue;
        }
        let (label, name) = r.file.split_once('/').unwrap();
        let dir = if label == "runs" {
            runs_dir()
        } else {
            volar_testdata::workspace_root()
                .join("tests/data/avl-quirks")
                .join(label)
        };
        let bytes = std::fs::read(dir.join(name)).unwrap();
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{}: {e}", r.file));
        let m = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{}: {e}", r.file));
        files += 1;
        let size = r
            .nodes
            .iter()
            .flat_map(|n| n[..3].iter())
            .filter(|x| x.is_finite())
            .fold(1.0f64, |a, x| a.max(x.abs()));
        let mut c = Cmp {
            case: &r.file,
            tol: 1e-10 * size,
            values: 0,
        };
        assert_eq!(m.bodies.len(), r.bodies.len(), "{}", r.file);
        assert_eq!(m.body_nodes.len(), r.nodes.len(), "{}", r.file);
        for (b, (g, w)) in m.bodies.iter().zip(&r.bodies).enumerate() {
            let at = format!("body {}", b + 1);
            // A negative Nbody builds no nodes.
            let nl = usize::try_from(w.2).unwrap_or(0);
            assert_eq!(
                (g.name.as_str(), g.first_node + 1, g.n_nodes),
                (w.0.as_str(), w.1, nl),
                "{}: {at}",
                r.file
            );
            c.eq(&format!("{at} ELBDY"), g.length, w.3[0]);
            c.eq(&format!("{at} SRFBDY"), g.surface_area, w.3[1]);
            c.eq(&format!("{at} VOLBDY"), g.volume, w.3[2]);
            // A stray slot follows exactly where AVL's next body (or the
            // node count) starts one later.
            let next = r.bodies.get(b + 1).map_or(r.nodes.len() + 1, |n| n.1);
            assert_eq!(g.stray_after, next == w.1 + nl + 1, "{}: {at}", r.file);
            images += usize::from(g.name.ends_with("(YDUP)"));
            strays += usize::from(g.stray_after);
        }
        for (l, (g, w)) in m.body_nodes.iter().zip(&r.nodes).enumerate() {
            c.v3(&format!("node {} RL", l + 1), g.point, [w[0], w[1], w[2]]);
            c.eq(&format!("node {} RADL", l + 1), g.radius, w[3]);
        }
        if m.bodies.iter().all(|b| b.n_nodes >= 2) {
            m.validate().unwrap_or_else(|e| panic!("{}: {e:?}", r.file));
        }
        values += c.values;
    }
    // The probe's files that AVL loads, less the 3 stale-body files.
    assert_eq!((files, images, strays), (55, 11, 9));
    assert!(values > 2000, "{values}");
}

/// The files of a one-process-per-file probe that AVL loaded: label/name
/// and the probe's lines for it.
fn probe_files(probe: &str) -> Vec<(String, Vec<String>)> {
    let text = volar_testdata::probe_text(probe).unwrap();
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    for line in text.lines() {
        if let Some(r) = line.strip_prefix("FILE ") {
            out.extend(current.take());
            let f: Vec<&str> = r.split_whitespace().collect();
            if f[1] == "0" {
                current = Some((f[0].to_string(), Vec::new()));
            }
        } else if line.starts_with("TRY ") {
            out.extend(current.take());
        } else if let Some((_, lines)) = current.as_mut() {
            lines.push(line.to_string());
        }
    }
    out.extend(current);
    out
}

/// The mesh of a probe's file `label/name`.
fn probe_mesh(file: &str) -> Mesh {
    let (label, name) = file.split_once('/').unwrap();
    let dir = if label == "runs" {
        runs_dir()
    } else {
        volar_testdata::workspace_root()
            .join("tests/data/avl-quirks")
            .join(label)
    };
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let f = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{file}: {e}"));
    Mesh::from_avl(&f, &dir, latin1).unwrap_or_else(|e| panic!("{file}: {e}"))
}

fn floats(r: &str) -> Vec<f64> {
    r.split_whitespace().map(|x| x.parse().unwrap()).collect()
}

/// T308: every strip's polar `CLCD` and `LVISCSTRP` equal the `strip_polar`
/// probe (all 55 samples and the cdcl scenario files, images included).
#[test]
fn every_strip_polar_matches_avl() {
    let (mut files, mut strips, mut viscous) = (0, 0, 0);
    for (file, lines) in probe_files("strip_polar") {
        let m = probe_mesh(&file);
        let mut c = Cmp {
            case: &file,
            tol: 1e-12,
            values: 0,
        };
        let rows: Vec<Vec<f64>> = lines
            .iter()
            .filter_map(|l| l.strip_prefix("P "))
            .map(floats)
            .collect();
        assert_eq!(rows.len(), m.strips.len(), "{file}");
        for r in &rows {
            let j = r[0] as usize;
            let s = &m.strips[j - 1];
            assert_eq!(s.viscous, r[1] == 1.0, "{file}: strip {j}");
            for (k, (g, w)) in s.polar.iter().zip(&r[2..]).enumerate() {
                c.eq_tol(
                    &format!("strip {j} CLCD({})", k + 1),
                    *g,
                    *w,
                    1e-12 * w.abs().max(1.0),
                );
            }
            viscous += usize::from(s.viscous);
            strips += 1;
        }
        files += 1;
    }
    assert_eq!(files, 61);
    assert!(strips > 4000 && viscous > 500, "{strips} {viscous}");
}

/// T308: the aft-panel thickness nodes of every vortex the `cpoml_input`
/// probe prints (all 55 samples and 84 scenario files, images included).
#[test]
fn every_thickness_node_matches_avl() {
    let (mut files, mut nodes) = (0, 0);
    for (file, lines) in probe_files("cpoml_input") {
        let m = probe_mesh(&file);
        let size = m
            .strips
            .iter()
            .flat_map(|s| [s.le_left, s.le_right])
            .flat_map(|p| [p.x, p.y, p.z])
            .fold(1.0f64, |a, x| a.max(x.abs()));
        let mut c = Cmp {
            case: &file,
            tol: 1e-10 * size,
            values: 0,
        };
        for r in lines.iter().filter_map(|l| l.strip_prefix("C ")) {
            let v = floats(r);
            let i = v[0] as usize;
            let a = m.vortices[i - 1].aft_nodes;
            let got = [
                a[0].xy[0],
                a[0].xy[1],
                a[1].xy[0],
                a[1].xy[1],
                a[0].z_lower,
                a[0].z_upper,
                a[1].z_lower,
                a[1].z_upper,
            ];
            for (k, (g, w)) in got.iter().zip(&v[1..]).enumerate() {
                let name = [
                    "XYN1x", "XYN1y", "XYN2x", "XYN2y", "ZLON1", "ZUPN1", "ZLON2", "ZUPN2",
                ];
                c.eq(&format!("vortex {i} {}", name[k]), *g, *w);
            }
            nodes += 1;
        }
        files += 1;
    }
    assert_eq!(files, 139);
    // Every C row of the probe (one per vortex with thickness nodes).
    assert_eq!(nodes, 7743);
}

/// T308: `SDUPL` copies `CLCD` and `LVISCSTRP` to the image strips (amake.f
/// lines 830-832). No probed file has both `CDCL` and `YDUPLICATE`, so this
/// takes AVL's testcdcl_surface.avl (checked against the probe above), adds
/// a `YDUPLICATE` (with `IYsym` 0, as AVL needs), and checks that the image
/// strips carry their parents' polars bit for bit and that the parents are
/// unchanged.
#[test]
fn image_strips_copy_their_parents_polars() {
    let dir = runs_dir();
    let text = std::fs::read_to_string(dir.join("testcdcl_surface.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    let plain = load_avl_bytes(text.as_bytes(), &dir).unwrap();
    let plain = Mesh::from_avl(&plain, &dir, false).unwrap();
    let dup = text
        .replacen("\n 1       0       0.0\n", "\n 0       0       0.0\n", 1)
        .replacen("\nCDCL\n", "\nYDUPLICATE\n0.0\nCDCL\n", 1);
    assert_ne!(dup, text);
    assert!(dup.contains("YDUPLICATE") && dup.contains("\n 0       0       0.0\n"));
    let f = load_avl_bytes(dup.as_bytes(), &dir).unwrap();
    let m = Mesh::from_avl(&f, &dir, false).unwrap();
    assert_eq!(m.surfaces.len(), 2);
    assert!(m.surfaces[1].reflected);
    let n = plain.strips.len();
    assert_eq!((n, m.strips.len()), (10, 20));
    for j in 0..n {
        let (p, s, i) = (&plain.strips[j], &m.strips[j], &m.strips[n + j]);
        assert_eq!(
            s.polar.map(f64::to_bits),
            p.polar.map(f64::to_bits),
            "strip {j}"
        );
        assert_eq!(
            i.polar.map(f64::to_bits),
            s.polar.map(f64::to_bits),
            "image {j}"
        );
        assert_eq!((s.viscous, i.viscous), (true, true), "strip {j}");
    }
}

/// T608: the files AVL loads with a surface of `Nchordwise` 0 or below
/// (strips without vortex elements) or with no strips, as the
/// `encalc_input` probe prints them. The mesh must lay them out like AVL
/// (surface rows) and give every printed strip AVL's axes, the empty
/// strips' too: ENCALC reads those from the elements around them, past
/// `NVMAX` from the next arrays of `/VRTX_R/`. Bit for bit with glibc,
/// 1e-12 (unit vectors) and 1e-10 of the largest coordinate (points)
/// elsewhere.
#[test]
fn files_with_empty_strips_or_surfaces_match_encalc() {
    let text = volar_testdata::probe_text("encalc_input")
        .unwrap()
        .replace("\r\n", "\n");
    let quirks = volar_testdata::workspace_root().join("tests/data/avl-quirks");
    let files = [
        "nvmax/b16_zero_chord_ydup.avl",
        "nvmax/b17_negative_chord_ydup.avl",
        "nspan-zero/z04_all.avl",
        "no-bfile/n06_zero_strip_surface.avl",
    ];
    let (mut empty_strips, mut strips) = (0, 0);
    for name in files {
        let head = format!("TRY {name}\n");
        let start = text.find(&head).unwrap_or_else(|| panic!("no {name}"));
        let block = &text[start + head.len()..];
        let block = &block[..block.find("\nTRY ").unwrap_or(block.len())];
        let path = quirks.join(name);
        let dir = path.parent().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let file = load_avl_bytes(&bytes, dir).unwrap();
        let m = Mesh::from_avl(&file, dir, false).unwrap_or_else(|e| panic!("{name}: {e}"));
        m.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut n_surf = 0;
        for line in block.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let int = |k: usize| f[k].parse::<i64>().unwrap();
            match f.first() {
                Some(&"FILE") => {
                    let counts = (m.surfaces.len(), m.strips.len(), m.vortices.len());
                    let avl = (int(3) as usize, int(4) as usize, int(5) as usize);
                    assert_eq!(counts, avl, "{name}");
                }
                Some(&"SURF") => {
                    let s = &m.surfaces[n_surf];
                    n_surf += 1;
                    assert_eq!(
                        (
                            s.first_strip as i64 + 1,
                            s.n_span as i64,
                            s.n_chord as i64,
                            s.reflected
                        ),
                        (int(3), int(4), int(6).max(0), int(2) == -1),
                        "{name}: {line}"
                    );
                    if s.n_span > 0 {
                        assert_eq!(s.first_vortex as i64 + 1, int(5), "{name}: {line}");
                    }
                }
                Some(&"A") => {
                    let j = int(1) as usize;
                    let s = &m.strips[j - 1];
                    assert_eq!(
                        (s.first_vortex as i64 + 1, s.n_vortices as i64),
                        (int(2), int(3).max(0)),
                        "{name}: {line}"
                    );
                    let w: Vec<f64> = f[4..12].iter().map(|x| x.parse().unwrap()).collect();
                    let got = [
                        s.spanwise.x,
                        s.spanwise.y,
                        s.spanwise.z,
                        s.trefftz_normal_y,
                        s.trefftz_normal_z,
                        s.reference_point.x,
                        s.reference_point.y,
                        s.reference_point.z,
                    ];
                    for (k, (x, y)) in got.iter().zip(&w).enumerate() {
                        let tol = if volar_testdata::GLIBC_MATH {
                            0.0
                        } else if k < 5 {
                            1e-12
                        } else {
                            1e-10 * 10.0
                        };
                        assert!(
                            (x.is_nan() && y.is_nan()) || (x - y).abs() <= tol,
                            "{name}: strip {j} value {k}: {x:e} vs AVL {y:e}"
                        );
                    }
                    strips += 1;
                    empty_strips += usize::from(s.n_vortices == 0);
                }
                _ => {}
            }
        }
        assert_eq!(n_surf, m.surfaces.len(), "{name}");
    }
    // b16 and b17 each print 5 tail strips of 120 (the probe's sampling).
    assert_eq!(empty_strips, 10);
    assert!(strips > empty_strips, "{strips}");
}
