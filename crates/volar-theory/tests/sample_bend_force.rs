//! T2004: the normal induced force of T496-T2002 on AVL's sample
//! aircraft without bodies (plane, vanilla, b737) at α = 5°, β = 0,
//! controls at zero. The near-field lift above the free-stream lift is
//! `CL + CD tan α − CL_ff` (viscous drag taken out); T497's identity says
//! it equals the induced body-z force over cos α.
//!
//! Findings:
//! - The identity holds on every sample to 1e-15 of CL.
//! - The force is small but not negligible: 0.14% of CL on plane (all of
//!   it from the streamwise velocity u: wing dihedral breaks), 0.64% on
//!   vanilla (93% from u) and −0.19% on b737 (69% from u; the rest is the
//!   sidewash on swept, bent legs, T497). b737's is negative: like the
//!   gull of T2001, bends that turn the wing or tail down outweigh the
//!   ones that turn it up.
//! - AVL prints CLtot (near field) and CLff (Trefftz) and these differ by
//!   this force plus `CD tan α`; on these samples the force is 0.1% to
//!   0.6% of CL.

use volar_aero::{
    Flow, OperatingPoint, core_size, gamsum, image_planes, normalwash_aic, solve, unit_solutions,
    velocity_matrices, velsum, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};

/// 5° in radians.
const ALPHA: f64 = 0.087_266_462_599_716_48;

fn load(case: &str) -> (AvlFile, Mesh) {
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let file = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&file, path.parent().unwrap(), false).unwrap();
    (file, mesh)
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// `(CL, extra lift, Fz / cos α, Fz_u / cos α)` of sample `case`.
fn bend_force(case: &str) -> [f64; 4] {
    {
        let (f, mesh) = load(case);
        let r = f.header.xyz_ref;
        let nc = mesh.n_controls;
        let op = OperatingPoint {
            alpha: ALPHA,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; nc],
            mach: 0.0,
            xyz_ref: r,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
        let t = &s.totals.loads;
        let cdv: f64 = s.surface_cdv.iter().sum();
        let extra = t.cl + (t.cd - cdv) * ALPHA.tan() - s.far_field.value.cl;
        let flow = Flow {
            vinf: vinfab(ALPHA, 0.0).v,
            wrot: Vec3::ZERO,
        };
        let planes = image_planes(&f.header);
        let core = core_size(&f.header);
        let beta = 1.0;
        let aic = normalwash_aic(&mesh, beta, &planes, &core);
        let g0 = unit_solutions(&mesh, &aic, r, None).unwrap();
        let circ = gamsum(&g0, &[], &[], &[], &[], &flow);
        let vel = velsum(
            &velocity_matrices(&mesh, beta, &planes, &core),
            &circ,
            None,
            &flow,
        );
        let k = 2.0 / f.header.sref_used();
        let (mut fz, mut fz_u) = (0.0, 0.0);
        for st in &mesh.strips {
            if !mesh.surfaces[st.surface].in_total_loads {
                continue;
            }
            for i in st.first_vortex..st.first_vortex + st.n_vortices {
                let v = &mesh.vortices[i];
                let l = Vec3::new(
                    v.right.x - v.left.x,
                    v.right.y - v.left.y,
                    v.right.z - v.left.z,
                );
                let w = vel.horseshoes.bound[i];
                fz += k * circ.gam[i] * cross(w, l).z;
                fz_u += k * circ.gam[i] * cross(Vec3::new(w.x, 0.0, 0.0), l).z;
            }
        }
        [t.cl, extra, fz / ALPHA.cos(), fz_u / ALPHA.cos()]
    }
}

fn check(case: &str, share: [f64; 2], u_share: [f64; 2]) {
    let [cl, extra, fz, fz_u] = bend_force(case);
    println!(
        "{case}: CL {cl:.6}, extra lift {extra:.6e} ({:.3}% of CL), from u {:.1}%, identity {:.1e}",
        100.0 * extra / cl,
        100.0 * fz_u / fz,
        extra - fz
    );
    assert!((extra - fz).abs() < 1e-12 * cl, "{case}: {extra} vs {fz}");
    assert!(
        (share[0]..share[1]).contains(&(extra / cl)),
        "{case}: {}",
        extra / cl
    );
    assert!(
        (u_share[0]..u_share[1]).contains(&(fz_u / fz)),
        "{case}: {}",
        fz_u / fz
    );
}

#[test]
fn plane() {
    check("plane", [0.0013, 0.0014], [0.999_999, 1.000_001]);
}

#[test]
fn vanilla() {
    check("vanilla", [0.0063, 0.0064], [0.93, 0.94]);
}

/// 1505 vortices.
#[cfg(feature = "theory-slow")]
#[test]
fn b737() {
    check("b737", [-0.0020, -0.0019], [0.68, 0.70]);
}
