//! T840: invariants of the apparent mass and inertia (`apparent_mass`,
//! AVL's APPGET) on random flat wings with a fin:
//!
//! - moving every strip by a vector d leaves `AMASS` unchanged, and
//!   `AINER` changes like a parallel-axis shift: the second difference
//!   `I(d) + I(-d) - 2 I(0)` is `2 D AMASS D^T`, with `D` the cross-product
//!   matrix of d (`d x n = D n`);
//! - scaling every length by k scales `AMASS` by k^3 and `AINER` by k^5.

// Index loops kept: they read like the matrix formulas they check.
#![allow(clippy::needless_range_loop)]

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::apparent::apparent_mass;
use volar_geom::mesh::Mesh;

type M3 = [[f64; 3]; 3];

/// A wing from (0, 0, 0) to (sweep, span, dihedral) with chords c1, c2,
/// and a vertical fin of chord cf and height h behind it, as `.avl` text.
fn mesh(span: f64, sweep: f64, dihedral: f64, c1: f64, c2: f64, cf: f64, h: f64) -> Mesh {
    let text = format!(
        "Random\n0.0\n0 0 0\n1.0 1.0 1.0\n0 0 0\n\
         SURFACE\nWing\n4 1.0 6 1.0\n\
         SECTION\n0 0 0 {c1} 0\nSECTION\n{sweep} {span} {dihedral} {c2} 0\n\
         SURFACE\nFin\n3 1.0 4 1.0\n\
         SECTION\n2.0 0 0 {cf} 0\nSECTION\n2.5 0 {h} {cf} 0\n"
    );
    let dir = std::env::temp_dir();
    let file = volar_geom::input::load_avl_bytes(text.as_bytes(), &dir).unwrap();
    Mesh::from_avl(&file, &dir, false).unwrap()
}

fn shifted(m: &Mesh, d: Vec3) -> Mesh {
    let mut m = m.clone();
    for s in &mut m.strips {
        s.le += d;
        s.le_left += d;
        s.le_right += d;
    }
    m
}

fn scaled(m: &Mesh, k: f64) -> Mesh {
    let mut m = m.clone();
    for s in &mut m.strips {
        s.le *= k;
        s.le_left *= k;
        s.le_right *= k;
        s.chord *= k;
        s.chord_left *= k;
        s.chord_right *= k;
        s.width *= k;
    }
    m
}

fn peak(t: &M3) -> f64 {
    t.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()))
}

fn close(a: &M3, b: &M3, tol: f64) -> bool {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(x, y)| (x - y).abs() <= tol)
}

fn geometry() -> impl Strategy<Value = Mesh> {
    (
        1.0f64..10.0,
        -2.0f64..4.0,
        -1.0f64..2.0,
        0.2f64..2.0,
        0.1f64..1.5,
        0.2f64..1.0,
        0.5f64..2.0,
    )
        .prop_map(|(span, sweep, dih, c1, c2, cf, h)| mesh(span, sweep, dih, c1, c2, cf, h))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn translation_is_a_parallel_axis_shift(
        m in geometry(),
        dx in -5.0f64..5.0, dy in -5.0f64..5.0, dz in -5.0f64..5.0,
    ) {
        let d = Vec3::new(dx, dy, dz);
        let a0 = apparent_mass(&m, 1.0);
        let ap = apparent_mass(&shifted(&m, d), 1.0);
        let am = apparent_mass(&shifted(&m, -d), 1.0);
        prop_assert!(close(&ap.mass, &a0.mass, 1e-12 * peak(&a0.mass)));
        // D n = d x n.
        let dm = [[0.0, -dz, dy], [dz, 0.0, -dx], [-dy, dx, 0.0]];
        let mut want = [[0.0; 3]; 3];
        for (k, row) in want.iter_mut().enumerate() {
            for (l, w) in row.iter_mut().enumerate() {
                let mut s = 0.0;
                for p in 0..3 {
                    for q in 0..3 {
                        s += dm[k][p] * a0.mass[p][q] * dm[l][q];
                    }
                }
                *w = 2.0 * s;
            }
        }
        let mut got = [[0.0; 3]; 3];
        for k in 0..3 {
            for l in 0..3 {
                got[k][l] = ap.inertia[k][l] + am.inertia[k][l] - 2.0 * a0.inertia[k][l];
            }
        }
        let tol = 1e-10 * (peak(&ap.inertia) + peak(&am.inertia));
        prop_assert!(close(&got, &want, tol), "{got:?} vs {want:?}");
        prop_assert!(peak(&want) > 1e3 * tol || d.length() < 0.5);
    }

    #[test]
    fn scaling_lengths_scales_mass_and_inertia(m in geometry(), k in 0.1f64..10.0) {
        let a = apparent_mass(&m, 1.0);
        let b = apparent_mass(&scaled(&m, k), 1.0);
        let (k3, k5) = (k.powi(3), k.powi(5));
        let scale = |t: &M3, f: f64| t.map(|r| r.map(|x| x * f));
        prop_assert!(close(&b.mass, &scale(&a.mass, k3), 1e-12 * peak(&b.mass)));
        prop_assert!(close(&b.inertia, &scale(&a.inertia, k5), 1e-12 * peak(&b.inertia)));
    }
}
