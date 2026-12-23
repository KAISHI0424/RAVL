//! T641: `case_solids` gives every surface and body of a file, with its
//! `YDUPLICATE` image, as a named closed solid in AVL's order.
//!
//! On every sample file AVL loads (55):
//! - the names and kinds, in order, of the solids and the skipped
//!   surfaces and bodies together equal AVL's own surface and body lists
//!   (`Mesh::from_avl`, which equals AVL's geometry dumps), images
//!   included;
//! - every solid passes the watertight checker with Euler characteristic 2
//!   and a positive volume;
//! - a surface solid is `wing_mesh` of its surface, an image is
//!   `mirror_triangles_y` of its parent, bit for bit;
//! - the list (names, kinds, triangle counts, skip reasons) equals the
//!   committed snapshot `tests/data/case-solids.txt` (regenerate with
//!   `VOLAR_UPDATE_SNAPSHOTS=1`).

use volar_geom::input::load_avl_bytes;
use volar_geom::loft::{mirror_triangles_y, wing_mesh};
use volar_geom::mesh::Mesh;
use volar_geom::solids::{CaseSolids, SolidKind, case_solids};
use volar_geom::watertight::check;
use volar_testdata::{runs_dir, workspace_root};

const BODY_POINTS: usize = 16;

fn samples() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    names
}

fn kind_text(k: SolidKind) -> String {
    match k {
        SolidKind::Surface { index } => format!("surface {}", index + 1),
        SolidKind::SurfaceImage { index } => format!("surface {} image", index + 1),
        SolidKind::Body { index } => format!("body {}", index + 1),
        SolidKind::BodyImage { index } => format!("body {} image", index + 1),
    }
}

fn snapshot_lines(name: &str, c: &CaseSolids) -> Vec<String> {
    let mut out: Vec<String> = c
        .solids
        .iter()
        .map(|s| {
            format!(
                "{name}: {} \"{}\": {} triangles",
                kind_text(s.kind),
                s.name,
                s.triangles.len()
            )
        })
        .collect();
    out.extend(c.skipped.iter().map(|s| {
        format!(
            "{name}: {} \"{}\" skipped: {}",
            kind_text(s.kind),
            s.name,
            s.reason
        )
    }));
    out
}

#[test]
fn every_sample() {
    let dir = runs_dir();
    let mut lines = Vec::new();
    let (mut files, mut solids, mut images, mut skipped, mut bodies) = (0, 0, 0, 0, 0);
    for name in samples() {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        files += 1;
        let c = case_solids(&file, &dir, latin1, BODY_POINTS).unwrap();
        let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap();

        // Surfaces: solids and skipped together, with images, are AVL's
        // surface list (a skipped surface's image is skipped with it).
        let mut ours: Vec<(String, bool)> = Vec::new();
        let mut skipped_surfaces = c
            .skipped
            .iter()
            .filter(|s| matches!(s.kind, SolidKind::Surface { .. }))
            .peekable();
        let mut solid_surfaces = c
            .solids
            .iter()
            .filter(|s| {
                matches!(
                    s.kind,
                    SolidKind::Surface { .. } | SolidKind::SurfaceImage { .. }
                )
            })
            .peekable();
        for (index, s) in file.surfaces.iter().enumerate() {
            if skipped_surfaces
                .peek()
                .is_some_and(|k| k.kind == SolidKind::Surface { index })
            {
                let k = skipped_surfaces.next().unwrap();
                ours.push((k.name.clone(), false));
                if s.y_duplicate.is_some() {
                    ours.push((
                        volar_geom::strips::image_surface_name(&s.name, latin1),
                        false,
                    ));
                }
                continue;
            }
            let p = solid_surfaces.next().unwrap();
            assert_eq!(p.kind, SolidKind::Surface { index }, "{name}");
            ours.push((p.name.clone(), true));
            let m = wing_mesh(s, &dir).unwrap();
            assert_eq!(p.triangles, m.stl_triangles(), "{name}: {}", p.name);
            if let Some(yd) = s.y_duplicate {
                let im = solid_surfaces.next().unwrap();
                assert_eq!(im.kind, SolidKind::SurfaceImage { index }, "{name}");
                assert_eq!(im.triangles, mirror_triangles_y(&p.triangles, yd), "{name}");
                ours.push((im.name.clone(), true));
                images += 1;
            }
        }
        assert!(solid_surfaces.next().is_none(), "{name}");
        let avl: Vec<&str> = mesh.surfaces.iter().map(|s| s.name.as_str()).collect();
        let names: Vec<&str> = ours.iter().map(|o| o.0.as_str()).collect();
        assert_eq!(names, avl, "{name}: surface names");

        // Bodies: the same, against AVL's body list.
        let body_names: Vec<String> = {
            let mut v = Vec::new();
            for (index, b) in file.bodies.iter().enumerate() {
                if let Some(k) = c
                    .skipped
                    .iter()
                    .find(|k| k.kind == SolidKind::Body { index })
                {
                    v.push(k.name.clone());
                    assert!(b.y_duplicate.is_none(), "{name}: untested skipped image");
                    continue;
                }
                let p = c
                    .solids
                    .iter()
                    .find(|s| s.kind == SolidKind::Body { index })
                    .unwrap();
                v.push(p.name.clone());
                bodies += 1;
                if let Some(yd) = b.y_duplicate {
                    let im = c
                        .solids
                        .iter()
                        .find(|s| s.kind == SolidKind::BodyImage { index })
                        .unwrap();
                    assert_eq!(im.triangles, mirror_triangles_y(&p.triangles, yd));
                    v.push(im.name.clone());
                    images += 1;
                }
            }
            v
        };
        let avl: Vec<&str> = mesh.bodies.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(body_names, avl, "{name}: body names");

        // AVL's order: surfaces (each then its image), then bodies.
        let first_body = c
            .solids
            .iter()
            .position(|s| matches!(s.kind, SolidKind::Body { .. } | SolidKind::BodyImage { .. }))
            .unwrap_or(c.solids.len());
        assert!(
            c.solids[first_body..]
                .iter()
                .all(|s| matches!(s.kind, SolidKind::Body { .. } | SolidKind::BodyImage { .. })),
            "{name}"
        );

        for s in &c.solids {
            let w = check(&s.triangles).unwrap_or_else(|e| panic!("{name} {}: {e}", s.name));
            assert_eq!(w.euler(), 2, "{name} {}", s.name);
            assert!(w.volume > 0.0, "{name} {}", s.name);
        }
        solids += c.solids.len();
        skipped += c.skipped.len();
        lines.extend(snapshot_lines(&name, &c));
    }
    println!(
        "{files} files: {solids} solids ({images} images, {bodies} bodies), {skipped} skipped"
    );
    assert_eq!(files, 55);
    let text = lines.join("\n") + "\n";
    let path = workspace_root().join("tests/data/case-solids.txt");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want, "tests/data/case-solids.txt");
}

#[test]
fn a_body_without_nodes_is_skipped_with_its_reason() {
    let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nBODY\nPod\n0 1.0\nYDUPLICATE\n1.0\n";
    let file = volar_io::avl::parse_avl(src).unwrap();
    let c = case_solids(&file, std::path::Path::new("."), false, 8).unwrap();
    assert!(c.solids.is_empty());
    assert_eq!(c.skipped.len(), 1);
    assert_eq!(c.skipped[0].kind, SolidKind::Body { index: 0 });
    assert_eq!(c.skipped[0].name, "Pod");
    assert_eq!(c.skipped[0].reason, "a body needs at least 2 nodes, not 0");
}
