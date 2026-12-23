//! T664: a whole case as one VTK legacy PolyData file.
//!
//! A strict reader below parses the file back. For every sample case, with
//! and without touching pairs merged:
//!
//! - the eight keyword lines are where the format puts them, and the point,
//!   polygon (and size `4 T`) and cell-data counts are exact;
//! - the title is `volar_io::vtk::title` of the STL names;
//! - every point is used and distinct; cells read back, in solid order, to
//!   the ASCII STL's triangles bit for bit (apart from `-0`), with the
//!   solid's id;
//!
//! and vanilla's wing at 4 chord points (with its image) is pinned in
//! `tests/data/vanilla-low.vtk` (regenerate with `VOLAR_UPDATE_SNAPSHOTS=1`).

use std::collections::HashSet;
use volar_geom::input::load_avl_bytes;
use volar_geom::loft::wing_mesh_with;
use volar_geom::solids::{CaseSolids, NamedSolid, SolidKind, case_solids};
use volar_io::stl::{Triangle, read_ascii};
use volar_testdata::{runs_dir, workspace_root};

struct Vtk {
    title: String,
    points: Vec<[f64; 3]>,
    cells: Vec<[usize; 3]>,
    ids: Vec<usize>,
}

fn parse(text: &str) -> Vtk {
    assert!(text.ends_with('\n'));
    let mut lines = text.lines();
    let mut next = || lines.next().expect("file ends early");
    assert_eq!(next(), "# vtk DataFile Version 3.0");
    let title = next().to_string();
    assert!(title.len() <= 255);
    assert_eq!(next(), "ASCII");
    assert_eq!(next(), "DATASET POLYDATA");
    let n: usize = next()
        .strip_prefix("POINTS ")
        .and_then(|r| r.strip_suffix(" double"))
        .unwrap()
        .parse()
        .unwrap();
    let points: Vec<[f64; 3]> = (0..n)
        .map(|_| {
            let v: Vec<f64> = next().split(' ').map(|x| x.parse().unwrap()).collect();
            v.try_into().unwrap()
        })
        .collect();
    let line = next();
    let (t, size) = line
        .strip_prefix("POLYGONS ")
        .and_then(|r| r.split_once(' '))
        .expect(line);
    let t: usize = t.parse().unwrap();
    assert_eq!(size.parse::<usize>().unwrap(), 4 * t, "{line}");
    let cells: Vec<[usize; 3]> = (0..t)
        .map(|_| {
            let v: Vec<usize> = next().split(' ').map(|x| x.parse().unwrap()).collect();
            assert_eq!(v.len(), 4);
            assert_eq!(v[0], 3);
            for &i in &v[1..] {
                assert!(i < n);
            }
            [v[1], v[2], v[3]]
        })
        .collect();
    assert_eq!(next(), format!("CELL_DATA {t}"));
    assert_eq!(next(), "SCALARS solid_id int 1");
    assert_eq!(next(), "LOOKUP_TABLE default");
    let ids: Vec<usize> = (0..t).map(|_| next().parse().unwrap()).collect();
    // Nothing after the last id: 9 keyword and title lines, then the data.
    assert_eq!(text.lines().count(), 9 + n + 2 * t);
    Vtk {
        title,
        points,
        cells,
        ids,
    }
}

fn no_neg_zero(t: &Triangle) -> [[u64; 3]; 3] {
    t.vertices.map(|p| p.map(|x| (x + 0.0).to_bits()))
}

fn check_case(name: &str, c: &CaseSolids) {
    let v = parse(&c.vtk().unwrap());
    let stl_solids = c.stl_solids();
    let names: Vec<&str> = stl_solids.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(v.title, volar_io::vtk::title(&names), "{name}");
    let distinct: HashSet<[u64; 3]> = v
        .points
        .iter()
        .map(|p| {
            assert!(p.iter().all(|x| x.to_bits() != (-0.0f64).to_bits()));
            p.map(f64::to_bits)
        })
        .collect();
    assert_eq!(distinct.len(), v.points.len(), "{name}");
    let used: HashSet<usize> = v.cells.iter().flatten().copied().collect();
    assert_eq!(used.len(), v.points.len(), "{name}");
    let stl = if c.solids.is_empty() {
        Vec::new()
    } else {
        read_ascii(&c.ascii_stl().unwrap()).unwrap()
    };
    let want: Vec<(usize, [[u64; 3]; 3])> = stl
        .iter()
        .enumerate()
        .flat_map(|(id, s)| s.facets.iter().map(move |f| (id, no_neg_zero(&f.triangle))))
        .collect();
    let got: Vec<(usize, [[u64; 3]; 3])> = v
        .cells
        .iter()
        .zip(&v.ids)
        .map(|(f, &id)| {
            let t = Triangle::new(v.points[f[0]], v.points[f[1]], v.points[f[2]]);
            (id, no_neg_zero(&t))
        })
        .collect();
    assert_eq!(got, want, "{name}");
}

#[test]
fn every_sample() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut files = 0;
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 16).unwrap();
        files += 1;
        check_case(&name, &c);
        check_case(
            &format!("{name} merged"),
            &c.with_touching_pairs_merged(&file),
        );
    }
    assert_eq!(files, 55);
}

#[test]
fn vanilla_low_resolution_snapshot() {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("vanilla.avl")).unwrap();
    let file = load_avl_bytes(&bytes, &dir).unwrap();
    let wing = &file.surfaces[0];
    assert_eq!(wing.name, "Wing");
    let m = wing_mesh_with(wing, &dir, 4).unwrap();
    let c = CaseSolids {
        solids: vec![
            NamedSolid {
                name: wing.name.clone(),
                kind: SolidKind::Surface { index: 0 },
                triangles: m.stl_triangles(),
            },
            NamedSolid {
                name: "Wing (YDUP)".into(),
                kind: SolidKind::SurfaceImage { index: 0 },
                triangles: m.mirrored_y(wing.y_duplicate.unwrap()).stl_triangles(),
            },
        ],
        skipped: vec![],
    };
    check_case("vanilla low", &c);
    let text = c.vtk().unwrap();
    let v = parse(&text);
    assert_eq!(v.title, "VOLAR solids: 0 Wing, 1 Wing_YDUP");
    let path = workspace_root().join("tests/data/vanilla-low.vtk");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(text, want, "tests/data/vanilla-low.vtk");
}
