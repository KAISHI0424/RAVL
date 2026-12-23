//! T294: the "Apparent mass, inertia" block AVL prints after reading a
//! mass file (`APPSHO`), character for character: on every sample with a
//! `.mass` file (AVL's start-up log in `reference/outputs/<case>/avl.log`)
//! and on the scenario runs of `tests/data/appsho` (two geometries, mass
//! files with a 33-byte inertia unit and a 32-byte mass unit).
//!
//! With glibc's math library the blocks are equal byte for byte. Elsewhere
//! (`volar_testdata::exact_match_tol`) the round-off entries of a tensor
//! (both values within 1e-12 of the tensor's largest entry) may print other
//! noise; every other character stays equal.

use std::path::Path;

use volar_geom::apparent::apparent_mass;
use volar_geom::mesh::Mesh;
use volar_io::mass::{MassFile, read_mass_file};
use volar_testdata::{outputs_dir, runs_dir, sample_cases, workspace_root};

fn mesh_of(dir: &Path, name: &str) -> Mesh {
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, dir).unwrap();
    Mesh::from_avl(&file, dir, latin1).unwrap()
}

/// VOLAR's block for `mesh` with `mass`: APPGET with the file's `Lunit`
/// value, then APPSHO with its `rho`.
fn block(mesh: &Mesh, mass: &MassFile) -> String {
    let a = apparent_mass(mesh, mass.length_unit.value);
    mass.apparent_report(&a.mass, &a.inertia)
}

/// The block AVL's start-up printed in `<case>`'s log, if it read a mass
/// file: from " Apparent mass, inertia" to the Izz line.
fn avl_block(case: &str) -> Option<String> {
    let log = std::fs::read_to_string(outputs_dir().join(case).join("avl.log"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = log.find(" Apparent mass, inertia\n")?;
    let rest = &log[start..];
    let izz = rest.find("\n           Izz ").unwrap() + 1;
    let end = izz + rest[izz..].find('\n').unwrap() + 1;
    Some(rest[..end].to_string())
}

/// The numbers of a block's mass rows (`m`) and inertia rows (`I`).
fn numbers(block: &str) -> (Vec<f64>, Vec<f64>) {
    let (mut m, mut i) = (Vec::new(), Vec::new());
    for line in block.lines() {
        let Some((_, rest)) = line.split_once('|') else {
            continue;
        };
        let values = rest.split('|').next().unwrap();
        let v = values.split_whitespace().map(|t| t.parse::<f64>().unwrap());
        if line.trim_start().starts_with('m') {
            m.extend(v);
        } else {
            i.extend(v);
        }
    }
    (m, i)
}

/// `got` equals AVL's `want`: byte for byte with glibc, else up to the
/// round-off entries (see the module notes).
fn assert_block(got: &str, want: &str, what: &str) {
    match volar_testdata::exact_match_tol() {
        None => assert_eq!(got, want, "{what}"),
        Some(tol) => {
            let (gm, gi) = numbers(got);
            let (wm, wi) = numbers(want);
            for (g, w) in [(&gm, &wm), (&gi, &wi)] {
                assert_eq!(g.len(), w.len(), "{what}");
                let peak = w.iter().fold(0.0f64, |p, x| p.max(x.abs()));
                for (x, y) in g.iter().zip(w) {
                    let noise = x.abs() <= tol * peak && y.abs() <= tol * peak;
                    assert!(noise || x == y, "{what}: {x:e} vs AVL {y:e}\n{got}\n{want}");
                }
            }
            // Everything but the numbers is equal: the labels, the units
            // and the width of the fixed-width number fields.
            let shape = |b: &str| {
                b.lines()
                    .map(|l| match l.split_once('|') {
                        Some((head, rest)) => {
                            let (values, tail) = rest.split_once('|').unwrap();
                            format!("{head}|{}|{tail}", values.len())
                        }
                        None => l.to_string(),
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(shape(got), shape(want), "{what}");
        }
    }
}

#[test]
fn apparent_block_matches_avl_for_every_sample() {
    let mut checked = Vec::new();
    for case in sample_cases() {
        let Some(want) = avl_block(&case) else {
            continue;
        };
        let mesh = mesh_of(&runs_dir(), &format!("{case}.avl"));
        let mass = read_mass_file(&runs_dir().join(format!("{case}.mass"))).unwrap();
        assert_block(&block(&mesh, &mass), &want, &case);
        checked.push(case);
    }
    assert_eq!(
        checked,
        [
            "allegro", "b737", "bd", "bd2", "bdc", "plane", "supergee", "supra", "supra0", "suprad"
        ]
    );
}

#[test]
fn apparent_block_matches_avl_with_long_unit_names() {
    let data = workspace_root().join("tests/data");
    let geometries = [
        (data.join("avl-quirks/latin1-mass"), "c02_ascii"),
        (runs_dir(), "vanilla"),
    ];
    let mut checked = 0;
    for (dir, geo) in &geometries {
        let mesh = mesh_of(dir, &format!("{geo}.avl"));
        for m in ["n33_inertia_33_bytes", "n36_long_mass_unit"] {
            let mass =
                read_mass_file(&data.join(format!("avl-quirks/mass-units/{m}.mass"))).unwrap();
            let want = std::fs::read_to_string(data.join(format!("appsho/{geo}-{m}.txt")))
                .unwrap()
                .replace("\r\n", "\n");
            assert_eq!(want.lines().count(), 9, "{geo}-{m}");
            assert_block(&block(&mesh, &mass), &want, &format!("{geo}-{m}"));
            checked += 1;
        }
    }
    assert_eq!(checked, 4);
}

/// The printed numbers are the unit-density sums times the file's air
/// density: doubling `rho` prints what doubling the sums prints (both
/// exact in binary), and changes the block.
#[test]
fn apparent_block_scales_with_density() {
    let mesh = mesh_of(&runs_dir(), "plane.avl");
    let mut mass = read_mass_file(&runs_dir().join("plane.mass")).unwrap();
    let a = apparent_mass(&mesh, mass.length_unit.value);
    let one = mass.apparent_report(&a.mass, &a.inertia);
    let mut twice = a;
    for x in twice.mass.iter_mut().chain(&mut twice.inertia).flatten() {
        *x *= 2.0;
    }
    let sums_doubled = mass.apparent_report(&twice.mass, &twice.inertia);
    mass.density.value *= 2.0;
    assert_eq!(mass.apparent_report(&a.mass, &a.inertia), sums_doubled);
    assert_ne!(sums_doubled, one);
}
