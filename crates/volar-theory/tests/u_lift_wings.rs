//! T497: the streamwise-induced lift of T496 on more wings at α = 0.1:
//! AR 6 rectangles (chord 1/3) with 30° and 45° dihedral, and T470's 30°
//! swept wing (chord 0.35) with 0° and 10° dihedral; 32 equal strips per
//! side, 4 chordwise vortices, `YDUPLICATE`.
//!
//! Findings:
//! - On every wing the free-stream part of the near-field force has the
//!   Trefftz CL as its lift and no drag (1e-15), so the near field minus
//!   the Trefftz CL is the induced force alone: with body-axis induced
//!   force (Fx, Fz), `CL + CD tan α − CL_ff = Fz / cos α` to 1e-15.
//! - Dihedral rectangles: Fz comes from u alone (T496), 1.1% of CL at
//!   30°, 1.5% at 45°.
//! - The planar swept wing: no u and no Fz (u and v, w forces stay in
//!   body x), extra lift zero.
//! - Swept with 10° dihedral: T496's u-only identity no longer holds.
//!   The bound legs now have an x component, so the sidewash v gives a
//!   body-z force `−v lx` too: Fz_u = 1.09e-3, Fz_vw = −3.3e-4, and their
//!   sum over cos α is the extra lift (7.6e-4, 0.20% of CL).

use std::path::Path;

use volar_aero::{
    Flow, OperatingPoint, core_size, gamsum, image_planes, normalwash_aic, solve, unit_solutions,
    velocity_matrices, velsum, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ALPHA: f64 = 0.1;

/// Root at the origin, tip leading edge at `(xt, 1, zt)`, chord `c`.
fn wing(xt: f64, zt: f64, c: f64) -> String {
    format!(
        "W\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
         4 1.0 32 0.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {c} 0.0\n\
         SECTION\n{xt} 1.0 {zt} {c} 0.0\n",
        2.0 * c
    )
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// Body-axis force coefficients of one velocity part, summed.
#[derive(Default)]
struct Split {
    /// All velocity: free stream plus induced.
    total: Vec3,
    /// Free stream alone.
    free: Vec3,
    /// Induced v and w.
    vw: Vec3,
    /// Induced u.
    u: Vec3,
}

/// AVL's `(CL, CD, CL_ff, CD_ff)` and the force split of `text`.
fn split(text: &str) -> ([f64; 4], Split) {
    let f = parse_avl(text).unwrap();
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
    let mut out = Split::default();
    let add = |acc: &mut Vec3, g: f64, v: Vec3, l: Vec3| {
        let c = cross(v, l);
        *acc = Vec3::new(
            acc.x + k * g * c.x,
            acc.y + k * g * c.y,
            acc.z + k * g * c.z,
        );
    };
    for (i, v) in mesh.vortices.iter().enumerate() {
        let l = Vec3::new(
            v.right.x - v.left.x,
            v.right.y - v.left.y,
            v.right.z - v.left.z,
        );
        let (w, g, vi) = (vel.horseshoes.bound[i], circ.gam[i], flow.vinf);
        add(
            &mut out.total,
            g,
            Vec3::new(vi.x + w.x, vi.y + w.y, vi.z + w.z),
            l,
        );
        add(&mut out.free, g, vi, l);
        add(&mut out.vw, g, Vec3::new(0.0, w.y, w.z), l);
        add(&mut out.u, g, Vec3::new(w.x, 0.0, 0.0), l);
    }
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    ([t.cl, t.cd, ff.cl, ff.cd], out)
}

/// Lift and drag (stability axes) of a body-axis force.
fn lift_drag(f: Vec3) -> (f64, f64) {
    let (sa, ca) = ALPHA.sin_cos();
    (f.z * ca - f.x * sa, f.x * ca + f.z * sa)
}

/// `(name, text, Fz_u / CL range, Fz_vw / CL range)`.
type Case = (&'static str, String, [f64; 2], [f64; 2]);

fn cases() -> Vec<Case> {
    let tan = |deg: f64| deg.to_radians().tan();
    vec![
        (
            "dihedral 30",
            wing(0.0, tan(30.0), 1.0 / 3.0),
            [0.0110, 0.0118],
            [0.0, 0.0],
        ),
        (
            "dihedral 45",
            wing(0.0, 1.0, 1.0 / 3.0),
            [0.0150, 0.0158],
            [0.0, 0.0],
        ),
        ("swept", wing(0.5774, 0.0, 0.35), [0.0, 0.0], [0.0, 0.0]),
        (
            "swept, dihedral 10",
            wing(0.5774, tan(10.0), 0.35),
            [0.0027, 0.0030],
            [-0.0010, -0.0007],
        ),
    ]
}

#[test]
fn near_field_minus_trefftz_is_the_induced_normal_force() {
    for (name, text, u_share, vw_share) in cases() {
        let ([cl, cd, clff, _], s) = split(&text);
        let (l, d) = lift_drag(s.total);
        assert!((l - cl).abs() < 1e-14 && (d - cd).abs() < 1e-15, "{name}");
        let (lf, df) = lift_drag(s.free);
        assert!((lf - clff).abs() < 1e-14 && df.abs() < 1e-15, "{name}");
        let extra = cl + cd * ALPHA.tan() - clff;
        let fz = s.u.z + s.vw.z;
        println!(
            "{name}: extra lift {extra:.4e} ({:.3}% of CL), Fz_u {:.4e}, Fz_vw {:.4e}",
            100.0 * extra / cl,
            s.u.z,
            s.vw.z
        );
        assert!(
            (extra - fz / ALPHA.cos()).abs() < 1e-15,
            "{name}: {extra} vs {fz}"
        );
        for (v, [lo, hi]) in [(s.u.z / cl, u_share), (s.vw.z / cl, vw_share)] {
            if lo == hi {
                assert!(v.abs() < 1e-15, "{name}: {v}");
            } else {
                assert!((lo..hi).contains(&v), "{name}: {v}");
            }
        }
    }
}
