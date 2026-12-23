//! T499: the dihedral wing's induced normal force (T496-T498) from two
//! straight lifting lines in a V. AR 6 rectangle (span 2, chord 1/3,
//! 32 equal strips per side, `YDUPLICATE`) at α = 0.1 with 10° and 30°
//! dihedral. The test takes AVL's circulation (solver chain as in T496),
//! computes the streamwise velocity each half's bound legs induce on the
//! other half's bound-leg midpoints with the plain Biot-Savart law, and
//! sums the Kutta-Joukowski body-z force `2Γ (u x̂ × l)_z / Sref`.
//!
//! Findings:
//! - The other half's bound legs give AVL's whole u force: the plain
//!   Biot-Savart sum matches it to 5.7e-9 (AVL's truncated 1/(4π), T401)
//!   for nc 1 to 8 and both dihedrals. The same half's legs (coplanar)
//!   and all trailing legs (along x) add nothing.
//! - The force depends strongly on the chordwise lattice, because the
//!   two halves' bound legs meet at the root where the induced u is
//!   largest: k / Γ (k = Fz_u / CL_ff², Γ the dihedral in radians) is
//!   0.0926, 0.0665, 0.0549, 0.0511 for nc 1, 2, 4, 8 at 10° (0.0942 to
//!   0.0514 at 30°). Each doubling removes less than half of the previous
//!   change (0.45, then 0.33), so it converges (to 0.0501, T2000, not
//!   the 0.049 these ratios suggest). T498's 0.055 is the nc 4 value. With one chordwise vortex the "lifting
//!   line" overstates it by about 90%.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{
    Flow, OperatingPoint, core_size, gamsum, image_planes, normalwash_aic, solve, unit_solutions,
    velocity_matrices, velsum, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ALPHA: f64 = 0.1;

fn dihedral(deg: f64, nc: u32) -> String {
    let c = 1.0 / 3.0;
    format!(
        "W\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
         {nc} 1.0 32 0.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {c} 0.0\n\
         SECTION\n0.0 1.0 {} {c} 0.0\n",
        2.0 * c,
        deg.to_radians().tan()
    )
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// Velocity at `p` of a unit-strength straight vortex from `a` to `b`.
fn segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let (r0, r1, r2) = (sub(b, a), sub(p, a), sub(p, b));
    let c = cross(r1, r2);
    let c2 = dot(c, c);
    let k = dot(
        r0,
        Vec3::new(
            r1.x / dot(r1, r1).sqrt() - r2.x / dot(r2, r2).sqrt(),
            r1.y / dot(r1, r1).sqrt() - r2.y / dot(r2, r2).sqrt(),
            r1.z / dot(r1, r1).sqrt() - r2.z / dot(r2, r2).sqrt(),
        ),
    ) / (4.0 * PI * c2);
    Vec3::new(c.x * k, c.y * k, c.z * k)
}

/// `(AVL's Fz_u, Fz from the other half's bound legs, AVL's u-part from
/// the same half, CL_ff)`.
fn forces(deg: f64, nc: u32) -> (f64, f64, f64, f64) {
    let f = parse_avl(&dihedral(deg, nc)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let r = f.header.xyz_ref;
    let op = OperatingPoint {
        alpha: ALPHA,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: r,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let flow = Flow {
        vinf: vinfab(ALPHA, 0.0).v,
        wrot: Vec3::ZERO,
    };
    let planes = image_planes(&f.header);
    let core = core_size(&f.header);
    let aic = normalwash_aic(&mesh, 1.0, &planes, &core);
    let g0 = unit_solutions(&mesh, &aic, r, None).unwrap();
    let circ = gamsum(&g0, &[], &[], &[], &[], &flow);
    let vel = velsum(
        &velocity_matrices(&mesh, 1.0, &planes, &core),
        &circ,
        None,
        &flow,
    );
    let k = 2.0 / f.header.sref_used();
    let v = &mesh.vortices;
    let (mut avl, mut other) = (0.0, 0.0);
    for (i, vi) in v.iter().enumerate() {
        let l = sub(vi.right, vi.left);
        let u_avl = vel.horseshoes.bound[i].x;
        let mut u = 0.0;
        for (j, vj) in v.iter().enumerate() {
            if (vj.center.y > 0.0) != (vi.center.y > 0.0) {
                u += circ.gam[j] * segment(vi.center, vj.left, vj.right).x;
            }
        }
        // (u x̂ × l)_z = u l_y.
        avl += k * circ.gam[i] * u_avl * l.y;
        other += k * circ.gam[i] * u * l.y;
    }
    (avl, other, avl - other, s.far_field.value.cl)
}

#[test]
fn other_half_bound_legs_give_the_whole_streamwise_force() {
    for deg in [10.0, 30.0] {
        for nc in [1, 2, 4, 8] {
            let (avl, other, same, _) = forces(deg, nc);
            let rel = other / avl - 1.0;
            println!("dihedral {deg} nc {nc}: Fz_u {avl:.6e}, other half {rel:.3e}");
            assert!(avl > 0.0 && rel.abs() < 1e-8, "{deg} nc {nc}: {rel}");
            assert!(same.abs() < 1e-8 * avl, "{deg} nc {nc}: {same}");
        }
    }
}

#[test]
fn chordwise_lattice_changes_the_force_and_converges() {
    for (deg, first) in [(10.0f64, [0.092, 0.093]), (30.0, [0.094, 0.095])] {
        let k: Vec<f64> = [1, 2, 4, 8]
            .iter()
            .map(|&nc| {
                let (avl, _, _, clff) = forces(deg, nc);
                avl / (clff * clff) / deg.to_radians()
            })
            .collect();
        println!("dihedral {deg}: k / angle for nc 1, 2, 4, 8: {k:?}");
        assert!((first[0]..first[1]).contains(&k[0]), "{deg}: {k:?}");
        let d: Vec<f64> = k.windows(2).map(|w| w[0] - w[1]).collect();
        assert!(d.iter().all(|&x| x > 0.0), "{deg}: {k:?}");
        for w in d.windows(2) {
            assert!(w[1] / w[0] < 0.5, "{deg}: {d:?}");
        }
        assert!((0.050..0.052).contains(&k[3]), "{deg}: {k:?}");
    }
}
