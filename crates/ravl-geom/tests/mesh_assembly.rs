//! T305: `Mesh::from_avl` lays out every sample's surfaces, strips and
//! vortex elements as AVL's own `INPUT` does. Each value is compared with
//! the geometry dump `reference/outputs/<case>/geom.txt` (AVL 3.52's arrays
//! after `INPUT`, 17 digits): counts and indices exactly; positions, chords,
//! incidences and slopes bit for bit on Linux (the ports use libm's cos and
//! sin like gfortran), and within 1e-10 of the file's geometry size
//! elsewhere.

use ravl_geom::Vec3;
use ravl_geom::input::load_avl_bytes;
use ravl_geom::mesh::Mesh;
use ravl_testdata::{GeomDump, outputs_dir, reference_geom, runs_dir};

fn mesh_of(case: &str) -> Mesh {
    let path = runs_dir().join(format!("{case}.avl"));
    let bytes = std::fs::read(&path).unwrap();
    let latin1 = ravl_io::text::decode(&bytes).latin1;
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
        let ok = if cfg!(target_os = "linux") {
            got.to_bits() == want.to_bits()
        } else {
            (got - want).abs() <= self.tol
        };
        assert!(ok, "{}: {what}: RAVL {got:e}, AVL {want:e}", self.case);
        self.values += 1;
    }
    fn v3(&mut self, what: &str, got: Vec3, want: [f64; 3]) {
        for (k, (g, w)) in [got.x, got.y, got.z].into_iter().zip(want).enumerate() {
            self.eq(&format!("{what}[{}]", k + 1), g, w);
        }
    }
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
    }
    for (i, (v, w)) in m.vortices.iter().zip(&d.vortices).enumerate() {
        let at = format!("vortex {}", i + 1);
        assert_eq!(
            (v.component, v.enforce_flow_tangency, v.sees_freestream),
            (w.component, w.enforce_normal, w.sees_freestream),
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
        for (n, g) in v.control_gain.iter().enumerate() {
            let what = format!("{at} DCONTROL({})", n + 1);
            match d.gain(i + 1, n + 1) {
                Some(r) => c.eq(&what, *g, r.dcontrol),
                // The dump leaves out all-zero rows, so the zero's sign is
                // not known there.
                None => {
                    assert_eq!(*g, 0.0, "{case}: {what}");
                    c.values += 1;
                }
            }
        }
    }
    c.values
}

#[test]
fn vanilla_and_b737_match_avls_arrays() {
    // 41 strips x 16 values + 294 vortices x (19 + 4 controls) values, and
    // the same for b737 (5 controls).
    assert_eq!(check("vanilla"), 41 * 16 + 294 * (19 + 4));
    assert_eq!(check("b737"), 137 * 16 + 1505 * (19 + 5));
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
