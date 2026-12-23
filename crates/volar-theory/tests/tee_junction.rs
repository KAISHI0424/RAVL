//! T2002: the streamwise-induced normal force at a T junction. A
//! horizontal plate (span 1, chord 0.3, 16 strips per side,
//! `YDUPLICATE`) at z = 0.5 on a vertical fin (height 0.5, chord 0.3,
//! 16 strips) with the same leading edge, or with the fin 0.15 aft;
//! nc 4, α = 0.1, Sref 0.3. The test splits each surface's
//! Kutta-Joukowski force by velocity part as in T496.
//!
//! Findings:
//! - At β = 0 the fin carries no load and nothing changes: the plate's
//!   two halves are coplanar, so the induced normal force is zero (1e-16)
//!   with or without the fin.
//! - In sideslip (β = 0.1) the fin is loaded, and its bound legs induce a
//!   streamwise velocity of opposite sign on the two plate halves: body-z
//!   forces −1.93e-3 (left, the more loaded half) and +1.50e-3 (right),
//!   net −4.25e-4. That net is the whole of `CL + CD tan α − cos β CL_ff`
//!   (scaled by cos α, as in T497) to 1e-15. With the fin 0.15 aft, the
//!   halves get −1.33e-3 and +1.06e-3, net −2.68e-4. The bend rule of
//!   T2001 applies: the junction is a loaded 90° bend, and the halves'
//!   contributions cancel except for the load difference between them.
//! - The plate's bound legs in turn induce u on the fin, giving it a side
//!   force of +4.03e-3 against its free-stream −0.1225 (3.3%), an end-plate
//!   like effect that the Trefftz plane does not see as lift.

use std::path::Path;

use volar_aero::{
    Flow, OperatingPoint, core_size, gamsum, image_planes, normalwash_aic, solve, unit_solutions,
    velocity_matrices, velsum, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const ALPHA: f64 = 0.1;

fn geometry(fin_x: Option<f64>) -> String {
    let mut t = String::from(
        "T\n0.0\n0 0 0.0\n0.3 0.3 1.0\n0.0 0.0 0.0\nSURFACE\nPlate\n4 1.0 16 0.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.5 0.3 0.0\nSECTION\n0.0 0.5 0.5 0.3 0.0\n",
    );
    if let Some(x) = fin_x {
        t += &format!(
            "SURFACE\nFin\n4 1.0 16 0.0\nSECTION\n{x} 0.0 0.0 0.3 0.0\nSECTION\n{x} 0.0 0.5 0.3 0.0\n"
        );
    }
    t
}

/// `(CL, CD, CY, CL_ff, CD_ff, CY_ff)`.
fn run(text: &str, beta: f64) -> [f64; 6] {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: ALPHA,
        beta,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    [t.cl, t.cd, t.cy, ff.cl, ff.cd, ff.cy]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// Per surface: body-axis force from free stream, induced u, induced v,w.
fn split(text: &str, beta: f64) -> Vec<[Vec3; 3]> {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let r = f.header.xyz_ref;
    let flow = Flow {
        vinf: vinfab(ALPHA, beta).v,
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
    let mut out = vec![[Vec3::ZERO; 3]; mesh.surfaces.len()];
    for st in &mesh.strips {
        for i in st.first_vortex..st.first_vortex + st.n_vortices {
            let v = &mesh.vortices[i];
            let l = Vec3::new(
                v.right.x - v.left.x,
                v.right.y - v.left.y,
                v.right.z - v.left.z,
            );
            let w = vel.horseshoes.bound[i];
            let g = circ.gam[i];
            for (n, vv) in [
                flow.vinf,
                Vec3::new(w.x, 0.0, 0.0),
                Vec3::new(0.0, w.y, w.z),
            ]
            .into_iter()
            .enumerate()
            {
                let c = cross(vv, l);
                let o = &mut out[st.surface][n];
                *o = Vec3::new(o.x + k * g * c.x, o.y + k * g * c.y, o.z + k * g * c.z);
            }
        }
    }
    out
}

/// `(CL + CD tan α − cos β CL_ff) cos α`.
fn extra(text: &str, beta: f64) -> f64 {
    let l = run(text, beta);
    (l[0] + l[1] * ALPHA.tan() - beta.cos() * l[3]) * ALPHA.cos()
}

#[test]
fn unloaded_fin_changes_nothing() {
    for fx in [None, Some(0.0), Some(0.15)] {
        let e = extra(&geometry(fx), 0.0);
        assert!(e.abs() < 1e-15, "{fx:?}: {e}");
    }
    assert!(extra(&geometry(None), 0.1).abs() < 1e-15);
}

#[test]
fn loaded_fin_induces_opposite_forces_on_the_halves() {
    for (fx, left, right) in [(0.0, -1.93e-3, 1.50e-3), (0.15, -1.33e-3, 1.06e-3)] {
        let text = geometry(Some(fx));
        let sp = split(&text, 0.1);
        let (fl, fr) = (sp[0][1].z, sp[1][1].z);
        let induced_z: f64 = sp.iter().map(|s| s[1].z + s[2].z).sum();
        let e = extra(&text, 0.1);
        println!(
            "fin at {fx}: halves {fl:.4e} {fr:.4e}, net {:.4e}, extra {e:.4e}",
            fl + fr
        );
        assert!(
            (fl / left - 1.0).abs() < 0.01 && (fr / right - 1.0).abs() < 0.01,
            "{fl} {fr}"
        );
        assert!(sp[0][0].z > sp[1][0].z, "the left half carries more load");
        assert!((e - induced_z).abs() < 1e-15, "{e} vs {induced_z}");
        assert!(
            (induced_z - (fl + fr)).abs() < 1e-15,
            "only the halves' u force"
        );
        assert!(e < 0.0);
    }
}

#[test]
fn plate_induces_side_force_on_the_fin() {
    let sp = split(&geometry(Some(0.0)), 0.1);
    let (free, u) = (sp[2][0].y, sp[2][1].y);
    println!(
        "fin side force: free stream {free:.4e}, from u {u:.4e} ({:.2}%)",
        -100.0 * u / free
    );
    assert!(
        free < 0.0 && u > 0.0 && (0.032..0.034).contains(&(-u / free)),
        "{free} {u}"
    );
}
