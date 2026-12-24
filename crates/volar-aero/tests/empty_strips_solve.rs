//! T1258: solving a model with strips that carry no vortex elements (T608:
//! AVL loads a surface with `Nchordwise` 0 and builds its strips without
//! vortices). On `nvmax/b16_zero_chord_ydup` (a wing plus a `Nchordwise` 0
//! tail and its `YDUPLICATE` image), at several flight states, the solve
//! runs without a panic, every empty strip carries zero force and moment,
//! no total is NaN, and the totals, Trefftz-plane values and the wing's
//! strips equal the same file with the tail removed. TPFORC's trace of
//! an empty strip uses AVL's vortex `IJFRST + NVSTRP - 1`; an empty
//! surface before any vortex takes the first vortex after it.

use volar_aero::exec::{OperatingPoint, Solution, solve};
use volar_aero::outsurf::spanload_rows;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_geom::vec::Vec3;
use volar_io::avl::AvlFile;
use volar_testdata::workspace_root;

fn load(text: &str) -> (AvlFile, Mesh) {
    let dir = workspace_root().join("tests/data/avl-quirks/nvmax");
    let file = load_avl_bytes(text.as_bytes(), &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    (file, mesh)
}

fn states(file: &AvlFile) -> Vec<OperatingPoint> {
    let dtr = std::f64::consts::PI / 180.0;
    let h = &file.header;
    [(4.0, 0.0), (-2.0, 6.0)]
        .iter()
        .enumerate()
        .map(|(k, &(a, b))| OperatingPoint {
            alpha: a * dtr,
            beta: b * dtr,
            wrot: Vec3::new(0.01 * k as f64, -0.02 * k as f64, 0.015),
            delcon: Vec::new(),
            mach: if k == 1 { 0.4 } else { 0.0 },
            xyz_ref: h.xyz_ref,
            cdref: h.cdp_used(),
        })
        .collect()
}

#[test]
fn empty_strips_carry_nothing_and_change_nothing() {
    let path = workspace_root().join("tests/data/avl-quirks/nvmax/b16_zero_chord_ydup.avl");
    let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let cut = text.find("SURFACE\nTail").unwrap();
    let (file, mesh) = load(&text);
    let (wfile, wmesh) = load(&text[..cut]);
    // The wing's strips come first; the tail and its image add strips but
    // no vortices.
    let wing = wmesh.strips.len();
    assert_eq!(mesh.strips.len(), wing + 20);
    assert_eq!(mesh.vortices.len(), wmesh.vortices.len());
    // AVL's IJFRST of an empty strip: the next vortex to be built, so
    // TPFORC's trace vortex IJFRST + NVSTRP - 1 is the wing's last.
    for s in &mesh.strips[wing..] {
        assert_eq!((s.first_vortex, s.n_vortices), (wmesh.vortices.len(), 0));
    }
    for (p, wp) in states(&file).iter().zip(states(&wfile)) {
        let s: Solution = solve(&file, &mesh, p, &[]).unwrap();
        let w: Solution = solve(&wfile, &wmesh, &wp, &[]).unwrap();
        for (j, f) in s.strips.iter().enumerate().skip(wing) {
            assert_eq!(f.cf, Vec3::ZERO, "strip {j}");
            assert_eq!(f.cm, Vec3::ZERO, "strip {j}");
            assert_eq!(f.cm_c4, Vec3::ZERO, "strip {j}");
        }
        let text = format!("{:?}", s.totals);
        assert!(!text.contains("NaN"), "{text}");
        assert_eq!(text, format!("{:?}", w.totals));
        assert_eq!(format!("{:?}", s.far_field), format!("{:?}", w.far_field));
        assert_eq!(
            format!("{:?}", &s.strips[..wing]),
            format!("{:?}", w.strips)
        );
        assert_eq!(
            format!("{:?}", s.surfaces[0]),
            format!("{:?}", w.surfaces[0])
        );
    }
}

/// A surface without vortices before any vortex: AVL's trace vortex is
/// outside its arrays there; VOLAR takes the first vortex after it, and
/// the solve equals the file without that surface.
#[test]
fn an_empty_surface_first_changes_nothing() {
    let head = "T\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.0 0.0 0.0\n";
    let tail = "SURFACE\nTail\n0 1.0 4 1.0\nSECTION\n3.0 0.0 0 1 0\nSECTION\n3.0 1.0 0 1 0\n";
    let wing = "SURFACE\nWing\n4 1.0 6 1.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0 1 0\nSECTION\n0.1 2.0 0 0.6 0\n";
    let (file, mesh) = load(&format!("{head}{tail}{wing}"));
    let (wfile, wmesh) = load(&format!("{head}{wing}"));
    assert_eq!(mesh.strips[0].first_vortex, 0);
    assert_eq!(mesh.strips[0].n_vortices, 0);
    for (p, wp) in states(&file).iter().zip(states(&wfile)) {
        let s = solve(&file, &mesh, p, &[]).unwrap();
        let w = solve(&wfile, &wmesh, &wp, &[]).unwrap();
        let text = format!("{:?}", s.totals);
        assert!(!text.contains("NaN"), "{text}");
        assert_eq!(text, format!("{:?}", w.totals));
        assert_eq!(format!("{:?}", s.far_field), format!("{:?}", w.far_field));
        assert_eq!(format!("{:?}", &s.strips[4..]), format!("{:?}", w.strips));
        // The `CN` spanloading (T1312): the empty strips' lines carry no load
        // at the middle of their leading edges, the others are unchanged.
        let rows = spanload_rows(&mesh, &s, p.xyz_ref);
        for (row, strip) in rows[..4].iter().zip(&mesh.strips) {
            let y = 0.5 * (strip.le_left.y + strip.le_right.y);
            assert_eq!(row.mid, [3.0, y, 0.0]);
            assert_eq!((row.cnc, row.cl, row.chord), (0.0, 0.0, 1.0));
        }
        assert_eq!(rows[4..], spanload_rows(&wmesh, &w, wp.xyz_ref));
    }
}
