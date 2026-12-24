//! T2794: the strip edge each `SECTION` sits on (`Surface::section_edges`,
//! AVL's `ICNTSEC`) against the section indices AVL 3.52's `CPOM` wrote for
//! every sample and for a wing with nine sections
//! (`tests/data/cpoml/section-indices.txt`).

use std::path::PathBuf;

use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::{Mesh, Surface};
use volar_testdata::{runs_dir, workspace_root};

fn mesh(name: &str) -> Mesh {
    let own = workspace_root().join(format!("tests/data/cpoml/files/{name}.avl"));
    let path: PathBuf = if own.is_file() {
        own
    } else {
        runs_dir().join(format!("{name}.avl"))
    };
    let bytes = std::fs::read(&path).unwrap();
    let dir = path.parent().unwrap();
    let file = load_avl_bytes(&bytes, dir).unwrap();
    Mesh::from_avl(&file, dir, volar_io::text::decode(&bytes).latin1).unwrap()
}

/// The indices as `CPOM` writes them: from 1, and for a surface that runs
/// right to left counted from its other end.
fn as_written(mesh: &Mesh, s: &Surface) -> Vec<usize> {
    let y = |j: usize| mesh.strips[s.first_strip + j].le_left.y;
    if s.n_span == 1 || y(s.n_span - 1) > y(0) {
        s.section_edges.iter().map(|e| e + 1).collect()
    } else {
        let edges = s.section_edges.iter().rev();
        edges.map(|e| s.n_span - e + 1).collect()
    }
}

#[test]
fn every_recorded_surface_has_avls_section_indices() {
    let path = workspace_root().join("tests/data/cpoml/section-indices.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    let (mut samples, mut surfaces, mut reversed, mut shared) = (0, 0, 0, 0);
    while let Some(head) = lines.next() {
        let w: Vec<&str> = head.split(' ').collect();
        assert_eq!((w.len(), w[0]), (3, "sample"), "{head}");
        let m = mesh(w[1]);
        assert_eq!(m.surfaces.len(), w[2].parse::<usize>().unwrap(), "{head}");
        samples += 1;
        for s in &m.surfaces {
            let imags = if s.reflected { -1 } else { 1 };
            let idx = as_written(&m, s);
            let mut row = format!("{} {} {} {imags} :", s.component, s.n_span, s.n_chord);
            for i in &idx {
                row.push_str(&format!(" {i}"));
            }
            assert_eq!(Some(row.as_str()), lines.next(), "{}: {}", w[1], s.name);
            surfaces += 1;
            let forward: Vec<usize> = s.section_edges.iter().map(|e| e + 1).collect();
            reversed += usize::from(idx != forward);
            shared += usize::from(idx.windows(2).any(|p| p[0] == p[1]));
        }
    }
    // SURFACES and two sections on one edge (many.avl and its image).
    assert_eq!((samples, surfaces, reversed, shared), (56, 207, 42, 2));
}

/// Each section of `many.avl` (not scaled or moved) has its leading edge at
/// the strip edge the index names; the interval without strips leaves the
/// third section on the second one's edge, and the later ones move in by its
/// length, so only the sections before it are exact.
#[test]
fn the_edges_lie_on_the_sections() {
    let m = mesh("many");
    let wing = &m.surfaces[0];
    assert_eq!(wing.section_edges, [0, 2, 2, 5, 7, 8, 10, 11, 15]);
    assert_eq!(m.surfaces[1].section_edges, wing.section_edges);
    let edge = |s: &Surface, k: usize| {
        let strips = &m.strips[s.first_strip..][..s.n_span];
        strips
            .get(k)
            .map_or_else(|| strips[k - 1].le_right, |st| st.le_left)
    };
    for (y, k) in [(0.0, 0), (0.5, 2), (3.5, 15)] {
        assert!(
            (edge(wing, k).y - y).abs() < 1e-9,
            "{y}: {}",
            edge(wing, k).y
        );
    }
    let fin = &m.surfaces[2];
    assert_eq!(fin.section_edges, [0, 3, 6]);
    for (z, &k) in [1.5, 0.7, 0.0].iter().zip(&fin.section_edges) {
        assert!((edge(fin, k).z - z).abs() < 1e-9, "{z}: {}", edge(fin, k).z);
    }
    assert_eq!(m.surfaces[3].section_edges, [0, 1]);
}
