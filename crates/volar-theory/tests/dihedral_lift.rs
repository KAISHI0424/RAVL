//! T496: where the dihedral wing's extra near-field lift (T495) comes
//! from. AR 6 rectangle (span 2, chord 1/3, 32 equal strips per side,
//! 4 chordwise vortices, `YDUPLICATE`) with 0°, 5°, 10°, 20° dihedral at
//! α = 0.1, β = 0. The test runs AVL's solver chain itself (AIC, unit
//! solutions, GAMSUM, VELSUM) and splits each bound leg's
//! Kutta-Joukowski force `2Γ (V × l) / Sref` by velocity component.
//!
//! Findings (every identity to round-off):
//! - The split rebuilds AVL's near-field CL to 1e-14.
//! - Free-stream part: its lift is AVL's Trefftz CL to 1e-15.
//! - Spanwise and normal induced velocity (v, w): a force along body x
//!   only, equal to the Trefftz CD (5.7e-9 at 0°, AVL's PI4INV; 5.7e-6 at
//!   20°). On this equally spaced rectangle the near field and the
//!   Trefftz plane agree on the induced drag.
//! - Streamwise induced velocity u: zero on the flat wing (a bound leg
//!   induces only normal velocity in its own plane); with dihedral the
//!   two halves' bound legs are not coplanar and u ≠ 0. `u x l` is a
//!   body-z force Fz_u (its x part is zero, its y parts cancel across the
//!   halves). This is the whole of T495's extra lift:
//!   `CL + CD tan α − CL_ff = Fz_u / cos α` to 1e-12, and the near-field
//!   drag is `Fx_vw cos α + Fz_u sin α` (Fx_vw the v, w force) to
//!   1e-17. Fz_u is 0.0096 to 0.0099 times sin Γ at α = 0.1 (8.6e-4,
//!   1.7e-3, 3.3e-3 for 5°, 10°, 20°).

use std::path::Path;

use volar_aero::{
    Flow, OperatingPoint, core_size, gamsum, image_planes, normalwash_aic, solve, unit_solutions,
    velocity_matrices, velsum, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ALPHA: f64 = 0.1;

fn dihedral(deg: f64) -> String {
    let c = 1.0 / 3.0;
    format!(
        "W\n0.0\n0 0 0.0\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n\
         4 1.0 32 0.0\nYDUPLICATE\n0.0\nSECTION\n0.0 0.0 0.0 {c} 0.0\n\
         SECTION\n0.0 1.0 {} {c} 0.0\n",
        2.0 * c,
        deg.to_radians().tan()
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

/// AVL's `(CL, CD, CL_ff, CD_ff)` and the force split at `deg` dihedral.
fn split(deg: f64) -> ([f64; 4], Split) {
    let f = parse_avl(&dihedral(deg)).unwrap();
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

const DIHEDRALS: [f64; 4] = [0.0, 5.0, 10.0, 20.0];

#[test]
fn split_rebuilds_avl_and_free_stream_lift_is_trefftz() {
    for deg in DIHEDRALS {
        let ([cl, cd, clff, _], s) = split(deg);
        let (l, d) = lift_drag(s.total);
        assert!((l - cl).abs() < 1e-14 && (d - cd).abs() < 1e-15, "{deg}");
        let (lf, df) = lift_drag(s.free);
        println!("dihedral {deg}: free-stream lift - CL_ff {:.2e}", lf - clff);
        assert!((lf - clff).abs() < 1e-14 && df.abs() < 1e-15, "{deg}");
    }
}

#[test]
fn spanwise_and_normal_induced_velocity_give_the_trefftz_drag() {
    for deg in DIHEDRALS {
        let ([_, _, _, cdff], s) = split(deg);
        let rel = s.vw.x / cdff - 1.0;
        println!("dihedral {deg}: v,w force along x vs CD_ff {rel:.3e}");
        assert!(rel.abs() < 1e-5, "{deg}: {rel}");
        assert!(s.vw.y.abs() < 1e-15 && s.vw.z.abs() < 1e-15, "{deg}");
    }
}

#[test]
fn streamwise_induced_velocity_is_the_extra_lift() {
    let mut fz = Vec::new();
    for deg in DIHEDRALS {
        let ([cl, cd, clff, _], s) = split(deg);
        let extra = cl + cd * ALPHA.tan() - clff;
        let want = s.u.z / ALPHA.cos();
        println!(
            "dihedral {deg}: extra lift {extra:.6e}, Fz_u / cos a {want:.6e}, Fz_u / sin {:.5}",
            s.u.z / deg.to_radians().sin()
        );
        assert!(s.u.x.abs() < 1e-15 && s.u.y.abs() < 1e-15, "{deg}");
        assert!(
            (extra - want).abs() < 1e-12 * cl,
            "{deg}: {extra} vs {want}"
        );
        let (sa, ca) = ALPHA.sin_cos();
        assert!((cd - (s.vw.x * ca + s.u.z * sa)).abs() < 1e-15, "{deg}");
        fz.push(s.u.z);
    }
    assert!(fz[0].abs() < 1e-15, "flat wing: {}", fz[0]);
    for (deg, f) in DIHEDRALS.iter().zip(&fz).skip(1) {
        let k = f / deg.to_radians().sin();
        assert!((0.0094..0.0100).contains(&k), "{deg}: {k}");
    }
}
