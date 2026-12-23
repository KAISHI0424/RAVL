//! T209: `build_bodies` against the bodies AVL 3.52's own INPUT builds
//! (probe `input_bodies`, one process per file): the 10 samples with bodies
//! and the `bfile`, `brange` and `empty-bodies` (T259: `Nbody` 0, 1 and
//! negative, with and without `YDUPLICATE`) scenarios. VOLAR reads each file with
//! `parse_avl_in`, makes each body's thread line from its shape and builds
//! the layout; the body count, names, `LFRST`, `NL`, sizes, `NLNODE` and every
//! node slot (`RL`, `RADL`, stray nodes after images included) must equal
//! AVL's: bit for bit on Linux, to 1e-12 relative elsewhere.
//!
//! Known differences, asserted file by file: AVL refuses `b27` (body on the
//! symmetry plane at the end of the file) and so does VOLAR; in `b03`, `b09`
//! and `b19` AVL builds a body from points left over from an earlier file,
//! which VOLAR drops (see `volar-io`'s `bfile` test).

use volar_geom::input::body_layout;
use volar_io::avl::{BodyShape, parse_avl_in, read_body_shapes};
use volar_testdata::{probe_text, workspace_root};

#[derive(Debug, Default)]
struct AvlFile {
    label: String,
    name: String,
    error: bool,
    nbody: usize,
    nlnode: usize,
    /// name, LFRST, NL (negative as `Nbody` was written: T259), ELBDY,
    /// SRFBDY, VOLBDY
    bodies: Vec<(String, usize, i64, [f64; 3])>,
    /// RL(1:3), RADL
    nodes: Vec<[f64; 4]>,
}

fn avl_files() -> Vec<AvlFile> {
    let text = probe_text("input_bodies").unwrap();
    let mut out: Vec<AvlFile> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first() {
            Some(&"FILE") => {
                let (label, name) = f[1].split_once('/').unwrap();
                out.push(AvlFile {
                    label: label.to_string(),
                    name: name.to_string(),
                    error: f[2] == "1",
                    nbody: f[3].parse().unwrap(),
                    nlnode: f[4].parse().unwrap(),
                    ..Default::default()
                });
            }
            Some(&"BODY") => {
                let (_, rest) = line.split_once('[').unwrap();
                let (name, rest) = rest.rsplit_once(']').unwrap();
                let v: Vec<&str> = rest.split_whitespace().collect();
                let nums = [v[2], v[3], v[4]].map(|s| s.parse::<f64>().unwrap());
                let a = out.last_mut().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), a.bodies.len() + 1);
                a.bodies.push((
                    name.to_string(),
                    v[0].parse().unwrap(),
                    v[1].parse().unwrap(),
                    nums,
                ));
            }
            Some(&"NODE") => {
                let a = out.last_mut().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), a.nodes.len() + 1);
                a.nodes
                    .push([f[2], f[3], f[4], f[5]].map(|s| s.parse().unwrap()));
            }
            _ => {} // INPUT's own messages
        }
    }
    out
}

fn same(a: f64, b: f64, scale: f64) -> bool {
    if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= 1e-12 * scale.max(1.0)
    }
}

const STALE: [&str; 3] = [
    "b03_missing_after_afile.avl",
    "b09_read_error_after_afile.avl",
    "b19_missing_after_good_body.avl",
];

#[test]
fn matches_avl_input_on_every_file() {
    let files = avl_files();
    assert_eq!(files.len(), 59);
    let (mut compared, mut nodes_compared, mut stray, mut images) = (0, 0, 0, 0);
    for a in &files {
        let what = format!("{}/{}", a.label, a.name);
        let dir = match a.label.as_str() {
            "runs" => workspace_root().join("reference/avl-3.52/runs"),
            l => workspace_root().join("tests/data/avl-quirks").join(l),
        };
        let src = std::fs::read_to_string(dir.join(&a.name))
            .unwrap()
            .replace("\r\n", "\n");
        let parsed = parse_avl_in(&src, &dir);
        if a.error {
            assert_eq!(a.name, "b27_on_plane_at_end.avl");
            assert!(parsed.is_err(), "{what}: AVL refused it");
            continue;
        }
        let file = parsed.unwrap_or_else(|e| panic!("{what}: {e}"));
        if STALE.contains(&a.name.as_str()) {
            continue;
        }
        let shapes = read_body_shapes(&file, &dir);
        assert!(shapes.iter().all(BodyShape::is_kept), "{what}");
        let layout = body_layout(&file, &shapes).unwrap();
        assert_eq!(layout.bodies.len(), a.nbody, "{what}: NBODY");
        assert_eq!(layout.nodes.len(), a.nlnode, "{what}: NLNODE");
        assert_eq!(a.nodes.len(), a.nlnode, "{what}");
        for (b, (name, lfrst, nl, size)) in layout.bodies.iter().zip(&a.bodies) {
            assert_eq!(&b.name, name, "{what}");
            // AVL keeps a negative Nbody as NL; it builds no nodes then.
            if *nl < 0 {
                assert!(
                    file.bodies.iter().any(|fb| i64::from(fb.n_body) == *nl),
                    "{what}"
                );
            }
            let nl_nodes = usize::try_from(*nl).unwrap_or(0);
            assert_eq!(
                (b.first_node + 1, b.n_nodes),
                (*lfrst, nl_nodes),
                "{what}: {name}"
            );
            let got = [b.length, b.surface_area, b.volume];
            for (g, w) in got.iter().zip(size) {
                assert!(
                    same(*g, *w, w.abs()),
                    "{what}: {name} size {g:e} vs AVL {w:e}"
                );
            }
        }
        for (l, (n, w)) in layout.nodes.iter().zip(&a.nodes).enumerate() {
            let got = [n.point.x, n.point.y, n.point.z, n.radius];
            let scale = w.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            for (g, v) in got.iter().zip(w) {
                assert!(
                    same(*g, *v, scale),
                    "{what}: node {} {g:e} vs AVL {v:e}",
                    l + 1
                );
            }
            nodes_compared += 1;
        }
        let in_bodies: usize = layout.bodies.iter().map(|b| b.n_nodes).sum();
        images += layout
            .bodies
            .iter()
            .filter(|b| b.name.ends_with(" (YDUP)"))
            .count();
        stray += layout.nodes.len() - in_bodies;
        compared += 1;
    }
    assert_eq!(compared, 55);
    assert_eq!(nodes_compared, 545);
    // One stray node per image body (two bfile scenarios and the
    // empty-bodies ones), but none for an image of a body with a negative
    // Nbody (e05, e06: BDUPL's loop to NVB+1 does not run).
    assert_eq!((stray, images), (9, 11));
}
