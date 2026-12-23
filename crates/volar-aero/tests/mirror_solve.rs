//! T344: mirror check of the whole solve. A wing given once with
//! `YDUPLICATE 0` and the same wing written as two surfaces (the left one
//! with its sections in reverse order and y negated, both in one
//! `COMPONENT`, so the vortex cores are the same) give the same lattice and
//! the same solution.
//!
//! The image surface lists its strips root to tip (SDUPL keeps the parent's
//! order), while a left surface written out runs tip to root, so vortex `k`
//! of the image strip `s` is vortex `k` of strip `ns - 1 - s` of the written
//! left surface. Under that mapping, on three generated wings without
//! incidence (rectangular; swept and tapered with a flap; cranked with
//! dihedral and a flap) whose coordinates are dyadic and whose strips sit at
//! k/n of each section interval (so interpolating from either end rounds
//! the same):
//!
//! - every vortex's geometry, normals and flap-deflection normals, every AIC
//!   entry, every unit right-hand side and every velocity-matrix entry are
//!   equal bit for bit (on every system: no libm call in them differs
//!   between the two files);
//! - the unit solutions, the flap unit solutions, `GAMSUM` and `VELSUM` at
//!   an asymmetric state (alpha 5 deg, beta -2 deg, WROT (0.12, -0.05,
//!   0.03), flap 3) agree to [`SOLVE_TOL`] of each array's largest value
//!   (seen on Linux: 4.1e-15). They cannot be bit for bit: the two matrices
//!   are the same up to a symmetric permutation, and partial-pivoting LU
//!   rounds differently on permuted rows.
//!
//! A fourth, twisted wing (incidence 2 deg at the root, -1 deg at the tip)
//! shows why the exact wings have no incidence: AVL interpolates the strip
//! incidence in radians, which rounds differently from either end, so its
//! normals differ in the last bit (checked to 4.5e-16, and that some do
//! differ). Its positions and velocity matrices are still bit for bit and
//! its solves agree to [`SOLVE_TOL`].

use volar_aero::{
    Circulation, CoreSize, Flow, ImagePlanes, UNITS, control_unit_solutions, core_size, gamsum,
    image_planes, normalwash_aic, unit_rhs, unit_solutions, velocity_matrices, velsum, vinfab,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;

/// The tolerance of the solved quantities, relative to each array's
/// largest absolute value (the largest difference seen on Linux is
/// printed by the test).
const SOLVE_TOL: f64 = 1e-13;

/// One section: x, y, z of the leading edge, chord, incidence (deg).
type Sec = (f64, f64, f64, f64, f64);

struct Wing {
    name: &'static str,
    nchord: u32,
    /// Strips per section interval (on the SECTION lines, equal spacing,
    /// so each interval's strips sit at k / n of it, whatever its length).
    nspan: Vec<u32>,
    sections: Vec<Sec>,
    /// `CONTROL flap 1.0 <xhinge> 0 0 0 1` on every section.
    flap: Option<f64>,
    /// No incidence: the lattice and matrices are equal bit for bit. With
    /// incidence they are not: AVL's strip incidence is interpolated from
    /// the sections' incidences in radians (degrees times pi/180, never
    /// dyadic), which rounds differently from either end, so the normals
    /// differ in the last bit.
    exact: bool,
}

fn wings() -> Vec<Wing> {
    vec![
        Wing {
            name: "rectangular",
            nchord: 4,
            nspan: vec![4],
            sections: vec![(0.0, 0.0, 0.0, 1.0, 0.0), (0.0, 2.0, 0.0, 1.0, 0.0)],
            flap: None,
            exact: true,
        },
        Wing {
            name: "swept-tapered",
            nchord: 6,
            nspan: vec![8],
            sections: vec![(0.0, 0.0, 0.0, 1.0, 0.0), (0.5, 2.0, 0.0, 0.5, 0.0)],
            flap: Some(0.75),
            exact: true,
        },
        Wing {
            name: "cranked-dihedral",
            nchord: 5,
            nspan: vec![8, 8],
            sections: vec![
                (0.0, 0.0, 0.0, 1.25, 0.0),
                (0.25, 1.0, 0.75, 1.0, 0.0),
                (0.75, 2.0, 0.75, 0.5, 0.0),
            ],
            flap: Some(0.625),
            exact: true,
        },
        Wing {
            name: "twisted",
            nchord: 6,
            nspan: vec![8],
            sections: vec![(0.0, 0.0, 0.0, 1.0, 2.0), (0.5, 2.0, 0.0, 0.5, -1.0)],
            flap: Some(0.75),
            exact: false,
        },
    ]
}

fn surface(name: &str, w: &Wing, sections: &[Sec], nspan: &[u32], ydup: bool) -> String {
    let mut s = format!("SURFACE\n{name}\n{} 1.0\nCOMPONENT\n1\n", w.nchord);
    if ydup {
        s += "YDUPLICATE\n0.0\n";
    }
    for (k, &(x, y, z, c, a)) in sections.iter().enumerate() {
        s += &format!("SECTION\n{x:e} {y:e} {z:e} {c:e} {a:e}");
        // The last section starts no interval; AVL ignores its Nspan.
        let n = nspan.get(k).copied().unwrap_or(1);
        s += &format!(" {n} 0.0\n");
        if let Some(h) = w.flap {
            s += &format!("CONTROL\nflap 1.0 {h:e} 0.0 0.0 0.0 1.0\n");
        }
    }
    s
}

fn header() -> &'static str {
    "Mirror check\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0.25 0.0 0.0\n"
}

fn files(w: &Wing) -> (String, String) {
    let ydup = format!(
        "{}{}",
        header(),
        surface("Wing", w, &w.sections, &w.nspan, true)
    );
    let left: Vec<Sec> = w
        .sections
        .iter()
        .rev()
        .map(|&(x, y, z, c, a)| (x, -y, z, c, a))
        .collect();
    let left_nspan: Vec<u32> = w.nspan.iter().rev().copied().collect();
    let two = format!(
        "{}{}{}",
        header(),
        surface("Wing", w, &w.sections, &w.nspan, false),
        surface("Wing left", w, &left, &left_nspan, false)
    );
    (ydup, two)
}

struct Solved {
    mesh: Mesh,
    planes: ImagePlanes,
    core: CoreSize,
}

fn build(text: &str) -> Solved {
    let dir = std::env::temp_dir();
    let file = load_avl_bytes(text.as_bytes(), &dir).unwrap_or_else(|e| panic!("{e}\n{text}"));
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    Solved {
        mesh,
        planes: image_planes(&file.header),
        core: core_size(&file.header),
    }
}

/// `map[i]`: the two-surface vortex that is the YDUPLICATE file's vortex i.
fn mapping(mesh: &Mesh, ns: usize, nc: usize) -> Vec<usize> {
    let half = ns * nc;
    assert_eq!(mesh.vortices.len(), 2 * half);
    (0..2 * half)
        .map(|i| {
            if i < half {
                i
            } else {
                let (s, k) = ((i - half) / nc, (i - half) % nc);
                half + (ns - 1 - s) * nc + k
            }
        })
        .collect()
}

fn same_v(what: &str, a: Vec3, b: Vec3) {
    assert!(
        a.x.to_bits() == b.x.to_bits()
            && a.y.to_bits() == b.y.to_bits()
            && a.z.to_bits() == b.z.to_bits(),
        "{what}: {a:?} vs {b:?}"
    );
}

/// Largest |a[i] - b[map[i]]| over the largest |a|; asserts it is within
/// SOLVE_TOL and returns it (an all-zero `a` needs an all-zero `b`).
fn close(what: &str, a: &[f64], b: &[f64], map: &[usize]) -> f64 {
    let peak = a.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    if peak == 0.0 {
        // A flat, untwisted wing has no circulation for unit u: both zero.
        assert!(map.iter().all(|&j| b[j] == 0.0), "{what}: zero vs not");
        return 0.0;
    }
    let worst = a
        .iter()
        .zip(map)
        .fold(0.0f64, |m, (x, &j)| m.max((x - b[j]).abs()))
        / peak;
    assert!(worst <= SOLVE_TOL, "{what}: {worst:e}");
    worst
}

fn close_v(what: &str, a: &[Vec3], b: &[Vec3], map: &[usize]) -> f64 {
    let flat =
        |v: &[Vec3], k: usize| -> Vec<f64> { v.iter().map(|p| [p.x, p.y, p.z][k]).collect() };
    (0..3)
        .map(|k| close(&format!("{what}[{k}]"), &flat(a, k), &flat(b, k), map))
        .fold(0.0, f64::max)
}

#[test]
fn ydup_and_two_surfaces_solve_alike() {
    let mut worst: f64 = 0.0;
    let mut checked = 0;
    let mut exact_wings = 0;
    let mut ulp_normals = 0;
    for w in wings() {
        let (ydup_text, two_text) = files(&w);
        let a = build(&ydup_text);
        let b = build(&two_text);
        let ns = w.nspan.iter().sum::<u32>() as usize;
        let nc = w.nchord as usize;
        let map = mapping(&b.mesh, ns, nc);
        let name = w.name;

        // The lattice.
        assert_eq!(a.mesh.n_controls, usize::from(w.flap.is_some()), "{name}");
        assert_eq!(b.mesh.n_controls, a.mesh.n_controls, "{name}");
        for (i, v) in a.mesh.vortices.iter().enumerate() {
            let u = &b.mesh.vortices[map[i]];
            let what = format!("{name}: vortex {}", i + 1);
            same_v(&format!("{what} left"), v.left, u.left);
            same_v(&format!("{what} right"), v.right, u.right);
            same_v(&format!("{what} center"), v.center, u.center);
            same_v(
                &format!("{what} control point"),
                v.control_point,
                u.control_point,
            );
            assert_eq!(v.strip_chord.to_bits(), u.strip_chord.to_bits(), "{what}");
            assert_eq!(v.component, u.component, "{what}");
            let mut normals = vec![
                ("normal", v.normal_control, u.normal_control),
                ("normal_v", v.normal_vortex, u.normal_vortex),
            ];
            assert_eq!(v.normal_control_d.len(), a.mesh.n_controls, "{what}");
            assert_eq!(u.normal_control_d.len(), a.mesh.n_controls, "{what}");
            for (p, q) in v.normal_control_d.iter().zip(&u.normal_control_d) {
                normals.push(("normal_d", *p, *q));
            }
            for (label, p, q) in normals {
                if w.exact {
                    same_v(&format!("{what} {label}"), p, q);
                } else {
                    // Unit vectors: within 2 ulps of 1.
                    let d = (p - q).abs().max_element();
                    assert!(d <= 4.5e-16, "{what} {label}: {d:e}");
                    ulp_normals += usize::from(p != q);
                }
            }
        }

        // The matrices and right-hand sides.
        let aic_a = normalwash_aic(&a.mesh, 1.0, &a.planes, &a.core);
        let aic_b = normalwash_aic(&b.mesh, 1.0, &b.planes, &b.core);
        let n = aic_a.n;
        let xyz = [0.25, 0.0, 0.0];
        let (vm_a, vm_b) = (
            velocity_matrices(&a.mesh, 1.0, &a.planes, &a.core),
            velocity_matrices(&b.mesh, 1.0, &b.planes, &b.core),
        );
        // The velocity matrices depend on positions only: bit for bit on
        // every wing.
        for i in 0..n {
            for j in 0..n {
                let what = format!("{name}: W({},{})", i + 1, j + 1);
                same_v(
                    &what,
                    vm_a.at_control[i * n + j],
                    vm_b.at_control[map[i] * n + map[j]],
                );
                same_v(
                    &what,
                    vm_a.at_bound[i * n + j],
                    vm_b.at_bound[map[i] * n + map[j]],
                );
            }
        }
        checked += n * n;
        if w.exact {
            for i in 0..n {
                for j in 0..n {
                    let (x, y) = (aic_a.row(i)[j], aic_b.row(map[i])[map[j]]);
                    assert_eq!(x.to_bits(), y.to_bits(), "{name}: AIC({},{})", i + 1, j + 1);
                }
            }
            let (rhs_a, rhs_b) = (
                unit_rhs(&a.mesh, &aic_a.lvnc, xyz, None),
                unit_rhs(&b.mesh, &aic_b.lvnc, xyz, None),
            );
            for u in 0..UNITS {
                for i in 0..n {
                    assert_eq!(
                        rhs_a[u][i].to_bits(),
                        rhs_b[u][map[i]].to_bits(),
                        "{name}: rhs unit {u} row {}",
                        i + 1
                    );
                }
            }
            exact_wings += 1;
        }

        // The solves.
        let gu_a = unit_solutions(&a.mesh, &aic_a, xyz, None).unwrap();
        let gu_b = unit_solutions(&b.mesh, &aic_b, xyz, None).unwrap();
        for u in 0..UNITS {
            worst = worst.max(close(
                &format!("{name}: GAM_U unit {u}"),
                &gu_a[u],
                &gu_b[u],
                &map,
            ));
        }
        let gd_a = control_unit_solutions(&a.mesh, &aic_a, xyz, None).unwrap();
        let gd_b = control_unit_solutions(&b.mesh, &aic_b, xyz, None).unwrap();
        for (c, (da, db)) in gd_a.iter().zip(&gd_b).enumerate() {
            for u in 0..UNITS {
                worst = worst.max(close(
                    &format!("{name}: GAM_U_D {c} unit {u}"),
                    &da[u],
                    &db[u],
                    &map,
                ));
            }
        }
        let deg = std::f64::consts::PI / 180.0;
        let fs = vinfab(5.0 * deg, -2.0 * deg);
        let flow = Flow {
            vinf: fs.v,
            wrot: Vec3::new(0.12, -0.05, 0.03),
        };
        let delcon = vec![3.0; gd_a.len()];
        let ca: Circulation = gamsum(&gu_a, &gd_a, &[], &delcon, &[], &flow);
        let cb: Circulation = gamsum(&gu_b, &gd_b, &[], &delcon, &[], &flow);
        worst = worst.max(close(&format!("{name}: GAM"), &ca.gam, &cb.gam, &map));
        let va = velsum(&vm_a, &ca, None, &flow);
        let vb = velsum(&vm_b, &cb, None, &flow);
        worst = worst.max(close_v(
            &format!("{name}: WC"),
            &va.total.control,
            &vb.total.control,
            &map,
        ));
        worst = worst.max(close_v(
            &format!("{name}: WV"),
            &va.total.bound,
            &vb.total.bound,
            &map,
        ));
    }
    eprintln!("largest solved difference: {worst:e}");
    assert_eq!(checked, 32 * 32 + 96 * 96 + 160 * 160 + 96 * 96);
    assert_eq!(exact_wings, 3);
    // The twisted wing's normals do differ somewhere (else it would be a
    // fourth exact wing and the doc above would be wrong).
    assert!(ulp_normals > 0);
}

#[test]
fn the_mapping_is_needed() {
    // Without reordering the written left surface, the lattices differ.
    let w = &wings()[1];
    let (ydup_text, two_text) = files(w);
    let (a, b) = (build(&ydup_text), build(&two_text));
    let half = a.mesh.vortices.len() / 2;
    let differ = (half..2 * half)
        .filter(|&i| a.mesh.vortices[i].control_point != b.mesh.vortices[i].control_point)
        .count();
    assert!(differ > half / 2, "{differ}");
}
