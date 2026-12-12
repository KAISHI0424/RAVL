//! T2013: what AVL's near-field option `LNFLD_WV` (off by default,
//! `avl.f`; toggled in the `O` menu, `aoper.f`) would add on bd and supra
//! at α = 5°: the Kutta-Joukowski force of the body velocity at the
//! wings' bound legs (WV − VV, T2008's split), with the circulation the
//! bodies already set through the normalwash.
//!
//! A naive "dynamic pressure" estimate says a local speed-up `u` raises
//! a section's lift by `2u` (once through the circulation, once through
//! the force). The test compares the u-driven lift change with that
//! estimate: the circulation part is the change of `2 Σ Γ l_y / Sref`
//! (the free-stream lift, equal to the Trefftz CL; T496) when only the
//! body's x velocity is kept at the control points, and the force part
//! is `2 Σ Γ u l_y cos α / Sref` from the bound-leg u.
//!
//! Findings:
//! - Turning `LNFLD_WV` on would add CL +9.1e-4 on bd (0.10%) and
//!   +4.1e-5 on supra, and CD +1.5e-4 (bd) and +3.0e-4 (supra): the
//!   body's flow at the bound legs tilts the wing force.
//! - The naive `2u` estimate fails: the body's u changes sign along the
//!   root chord (fast beside the widest part, slow near the narrowing
//!   tail), so its effect through the circulation is small and of the
//!   other sign (−8.7e-5 and −9.1e-5, under 7% of the bodies' whole
//!   effect on the wing lift), and the sum is 0.45 (bd) and −0.17
//!   (supra) times the estimate. A body acts on a wing mainly through
//!   the upwash and downwash it induces (T2012), not through a change of
//!   dynamic pressure.

use ravl_aero::{
    BodyVelocities, Flow, body_velocities, core_size, gamsum, image_planes, normalwash_aic,
    source_core, unit_solutions, velocity_matrices, velsum, vinfab,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;

/// 5° in radians.
const ALPHA: f64 = 0.087_266_462_599_716_48;

struct Split {
    /// Wings' CL (free-stream lift) with the bodies, the bodies' whole
    /// change of it, and the change from their x velocity alone.
    cl: f64,
    d_all: f64,
    d_u: f64,
    /// Stability-axis CL and CD of the bound-leg body velocity, and the
    /// u part of that CL.
    wv_cl: f64,
    wv_cd: f64,
    wv_u: f64,
    /// Naive `2u` estimate.
    naive: f64,
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

fn split(case: &str) -> Split {
    let path = ravl_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let r = f.header.xyz_ref;
    let planes = image_planes(&f.header);
    let core = core_size(&f.header);
    let aic = normalwash_aic(&mesh, 1.0, &planes, &core);
    let bv = body_velocities(
        &mesh,
        1.0,
        &planes,
        source_core(&f.header),
        Vec3::new(r[0], r[1], r[2]),
    );
    let flow = Flow {
        vinf: vinfab(ALPHA, 0.0).v,
        wrot: Vec3::ZERO,
    };
    let only_u = BodyVelocities {
        at_control: bv
            .at_control
            .iter()
            .map(|v| Vec3::new(v.x, 0.0, 0.0))
            .collect(),
        at_bound: bv.at_bound.clone(),
    };
    let circ = |b: Option<&[Vec3]>| {
        let g = unit_solutions(&mesh, &aic, r, b).unwrap();
        gamsum(&g, &[], &[], &[], &[], &flow)
    };
    let full = circ(Some(&bv.at_control));
    let g_u = circ(Some(&only_u.at_control)).gam;
    let g_0 = circ(None).gam;
    let vel = velsum(
        &velocity_matrices(&mesh, 1.0, &planes, &core),
        &full,
        Some(&bv),
        &flow,
    );
    let k = 2.0 / f.header.sref_used();
    let (sa, ca) = (ALPHA.sin(), ALPHA.cos());
    let mut s = Split {
        cl: 0.0,
        d_all: 0.0,
        d_u: 0.0,
        wv_cl: 0.0,
        wv_cd: 0.0,
        wv_u: 0.0,
        naive: 0.0,
    };
    for st in &mesh.strips {
        if !mesh.surfaces[st.surface]
            .name
            .to_lowercase()
            .contains("wing")
        {
            continue;
        }
        for i in st.first_vortex..st.first_vortex + st.n_vortices {
            let v = &mesh.vortices[i];
            let l = Vec3::new(
                v.right.x - v.left.x,
                v.right.y - v.left.y,
                v.right.z - v.left.z,
            );
            let g = full.gam[i];
            let b = vel.total.bound[i] - vel.horseshoes.bound[i];
            let fb = cross(b, l);
            s.cl += k * g * l.y;
            s.d_all += k * (g - g_0[i]) * l.y;
            s.d_u += k * (g_u[i] - g_0[i]) * l.y;
            s.wv_cl += k * g * (fb.z * ca - fb.x * sa);
            s.wv_cd += k * g * (fb.x * ca + fb.z * sa);
            s.wv_u += k * g * b.x * l.y * ca;
            s.naive += 2.0 * b.x * k * g * l.y;
        }
    }
    s
}

fn check(case: &str, wv_cl: [f64; 2], wv_cd: [f64; 2], ratio: [f64; 2]) {
    let s = split(case);
    let r = (s.d_u + s.wv_u) / s.naive;
    println!(
        "{case}: wings CL {:.5}, bodies' change {:.4e} (x velocity alone {:.3e}); \
         LNFLD_WV adds CL {:.4e} (u part {:.4e}), CD {:.4e}; naive 2u {:.4e}, ratio {r:.3}",
        s.cl, s.d_all, s.d_u, s.wv_cl, s.wv_u, s.wv_cd, s.naive
    );
    assert!(
        (wv_cl[0]..wv_cl[1]).contains(&s.wv_cl),
        "{case}: {}",
        s.wv_cl
    );
    assert!(
        (wv_cd[0]..wv_cd[1]).contains(&s.wv_cd),
        "{case}: {}",
        s.wv_cd
    );
    assert!((ratio[0]..ratio[1]).contains(&r), "{case}: {r}");
    // The x velocity's effect through the circulation is small and
    // opposite to the naive estimate.
    assert!(s.d_u < 0.0 && s.d_u.abs() < 0.07 * s.d_all.abs(), "{case}");
}

#[test]
fn bd() {
    check("bd", [9.0e-4, 9.4e-4], [1.4e-4, 1.8e-4], [0.43, 0.47]);
}

#[test]
fn supra() {
    check("supra", [3.8e-5, 4.4e-5], [2.8e-4, 3.2e-4], [-0.19, -0.15]);
}
