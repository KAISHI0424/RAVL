//! T658: move a case's solids by a shift, or put the `.mass` CG at the
//! origin.
//!
//! Every corner moves by exactly one rounding per coordinate, names and
//! order are kept, every sample stays watertight with the same counts and
//! the same volume and area to 1e-12; the CG of every sample `.mass` file
//! equals `MASGET`'s `XYZMASS0 / UNITL`; error texts are exact.

use std::path::Path;

use proptest::prelude::*;
use volar_geom::input::load_avl_bytes;
use volar_geom::solids::{CaseSolids, ScaleError, case_solids, mass_cg, mass_file_cg, solid_info};
use volar_geom::watertight::check;
use volar_io::mass::parse_mass;
use volar_io::run::mass::MassValues;
use volar_testdata::runs_dir;

fn solids_of(name: &str) -> Option<CaseSolids> {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let file = load_avl_bytes(&bytes, &dir).ok()?;
    let latin1 = volar_io::text::decode(&bytes).latin1;
    Some(case_solids(&file, &dir, latin1, 12).unwrap())
}

fn samples() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    names
}

/// `moved` is `c` with every corner shifted by `d` (one rounding each),
/// with the same names, kinds, triangle counts and skipped list.
fn assert_moved(c: &CaseSolids, moved: &CaseSolids, d: [f64; 3], what: &str) {
    assert_eq!(moved.skipped, c.skipped, "{what}");
    assert_eq!(moved.solids.len(), c.solids.len(), "{what}");
    for (a, b) in c.solids.iter().zip(&moved.solids) {
        assert_eq!(a.name, b.name, "{what}");
        assert_eq!(a.kind, b.kind, "{what}");
        assert_eq!(a.triangles.len(), b.triangles.len(), "{what} {}", a.name);
        for (ta, tb) in a.triangles.iter().zip(&b.triangles) {
            for (p, q) in ta.vertices.iter().zip(&tb.vertices) {
                for k in 0..3 {
                    assert_eq!(q[k].to_bits(), (p[k] + d[k]).to_bits(), "{what} {}", a.name);
                }
            }
        }
    }
}

/// Rounding bounds for the volume and area of `tris` (largest corner
/// size per triangle): the volume sums `a . (b x c) / 6`, each term
/// rounded to a few ulps of `|a| . (|b| x |c|)` (absolute values), so its
/// error is a few eps of the sum of those; far from the origin the terms
/// grow like the cube of the distance while the volume does not. The
/// area is shift-free except for the one rounding of every corner, which
/// moves a triangle's area by at most its perimeter times eps times the
/// corner size.
fn rounding_bounds(tris: &[volar_io::stl::Triangle]) -> (f64, f64) {
    let (mut v, mut a) = (0.0, 0.0);
    for t in tris {
        let [p, q, r] = t.vertices.map(|x| x.map(f64::abs));
        v += p[0] * (q[1] * r[2] + q[2] * r[1])
            + p[1] * (q[2] * r[0] + q[0] * r[2])
            + p[2] * (q[0] * r[1] + q[1] * r[0]);
        let [x, y, z] = t.vertices;
        let len = |m: [f64; 3], n: [f64; 3]| {
            ((m[0] - n[0]).powi(2) + (m[1] - n[1]).powi(2) + (m[2] - n[2]).powi(2)).sqrt()
        };
        let size = t
            .vertices
            .iter()
            .flat_map(|c| c.iter().map(|x| x.abs()))
            .fold(0.0, f64::max);
        a += (len(x, y) + len(y, z) + len(z, x)) * size;
    }
    (16.0 * f64::EPSILON * v / 6.0, 4.0 * f64::EPSILON * a)
}

/// Watertight with the same vertex, edge and triangle counts, and the same
/// volume and area to 1e-12 relative or, where larger, to the rounding
/// bounds of [`rounding_bounds`] (the larger of the two meshes').
fn assert_same_solids(c: &CaseSolids, moved: &CaseSolids, what: &str) {
    for (a, b) in c.solids.iter().zip(&moved.solids) {
        let wa = check(&a.triangles).unwrap();
        let wb = check(&b.triangles).unwrap_or_else(|e| panic!("{what} {}: {e}", a.name));
        assert_eq!(
            (wa.triangles, wa.vertices, wa.edges),
            (wb.triangles, wb.vertices, wb.edges),
            "{what} {}",
            a.name
        );
        let (ia, ib) = (solid_info(&a.triangles), solid_info(&b.triangles));
        let (va, aa) = rounding_bounds(&a.triangles);
        let (vb, ab) = rounding_bounds(&b.triangles);
        let tol_v = (1e-12 * ia.volume.abs()).max(va.max(vb));
        let tol_a = (1e-12 * ia.area).max(aa.max(ab));
        let dv = (ib.volume - ia.volume).abs();
        let da = (ib.area - ia.area).abs();
        assert!(
            dv <= tol_v,
            "{what} {}: volume off by {dv:e} > {tol_v:e}",
            a.name
        );
        assert!(
            da <= tol_a,
            "{what} {}: area off by {da:e} > {tol_a:e}",
            a.name
        );
    }
}

#[test]
fn every_sample_moves_by_dyadic_shifts() {
    let mut cases = 0;
    for name in samples() {
        let Some(c) = solids_of(&name) else {
            continue;
        };
        if c.solids.is_empty() {
            continue;
        }
        for d in [[0.5, -1.25, 3.0], [-64.0, 0.0, 0.125], [0.0, 0.0, 0.0]] {
            let moved = c.translated(d).unwrap();
            assert_moved(&c, &moved, d, &name);
            assert_same_solids(&c, &moved, &name);
        }
        // A zero shift is the identity, bit for bit.
        assert_eq!(c.translated([0.0; 3]).unwrap(), c, "{name}");
        cases += 1;
    }
    assert!(cases >= 20, "only {cases} sample cases have solids");
}

#[test]
fn every_sample_with_a_mass_file_moves_its_cg_to_the_origin() {
    let dir = runs_dir();
    let mut cases = 0;
    for name in samples() {
        let stem = name.trim_end_matches(".avl");
        let mass_path = dir.join(format!("{stem}.mass"));
        if !mass_path.exists() {
            continue;
        }
        let Some(c) = solids_of(&name) else {
            continue;
        };
        let cg = mass_file_cg(&mass_path).unwrap();
        let d = cg.map(|x| -x);
        let moved = c.translated(d).unwrap();
        assert_moved(&c, &moved, d, &name);
        assert_same_solids(&c, &moved, &name);
        cases += 1;
    }
    // allegro, b737, bd, plane, supra and their variants.
    assert!(cases >= 5, "only {cases} cases with a mass file");
}

#[test]
fn every_sample_mass_cg_is_masgets() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".mass"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 10, "{names:?}");
    for name in names {
        let path = dir.join(&name);
        let m = volar_io::mass::read_mass_file(&path).unwrap();
        let cg = mass_cg(&m, &name).unwrap();
        assert_eq!(mass_file_cg(&path).unwrap(), cg, "{name}");
        // MASGET's XYZMASS0 is this CG times UNITL; dividing it back is
        // within an ulp or two.
        let v = MassValues::from_file(Some(&m));
        for (k, (&c, &x)) in cg.iter().zip(&v.cg).enumerate() {
            let back = x / v.length_unit;
            assert!(
                (back - c).abs() <= 4.0 * f64::EPSILON * c.abs(),
                "{name} {k}: {back} vs {c}"
            );
        }
        // The CG lies inside the bounding box of the items that carry mass
        // (no sample mass is negative; supergee's nose weight is 0), to the
        // rounding of sum m x / sum m.
        assert!(m.items.iter().all(|i| i.mass >= 0.0), "{name}");
        let heavy: Vec<_> = m.items.iter().filter(|i| i.mass > 0.0).collect();
        for (k, &c) in cg.iter().enumerate() {
            let lo = heavy.iter().map(|i| i.xyz[k]).fold(f64::INFINITY, f64::min);
            let hi = heavy
                .iter()
                .map(|i| i.xyz[k])
                .fold(f64::NEG_INFINITY, f64::max);
            let slack = 4.0 * f64::EPSILON * lo.abs().max(hi.abs());
            assert!(lo - slack <= c && c <= hi + slack, "{name} {k}");
        }
    }
}

#[test]
fn mass_cg_by_hand() {
    let text = "Lunit = 0.0254 m\nMunit = 1 kg\nTunit = 1 s\n\
                1 0 0 0\n3 4 8 -2\n";
    // x: 12/4 = 3, y: 24/4 = 6, z: -6/4 = -1.5; the unit plays no part.
    assert_eq!(
        mass_cg(&parse_mass(text), "x.mass").unwrap(),
        [3.0, 6.0, -1.5]
    );
    // `*` lines scale the values the CG is taken from.
    let text = "Lunit = 1 m\n* 2 1 1 1\n1 1 0 0\n1 3 0 0\n";
    assert_eq!(
        mass_cg(&parse_mass(text), "x.mass").unwrap(),
        [2.0, 0.0, 0.0]
    );
}

#[test]
fn zero_mass_is_refused() {
    for text in ["Lunit = 1 m\n", "Lunit = 1 m\n1 1 0 0\n-1 2 0 0\n"] {
        let e = mass_cg(&parse_mass(text), "x.mass").unwrap_err();
        assert_eq!(
            e,
            ScaleError::ZeroMass {
                path: "x.mass".to_string()
            }
        );
        assert_eq!(
            e.to_string(),
            "x.mass: the masses add up to zero, so there is no CG"
        );
    }
}

#[test]
fn a_missing_mass_file() {
    let path = runs_dir().join("no-such-file.mass");
    let os = std::fs::read(&path).unwrap_err().to_string();
    let e = mass_file_cg(&path).unwrap_err();
    assert_eq!(
        e.to_string(),
        format!("cannot read the mass file {}: {os}", path.display())
    );
    let e = mass_file_cg(Path::new(&runs_dir())).unwrap_err();
    assert!(matches!(e, ScaleError::MassUnreadable { .. }), "{e:?}");
}

#[test]
fn bad_shifts_are_refused() {
    let c = solids_of("bd.avl").unwrap();
    for (d, text) in [
        ([f64::NAN, 0.0, 0.0], "NaN 0 0"),
        ([0.0, f64::INFINITY, 0.0], "0 inf 0"),
        ([1.5, 0.0, f64::NEG_INFINITY], "1.5 0 -inf"),
    ] {
        let e = c.translated(d).unwrap_err();
        assert!(matches!(e, ScaleError::BadShift(_)));
        assert_eq!(
            e.to_string(),
            format!("the shift must be three finite numbers, not {text}")
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Random shifts up to 100 lengths: one rounding per coordinate, the
    /// same watertight solids, volume and area to 1e-12.
    #[test]
    fn random_shifts(dx in -100.0..100.0f64, dy in -100.0..100.0f64, dz in -100.0..100.0f64) {
        thread_local! {
            static C: CaseSolids = solids_of("b737.avl").unwrap();
        }
        C.with(|c| {
            let d = [dx, dy, dz];
            let moved = c.translated(d).unwrap();
            assert_moved(c, &moved, d, "b737");
            assert_same_solids(c, &moved, "b737");
        });
    }
}
