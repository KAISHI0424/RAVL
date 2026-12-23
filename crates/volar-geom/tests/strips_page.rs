//! T1858: docs/theory/strips.md's interpolation block (leading edge
//! `r(f) = (1 − f) rL + f rR`, chord `c(f) = (1 − f) cL + f cR`) holds on
//! every strip of every sample of reference/avl-3.52/runs: a strip's
//! centre leading edge and chord sit at one fraction t of the way from its
//! left edge to its right edge, the same t for x, y, z and the chord, to
//! 1e-10 of the strip's size (the geometry tolerance).

use std::path::Path;

use volar_geom::mesh::Mesh;
use volar_testdata::{doc_blocks, runs_dir};

fn mesh_of(dir: &Path, name: &str) -> Mesh {
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, dir).unwrap();
    Mesh::from_avl(&file, dir, latin1).unwrap()
}

#[test]
fn every_strip_interpolates_linearly_between_its_edges() {
    let block = doc_blocks("docs/theory/strips.md", "text")
        .into_iter()
        .find(|b| b.starts_with("leading edge"))
        .expect("the interpolation block");
    assert!(block.contains("r(f) = (1 − f) rL + f rR"), "{block}");
    assert!(block.contains("c(f) = (1 − f) cL + f cR"), "{block}");
    let mut names: Vec<String> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let (mut strips, mut samples) = (0, 0);
    for name in &names {
        let mesh = mesh_of(&runs_dir(), name);
        samples += 1;
        for (j, s) in mesh.strips.iter().enumerate() {
            let a = [s.le_left.x, s.le_left.y, s.le_left.z, s.chord_left];
            let m = [s.le.x, s.le.y, s.le.z, s.chord];
            let b = [s.le_right.x, s.le_right.y, s.le_right.z, s.chord_right];
            let d: Vec<f64> = (0..4).map(|k| b[k] - a[k]).collect();
            let len2: f64 = d.iter().map(|v| v * v).sum();
            assert!(len2 > 0.0, "{name} strip {}: zero-size strip", j + 1);
            // The fraction along the edge-to-edge line, then the distance
            // of the centre from that line.
            let t = (0..4).map(|k| (m[k] - a[k]) * d[k]).sum::<f64>() / len2;
            assert!((0.0..=1.0).contains(&t), "{name} strip {}: t {t}", j + 1);
            let off: f64 = (0..4)
                .map(|k| (m[k] - a[k] - t * d[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(
                off <= 1e-10 * len2.sqrt().max(s.chord.abs()),
                "{name} strip {}: {off} off the line (t {t})",
                j + 1
            );
            strips += 1;
        }
    }
    assert_eq!((samples, strips), (55, 3668));
    eprintln!("{samples} samples, {strips} strips");
}
