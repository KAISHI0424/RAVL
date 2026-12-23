//! T2008: the normal induced force of T2004 on the samples with bodies
//! (bd, supra) at α = 5°, β = 0, controls at zero. The surfaces' sums
//! (bodies' own forces left out) give the extra lift `CL_surf + CD_surf
//! tan α − CL_ff`; the test runs AVL's chain with the bodies' velocities
//! at the control points (`body_velocities`, `unit_solutions`, `velsum`)
//! and splits the bound-leg forces as in T496.
//!
//! Findings:
//! - The identity holds with the horseshoes' own induced velocity (VV)
//!   at the bound legs, to 1e-15 of CL: AVL's surface forces leave out the
//!   velocity the bodies induce there (`aero.f` SFFORC with `LNFLD_WV`
//!   off, AVL's default set in `avl.f`; the `O` menu can turn it on). The
//!   bodies change the surface loads only through the circulation.
//! - With the bodies' velocity included (WV), the induced normal force
//!   would be 15% larger on bd (6.92e-3 against 6.00e-3 over cos α) and
//!   3% larger on supra.
//! - Shares of the surfaces' CL: bd 0.65% (93% from the streamwise u),
//!   supra 0.22% (91% from u); the bodies' own CL is 8.1e-5 and 3.0e-5.

use volar_aero::{
    Flow, OperatingPoint, body_velocities, core_size, gamsum, image_planes, normalwash_aic, solve,
    source_core, unit_solutions, velocity_matrices, velsum, vinfab,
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

/// `(CL_surf, extra lift, Fz_VV, Fz_WV, Fz_u, body CL)`, forces over
/// cos α.
fn bend_force(case: &str) -> [f64; 6] {
    {
        let (f, mesh) = load(case);
        let r = f.header.xyz_ref;
        let rv = Vec3::new(r[0], r[1], r[2]);
        let op = OperatingPoint {
            alpha: ALPHA,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach: 0.0,
            xyz_ref: r,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
        let (mut cl, mut cd) = (0.0, 0.0);
        for (i, l) in s.surfaces.iter().enumerate() {
            if mesh.surfaces[i].in_total_loads {
                cl += l.cl;
                cd += l.cd;
            }
        }
        let cdv: f64 = s.surface_cdv.iter().sum();
        let extra = cl + (cd - cdv) * ALPHA.tan() - s.far_field.value.cl;
        let flow = Flow {
            vinf: vinfab(ALPHA, 0.0).v,
            wrot: Vec3::ZERO,
        };
        let planes = image_planes(&f.header);
        let core = core_size(&f.header);
        let aic = normalwash_aic(&mesh, 1.0, &planes, &core);
        let bv = body_velocities(&mesh, 1.0, &planes, source_core(&f.header), rv);
        let g0 = unit_solutions(&mesh, &aic, r, Some(&bv.at_control)).unwrap();
        let circ = gamsum(&g0, &[], &[], &[], &[], &flow);
        let vel = velsum(
            &velocity_matrices(&mesh, 1.0, &planes, &core),
            &circ,
            Some(&bv),
            &flow,
        );
        let k = 2.0 / f.header.sref_used();
        let (mut fz_h, mut fz_t, mut fz_u) = (0.0, 0.0, 0.0);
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
                let (wh, wt) = (vel.horseshoes.bound[i], vel.total.bound[i]);
                fz_h += k * circ.gam[i] * cross(wh, l).z;
                fz_t += k * circ.gam[i] * cross(wt, l).z;
                fz_u += k * circ.gam[i] * cross(Vec3::new(wh.x, 0.0, 0.0), l).z;
            }
        }
        let c = ALPHA.cos();
        [
            cl,
            extra,
            fz_h / c,
            fz_t / c,
            fz_u / c,
            s.totals.loads.cl - cl,
        ]
    }
}

fn check(case: &str, share: [f64; 2], wv_ratio: [f64; 2], u_share: [f64; 2]) {
    let [cl, extra, vv, wv, u, body] = bend_force(case);
    println!(
        "{case}: CL_surf {cl:.6}, extra {extra:.4e} ({:.3}%), identity {:.1e}, WV/VV {:.4}, u {:.3}, body CL {body:.2e}",
        100.0 * extra / cl,
        extra - vv,
        wv / vv,
        u / vv
    );
    assert!((extra - vv).abs() < 1e-12 * cl, "{case}: {extra} vs {vv}");
    assert!(
        (share[0]..share[1]).contains(&(extra / cl)),
        "{case}: {}",
        extra / cl
    );
    assert!(
        (wv_ratio[0]..wv_ratio[1]).contains(&(wv / vv)),
        "{case}: {}",
        wv / vv
    );
    assert!(
        (u_share[0]..u_share[1]).contains(&(u / vv)),
        "{case}: {}",
        u / vv
    );
}

#[test]
fn bd() {
    check("bd", [0.0064, 0.0066], [1.15, 1.16], [0.92, 0.94]);
}

#[test]
fn supra() {
    check("supra", [0.0022, 0.0023], [1.03, 1.04], [0.90, 0.92]);
}
