//! T2800: the pressures on the real surfaces as a VTK file (`oml_vtk`),
//! read back by a strict reader and compared with `oml_surfaces` for every
//! geometry of `tests/data/cpoml`. The files were also read with VTK 9.6's
//! own `vtkPolyDataReader` when this was written.

use volar_aero::oml::{OmlSurface, oml_csv, oml_surfaces, oml_vtk};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, workspace_root};

type P = [f64; 3];

struct Vtk {
    title: String,
    points: Vec<P>,
    cells: Vec<[usize; 4]>,
    cp: Vec<f64>,
    /// `side`, `surface`, `strip`, `vortex`.
    ids: [Vec<usize>; 4],
}

fn parse(text: &str) -> Vtk {
    let mut lines = text.lines();
    let mut next = || lines.next().expect("the file ends early");
    assert_eq!(next(), "# vtk DataFile Version 3.0");
    let title = next().to_owned();
    assert!(title.len() <= 255 && title.is_ascii());
    assert_eq!(next(), "ASCII");
    assert_eq!(next(), "DATASET POLYDATA");
    let n = next().strip_prefix("POINTS ").unwrap();
    let n: usize = n.strip_suffix(" double").unwrap().parse().unwrap();
    let real = |t: &str| -> f64 {
        assert!(t != "NaN" && !t.starts_with("-0e"), "{t}");
        t.parse().unwrap()
    };
    let points = (0..n)
        .map(|_| {
            let v: Vec<f64> = next().split(' ').map(real).collect();
            v.try_into().unwrap()
        })
        .collect();
    let t = next().strip_prefix("POLYGONS ").unwrap();
    let (t, size) = t.split_once(' ').unwrap();
    let t: usize = t.parse().unwrap();
    assert_eq!(size.parse::<usize>().unwrap(), 5 * t);
    let cells = (0..t)
        .map(|_| {
            let corners = next().strip_prefix("4 ").unwrap().split(' ');
            let v: Vec<usize> = corners.map(|c| c.parse().unwrap()).collect();
            assert!(v.iter().all(|&i| i < n));
            v.try_into().unwrap()
        })
        .collect();
    assert_eq!(next(), format!("CELL_DATA {t}"));
    let mut column = |name: &str, kind: &str| -> Vec<&str> {
        assert_eq!(next(), format!("SCALARS {name} {kind} 1"));
        assert_eq!(next(), "LOOKUP_TABLE default");
        (0..t).map(|_| next()).collect()
    };
    let cp = column("cp", "double").into_iter().map(real).collect();
    let ids = ["side", "surface", "strip", "vortex"].map(|name| {
        let c = column(name, "int");
        c.into_iter().map(|i| i.parse().unwrap()).collect()
    });
    assert!(lines.next().is_none() && text.ends_with('\n'));
    Vtk {
        title,
        points,
        cells,
        cp,
        ids,
    }
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn center(c: [P; 4]) -> P {
    [0, 1, 2].map(|i| 0.25 * c.iter().map(|p| p[i]).sum::<f64>())
}

/// The bits, with one kind of NaN: the airfoil of d81's last fuselage
/// section has no heights at some points, as in AVL.
fn bits(p: P) -> [u64; 3] {
    p.map(|x| if x.is_nan() { f64::NAN } else { x }.to_bits())
}

/// Lower (0) or upper (1) point of an edge's row; `-0` is written as `0`.
fn side_of(p: &[f64; 6], side: usize) -> P {
    [p[side] + 0.0, p[2 + side] + 0.0, p[4 + side] + 0.0]
}

fn mesh(name: &str) -> Mesh {
    let own = workspace_root().join(format!("tests/data/cpoml/files/{name}.avl"));
    let path = if own.is_file() {
        own
    } else {
        runs_dir().join(format!("{name}.avl"))
    };
    let bytes = std::fs::read(&path).unwrap();
    let dir = path.parent().unwrap();
    let file = load_avl_bytes(&bytes, dir).unwrap();
    Mesh::from_avl(&file, dir, volar_io::text::decode(&bytes).latin1).unwrap()
}

fn recorded() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(workspace_root().join("tests/data/cpoml"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|f| f.strip_suffix(".dat").map(str::to_owned))
        .collect();
    out.sort();
    out
}

/// Loads that differ from element to element.
fn some_loads(m: &Mesh) -> Vec<f64> {
    let one = |k: usize| (0.37 * k as f64).sin() * 0.8;
    (0..m.vortices.len()).map(one).collect()
}

#[test]
fn every_element_of_every_file() {
    let (mut files, mut quads, mut thick) = (0, 0, 0);
    for name in recorded() {
        let m = mesh(&name);
        let surfaces = oml_surfaces(&m, &some_loads(&m)).unwrap();
        let v = parse(&oml_vtk(&surfaces));
        let n = m.vortices.len();
        assert_eq!(v.cells.len(), 2 * n, "{name}");
        assert_eq!(v.cp.len(), 2 * n, "{name}");
        // A strip's two edges, below and above.
        let points: usize = m.strips.iter().map(|s| 4 * (s.n_vortices + 1)).sum();
        assert_eq!(v.points.len(), points, "{name}");
        let csv = oml_csv(&surfaces);
        let rows: Vec<Vec<f64>> = csv
            .lines()
            .skip(1)
            .map(|l| l.split(',').map(|x| x.parse().unwrap()).collect())
            .collect();
        for k in 0..2 * n {
            let at = format!("{name}, quad {k}");
            let (side, row) = (k / n, &rows[k % n]);
            let ids: [usize; 4] = [0, 1, 2, 3].map(|c| v.ids[c][k]);
            assert_eq!(ids[0], side, "{at}");
            assert_eq!(
                ids[1..].iter().map(|&i| i as f64).collect::<Vec<_>>(),
                row[..3]
            );
            let cp = row[9 + side];
            assert!(
                v.cp[k].to_bits() == (cp + 0.0).to_bits() || (cp.is_nan() && v.cp[k].is_nan()),
                "{at}"
            );
            // The corners, from the strip's edges by its place in the mesh.
            let [_, surface, strip, vortex] = ids;
            let s = &surfaces[surface];
            let place = s.ids.iter().position(|i| i[0] == strip).unwrap() / s.n_chord;
            let [a, b] = &s.edges[place];
            let c = vortex - m.strips[strip].first_vortex;
            let p = |row: &[f64; 6]| side_of(row, side);
            let want = if side == 0 {
                [p(&a[c]), p(&b[c]), p(&b[c + 1]), p(&a[c + 1])]
            } else {
                [p(&a[c]), p(&a[c + 1]), p(&b[c + 1]), p(&b[c])]
            };
            let got = v.cells[k].map(|i| v.points[i]);
            assert_eq!(got.map(bits), want.map(bits), "{at}");
            // The normal points away from the element's other side.
            let other = v.cells[(k + n) % (2 * n)].map(|i| v.points[i]);
            let normal = cross(sub(got[2], got[0]), sub(got[3], got[1]));
            let through = sub(center(got), center(other));
            // Without a thickness there is only round-off between them.
            if dot(through, through).sqrt() > 1e-12 {
                assert!(dot(normal, through) > 0.0, "{at}");
                thick += 1;
            }
        }
        files += 1;
        quads += v.cells.len();
    }
    assert_eq!((files, quads), (29, 16234));
    assert_eq!(thick, 7480);
}

/// The strips' edges hold every strip's own leading edge, AVL's grid is
/// made of them, and what it leaves out is there: the tip edge of a fin.
#[test]
fn the_edges_and_avls_grid() {
    let mut folded = Vec::new();
    for name in recorded() {
        let m = mesh(&name);
        for (k, s) in oml_surfaces(&m, &some_loads(&m))
            .unwrap()
            .iter()
            .enumerate()
        {
            let at = format!("{name}, surface {k}");
            assert_eq!(s.edges.len(), s.n_span, "{at}");
            let rows = s
                .edges
                .iter()
                .map(|e| &e[0])
                .chain(s.edges.last().map(|e| &e[1]));
            let rows: Vec<[u64; 6]> = rows.flatten().map(|p| p.map(f64::to_bits)).collect();
            let grid: Vec<[u64; 6]> = s.grid.iter().map(|p| p.map(f64::to_bits)).collect();
            assert_eq!(rows, grid, "{at}");
            for (e, ids) in s.edges.iter().zip(s.ids.chunks(s.n_chord)) {
                let st = &m.strips[ids[0][0]];
                for (e, le) in e.iter().zip([st.le_left, st.le_right]) {
                    assert_eq!(e.len(), s.n_chord + 1, "{at}");
                    assert_eq!(e[0], [le.x, le.x, le.y, le.y, le.z, le.z], "{at}");
                }
            }
            // Does the grid have every strip edge?
            let all: Vec<P> = s
                .edges
                .iter()
                .flatten()
                .map(|e| side_of(&e[0], 0))
                .collect();
            let in_grid = |p: &P| s.grid.iter().any(|g| side_of(g, 0) == *p);
            if !all.iter().all(in_grid) {
                folded.push(format!("{name}: {}", s.name.trim()));
            }
        }
    }
    let list = "allegro: Vertical tail, bd: Vertical tail, bdc: Vertical tail, d81: Fin, \
                d81: Fin (YDUP), many: Fin, right to left, ow: VSTAB, plane: FIN, \
                sample: FIN, sub: Vertical tail, supergee: Rudder, supra: Fin, \
                vanilla: V-stab, vanilla2: V-stab";
    assert_eq!(folded.join(", "), list);
}

/// The whole text for one element with a missing pressure, a negative zero
/// and a name that isn't ASCII.
#[test]
fn exact_text() {
    let row = |x: f64, y: f64, z: f64| [x, x, y, y, -z, z];
    let one = |name: &str, cp: [f64; 2], strip: usize| OmlSurface {
        name: name.into(),
        component: 1,
        n_span: 1,
        n_chord: 1,
        reflected: false,
        sections: vec![1, 2],
        grid: vec![],
        elements: vec![[0.5, 0.5, 0.5, 0.5, -0.05, 0.05, cp[0], cp[1]]],
        ids: vec![[strip, strip]],
        edges: vec![[
            vec![row(0.0, 0.0, 0.0), row(1.0, 0.0, 0.125)],
            vec![row(0.0, 2.5, 0.0), row(1.0, 2.5, 0.125)],
        ]],
    };
    let points = "0e0 0e0 0e0\n1e0 0e0 -1.25e-1\n0e0 2.5e0 0e0\n1e0 2.5e0 -1.25e-1\n\
                  0e0 0e0 0e0\n1e0 0e0 1.25e-1\n0e0 2.5e0 0e0\n1e0 2.5e0 1.25e-1\n";
    // The second surface's strip comes first in the mesh.
    let got = oml_vtk(&[
        one(" Fl\u{fc}gel 1  ", [0.25, -1e-3], 1),
        one("Tail", [f64::NAN, -0.0], 0),
    ]);
    let table = "LOOKUP_TABLE default";
    assert_eq!(
        got,
        format!(
            "# vtk DataFile Version 3.0\nVOLAR pressures: 0 Fl?gel 1, 1 Tail\nASCII\n\
             DATASET POLYDATA\nPOINTS 16 double\n{points}{points}POLYGONS 4 20\n\
             4 8 10 11 9\n4 0 2 3 1\n4 12 13 15 14\n4 4 5 7 6\nCELL_DATA 4\n\
             SCALARS cp double 1\n{table}\nnan\n2.5e-1\n0e0\n-1e-3\n\
             SCALARS side int 1\n{table}\n0\n0\n1\n1\n\
             SCALARS surface int 1\n{table}\n1\n0\n1\n0\n\
             SCALARS strip int 1\n{table}\n0\n1\n0\n1\n\
             SCALARS vortex int 1\n{table}\n0\n1\n0\n1\n"
        )
    );
    let none = oml_vtk(&[]);
    assert!(none.contains("\nVOLAR pressures: none\n") && none.contains("\nPOLYGONS 0 0\n"));
    let v = parse(&none);
    assert!(v.title.ends_with("none") && v.points.is_empty() && v.cells.is_empty());
}
