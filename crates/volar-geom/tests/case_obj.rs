//! T663: a whole case as one Wavefront OBJ file.
//!
//! A small strict OBJ parser below reads the file back. For every sample
//! case, with and without touching pairs merged:
//!
//! - the header counts are exact; every vertex is distinct (as a number,
//!   `-0` written `0`) and used; face numbers are 1-based and in range;
//! - the groups carry the STL names in order, and their triangles equal the
//!   ASCII STL's read-back bit for bit, apart from `-0` read as `0`;
//! - every edge of a group is used twice (once each way, by vertex number),
//!   and a group has as many vertices as the watertight check counts.

use std::collections::{HashMap, HashSet};
use volar_geom::input::load_avl_bytes;
use volar_geom::solids::{CaseSolids, case_solids};
use volar_geom::watertight::check;
use volar_io::stl::{Triangle, read_ascii};
use volar_testdata::runs_dir;

struct Obj {
    vertices: Vec<[f64; 3]>,
    /// Group name and faces (0-based vertex numbers).
    groups: Vec<(String, Vec<[usize; 3]>)>,
}

fn parse(text: &str) -> Obj {
    let mut lines = text.lines();
    let header = lines.next().expect("empty file");
    let counts: Vec<usize> = header
        .strip_prefix("# VOLAR OBJ: ")
        .expect(header)
        .split(", ")
        .zip([" solids", " vertices", " triangles"])
        .map(|(part, unit)| part.strip_suffix(unit).expect(part).parse().unwrap())
        .collect();
    assert_eq!(counts.len(), 3, "{header}");
    let mut obj = Obj {
        vertices: Vec::new(),
        groups: Vec::new(),
    };
    for line in lines {
        let (key, rest) = line.split_once(' ').expect(line);
        match key {
            "v" => {
                assert!(obj.groups.is_empty(), "vertex after a group: {line}");
                let v: Vec<f64> = rest.split(' ').map(|x| x.parse().unwrap()).collect();
                obj.vertices.push(v.try_into().expect(line));
            }
            "g" => {
                assert!(!rest.is_empty() && !rest.contains(' '), "{line}");
                obj.groups.push((rest.to_string(), Vec::new()));
            }
            "f" => {
                let f: Vec<usize> = rest.split(' ').map(|x| x.parse().unwrap()).collect();
                let f: [usize; 3] = f.try_into().expect(line);
                for &i in &f {
                    assert!(i >= 1 && i <= obj.vertices.len(), "{line}");
                }
                obj.groups.last_mut().expect(line).1.push(f.map(|i| i - 1));
            }
            _ => panic!("unexpected line {line}"),
        }
    }
    let triangles: usize = obj.groups.iter().map(|g| g.1.len()).sum();
    assert_eq!(
        counts,
        [obj.groups.len(), obj.vertices.len(), triangles],
        "{header}"
    );
    assert!(text.ends_with('\n'));
    obj
}

fn no_neg_zero(t: &Triangle) -> [[u64; 3]; 3] {
    t.vertices.map(|p| p.map(|x| (x + 0.0).to_bits()))
}

fn check_case(name: &str, c: &CaseSolids) -> (usize, usize) {
    let obj = parse(&c.obj().unwrap());
    // Distinct (as numbers) and used.
    let distinct: HashSet<[u64; 3]> = obj
        .vertices
        .iter()
        .map(|p| {
            assert!(
                p.iter().all(|x| x.to_bits() != (-0.0f64).to_bits()),
                "{name}"
            );
            p.map(f64::to_bits)
        })
        .collect();
    assert_eq!(distinct.len(), obj.vertices.len(), "{name}");
    let used: HashSet<usize> = obj
        .groups
        .iter()
        .flat_map(|g| g.1.iter().flatten().copied())
        .collect();
    assert_eq!(used.len(), obj.vertices.len(), "{name}");
    // Same triangles as the STL, in the same groups.
    // An empty STL file is no file at all to `read_ascii`.
    let stl = if c.solids.is_empty() {
        Vec::new()
    } else {
        read_ascii(&c.ascii_stl().unwrap()).unwrap()
    };
    assert_eq!(stl.len(), obj.groups.len(), "{name}");
    for ((s, (gname, faces)), solid) in stl.iter().zip(&obj.groups).zip(&c.solids) {
        assert_eq!(&s.name, gname, "{name}");
        assert_eq!(s.facets.len(), faces.len(), "{name} {gname}");
        for (f, face) in s.facets.iter().zip(faces) {
            let t = Triangle::new(
                obj.vertices[face[0]],
                obj.vertices[face[1]],
                obj.vertices[face[2]],
            );
            assert_eq!(no_neg_zero(&t), no_neg_zero(&f.triangle), "{name} {gname}");
        }
        // Every edge twice, once each way, by vertex number.
        let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
        for &[a, b, c2] in faces {
            for e in [(a, b), (b, c2), (c2, a)] {
                *edges.entry(e).or_default() += 1;
            }
        }
        for (&(a, b), &n) in &edges {
            assert_eq!(n, 1, "{name} {gname}: edge {a}->{b} used {n} times");
            assert_eq!(
                edges.get(&(b, a)),
                Some(&1),
                "{name} {gname}: open edge {a}->{b}"
            );
        }
        let w = check(&solid.triangles).unwrap();
        let group_vertices: HashSet<usize> = faces.iter().flatten().copied().collect();
        assert_eq!(group_vertices.len(), w.vertices, "{name} {gname}");
        assert_eq!(edges.len(), 2 * w.edges, "{name} {gname}");
    }
    (obj.vertices.len(), obj.groups.len())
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
    let (mut files, mut merged_fewer, mut empty) = (0, 0, 0);
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, &dir) else {
            continue;
        };
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let c = case_solids(&file, &dir, latin1, 16).unwrap();
        files += 1;
        let (v0, g0) = check_case(&name, &c);
        if g0 == 0 {
            assert_eq!(
                c.obj().unwrap(),
                "# VOLAR OBJ: 0 solids, 0 vertices, 0 triangles\n"
            );
            empty += 1;
        }
        let m = c.with_touching_pairs_merged(&file);
        let (v1, g1) = check_case(&format!("{name} merged"), &m);
        if g1 < g0 {
            // A merged pair drops both caps; the shared ring stays.
            assert!(v1 <= v0, "{name}");
            merged_fewer += 1;
        }
    }
    assert_eq!(files, 55);
    // 31 samples have nothing to mesh (flat default sections); 17 have
    // a surface touching its image on the YDUPLICATE plane.
    assert_eq!((empty, merged_fewer), (31, 17));
}
