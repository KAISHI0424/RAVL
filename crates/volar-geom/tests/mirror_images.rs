//! T640: the `YDUPLICATE` image of a lofted surface or a body mesh
//! (`IndexedMesh::mirrored_y`, `mirror_triangles_y`), placed as AVL's
//! `SDUPL` and `BDUPL` place images (`-y + 2 Ydup`), facing outward.
//!
//! - Every sample surface with `YDUPLICATE` that meshes (42 sample files
//!   have one): x and z bit for bit, y as AVL computes it, the winding
//!   reversed; the image is watertight with the parent's counts and its
//!   volume and area (bit for bit when Ydup is 0, 1e-12 otherwise); the
//!   image of the image is the parent (bit for bit when Ydup is 0).
//! - Bodies with `YDUPLICATE` (scenario y13, and with its plane moved): the mirrored parent mesh is
//!   watertight with the parent's volume, and its vertices are those of the
//!   mesh built from AVL's own image nodes (`BDUPL`, via `body_layout`),
//!   to 1e-12 of the body's size.

use volar_geom::body_mesh::body_mesh;
use volar_geom::input::body_layout;
use volar_geom::loft::{IndexedMesh, mirror_point_y, mirror_triangles_y, wing_mesh};
use volar_geom::watertight::check;
use volar_io::avl::{body_shapes, parse_avl_in, parse_avl_reading};
use volar_io::stl::Triangle;
use volar_testdata::{AVL_VERSION, workspace_root};

/// Every sample surface with YDUPLICATE that meshes: label, Ydup, mesh.
fn sample_images() -> (usize, Vec<(String, f64, IndexedMesh)>) {
    let dir = workspace_root().join(format!("reference/avl-{AVL_VERSION}/runs"));
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let (mut with_ydup, mut out) = (0, Vec::new());
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let src = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        let mut any = false;
        for s in &file.surfaces {
            if let Some(yd) = s.y_duplicate {
                any = true;
                if let Ok(m) = wing_mesh(s, &dir) {
                    out.push((format!("{name} {}", s.name), yd, m));
                }
            }
        }
        with_ydup += usize::from(any);
    }
    (with_ydup, out)
}

#[test]
fn mirror_point_is_avls_formula() {
    for (y, yd) in [
        (1.5, 0.0),
        (-2.25, 0.5),
        (3.0, -1.0),
        (0.1, 0.3),
        (0.0, 0.0),
    ] {
        let p = mirror_point_y([0.25, y, -0.75], yd);
        // amake.f SDUPL: RLE(2,JJI) = -RLE(2,JJ) + YOFF, YOFF = 2.0*YDUPL.
        let yoff = 2.0 * yd;
        assert_eq!(p[1].to_bits(), (-y + yoff).to_bits());
        assert_eq!((p[0], p[2]), (0.25, -0.75));
    }
    // A point on the plane stays there; Ydup 0 negates y exactly.
    assert_eq!(mirror_point_y([1.0, 0.5, 2.0], 0.25), [1.0, 0.0, 2.0]);
    assert_eq!(
        mirror_point_y([1.0, 0.1, 2.0], 0.0)[1].to_bits(),
        (-0.1f64).to_bits()
    );
    assert_eq!(
        mirror_point_y([1.0, 0.0, 2.0], 0.0)[1].to_bits(),
        (-0.0f64 + 0.0).to_bits()
    );
}

#[test]
fn every_sample_surface_image() {
    let (with_ydup, images) = sample_images();
    assert_eq!(with_ydup, 42);
    let n = images.len();
    assert!(n >= 20, "{n}");
    let mut off_plane = 0;
    for (label, yd, m) in &images {
        let im = m.mirrored_y(*yd);
        assert_eq!(im.vertices.len(), m.vertices.len(), "{label}");
        for (a, b) in m.vertices.iter().zip(&im.vertices) {
            assert_eq!(a.x.to_bits(), b.x.to_bits(), "{label}");
            assert_eq!(a.z.to_bits(), b.z.to_bits(), "{label}");
            assert_eq!(b.y.to_bits(), (-a.y + 2.0 * yd).to_bits(), "{label}");
        }
        for (t, u) in m.triangles.iter().zip(&im.triangles) {
            assert_eq!(*u, [t[0], t[2], t[1]], "{label}");
        }
        let w = check(&im.stl_triangles()).unwrap_or_else(|e| panic!("{label}: {e}"));
        assert_eq!(
            (w.triangles, w.vertices, w.euler()),
            (m.triangles.len(), m.vertices.len(), 2),
            "{label}"
        );
        let (v, a) = (m.volume(), m.area());
        assert!(v > 0.0 && im.volume() > 0.0, "{label}");
        let back = im.mirrored_y(*yd);
        assert_eq!(back.triangles, m.triangles, "{label}");
        if *yd == 0.0 {
            assert_eq!(im.volume().to_bits(), v.to_bits(), "{label}");
            assert_eq!(im.area().to_bits(), a.to_bits(), "{label}");
            assert_eq!(back, *m, "{label}");
        } else {
            off_plane += 1;
            assert!((im.volume() - v).abs() <= 1e-12 * v, "{label}");
            assert!((im.area() - a).abs() <= 1e-12 * a, "{label}");
            let size = m.vertices.iter().map(|p| p.length()).fold(0.0, f64::max);
            for (p, q) in back.vertices.iter().zip(&m.vertices) {
                assert!((p.y - q.y).abs() <= 1e-15 * size, "{label}");
            }
        }
        // The image lies on the other side of the plane.
        let side = |mesh: &IndexedMesh| {
            mesh.vertices.iter().map(|p| p.y - yd).sum::<f64>() / mesh.vertices.len() as f64
        };
        assert!(side(m) * side(&im) <= 0.0, "{label}");
    }
    println!("{n} sample surface images, {off_plane} with Ydup != 0");
}

fn corners(t: &[Triangle]) -> Vec<[f64; 3]> {
    let mut v: Vec<[f64; 3]> = t.iter().flat_map(|t| t.vertices).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v.dedup();
    v
}

#[test]
fn body_images_match_avls_image_nodes() {
    let dir = workspace_root().join("tests/data/avl-quirks/ydup-iysym");
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).map_err(|e| e.to_string());
    let y13 = read("y13_body_iysym0.avl").unwrap().replace("\r\n", "\n");
    // The same file with the image plane off y = 0 (the body at y = 1).
    let off = |yd: &str| y13.replace("YDUPLICATE\n0.0\n", &format!("YDUPLICATE\n{yd}\n"));
    let files = [
        ("y13_body_iysym0.avl", y13.clone()),
        ("y13 with YDUPLICATE 0.375", off("0.375")),
        ("y13 with YDUPLICATE -1.3", off("-1.3")),
    ];
    let mut checked = 0;
    for (file_name, src) in &files {
        assert_eq!(src.matches("YDUPLICATE").count(), 1, "{file_name}");
        let file = parse_avl_reading(src, read).unwrap();
        let shapes = body_shapes(&file, read);
        let layout = body_layout(&file, &shapes).unwrap();
        for (k, body) in file.bodies.iter().enumerate() {
            let Some(yd) = body.y_duplicate else { continue };
            // AVL's order: each body, then its image.
            let parent = &layout.bodies[2 * k];
            let image = &layout.bodies[2 * k + 1];
            let nodes = |b: &volar_geom::mesh::Body| {
                layout.nodes[b.first_node..b.first_node + b.n_nodes].to_vec()
            };
            for n_around in [8, 16, 64] {
                let pm = body_mesh(&nodes(parent), n_around).unwrap();
                let mirrored = mirror_triangles_y(&pm, yd);
                let wp = check(&pm).unwrap();
                let wm = check(&mirrored).unwrap_or_else(|e| panic!("{file_name}: {e}"));
                assert_eq!(wm.euler(), 2);
                if yd == 0.0 {
                    assert_eq!(wm.volume.to_bits(), wp.volume.to_bits(), "{file_name}");
                } else {
                    assert!((wm.volume - wp.volume).abs() <= 1e-12 * wp.volume);
                }
                assert!(wm.volume > 0.0);
                // The mesh of AVL's own image nodes has the same points
                // (the ring points are symmetric about the body's xz plane).
                let built = body_mesh(&nodes(image), n_around).unwrap();
                let (a, b) = (corners(&mirrored), corners(&built));
                assert_eq!(a.len(), b.len(), "{file_name}");
                let size = a
                    .iter()
                    .map(|p| p.iter().map(|c| c.abs()).fold(0.0, f64::max))
                    .fold(0.0, f64::max);
                // Each point has a partner in the other set (and the sets
                // have equal sizes): nearest neighbours, both ways.
                let near = |p: &[f64; 3], set: &[[f64; 3]]| {
                    set.iter()
                        .map(|q| (0..3).map(|c| (p[c] - q[c]).abs()).fold(0.0, f64::max))
                        .fold(f64::INFINITY, f64::min)
                };
                for p in &a {
                    assert!(near(p, &b) <= 1e-12 * size, "{file_name}: {p:?}");
                }
                for q in &b {
                    assert!(near(q, &a) <= 1e-12 * size, "{file_name}: {q:?}");
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 9);
}
