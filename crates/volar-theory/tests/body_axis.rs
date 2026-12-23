//! T720: AVL's body-axis derivatives (`SB`, DERMATB) against the classical
//! stability-axis identities (Etkin and Reid, *Dynamics of Flight*, 3rd ed.,
//! chapter 4), checked against the stability-axis values (`ST`, DERMATS)
//! of the same solution.
//!
//! With no `CDo`, AVL's force coefficients at unit reference dynamic
//! pressure are quadratic in the velocity (Γ is linear in V, the force
//! Γ × V is bilinear) and depend on its direction only through α (β = 0,
//! no rotation). Turning SB's u and w derivatives into stability axes
//! (x_s along the flight path, rotated by α) then gives, exactly:
//!
//! ```text
//! CX_u(s) = −2 CD      CZ_u(s) = −2 CL
//! CX_w(s) = CL − CD_α  CZ_w(s) = −(CL_α + CD)
//! ```
//!
//! At α = 0 body and stability axes agree, so SB's own `CXu` and `CZw` are
//! −2 CD and −(CL_α + CD). The identities hold to round-off (1e-10
//! relative), at α = 0, 3 and 8 degrees, on vanilla's wing alone and on
//! the elliptic test wing.

use std::path::Path;

use volar_aero::{
    OperatingPoint, body_axis_derivatives, force_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_theory::wings::EllipticWing;

/// vanilla.avl with only its first surface (the wing).
fn vanilla_wing() -> AvlFile {
    let path = volar_testdata::sample_path("vanilla.avl");
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let mut f = parse_avl(&text).unwrap();
    assert!(f.surfaces.len() > 1 && f.bodies.is_empty());
    f.surfaces.truncate(1);
    assert!(f.surfaces[0].name.to_lowercase().contains("wing"));
    f
}

fn elliptic() -> AvlFile {
    parse_avl(&EllipticWing::default().avl_text().unwrap()).unwrap()
}

fn close(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-10 * want.abs().max(1e-3),
        "{what}: {got:e} vs {want:e}"
    );
}

fn check(name: &str, f: &AvlFile) {
    let mesh = Mesh::from_avl(f, Path::new("."), false).unwrap();
    let refs = references(&f.header);
    for deg in [0.0f64, 3.0, 8.0] {
        let a = deg.to_radians();
        let p = OperatingPoint {
            alpha: a,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(f, &mesh, &p, &vec![0.0; mesh.n_designs]).unwrap();
        let t = &s.totals;
        // SB in the standard axes (DIR = −1, x forward, z down), and ST.
        let sb = body_axis_derivatives(t, -1.0, refs);
        let st = force_derivatives(
            t,
            &vinfab(a, 0.0),
            &stability_rates(Vec3::ZERO, a, -1.0),
            refs,
        );
        let (cl, cd, cl_a, cd_a) = (t.loads.cl, t.loads.cd, st.cl.alpha, st.cd.alpha);
        assert!(cl.abs() > 1e-3 || deg == 0.0);

        let (xu, xw) = (sb.velocity[0].cx, sb.velocity[2].cx);
        let (zu, zw) = (sb.velocity[0].cz, sb.velocity[2].cz);
        let (c, sn) = (a.cos(), a.sin());
        // Rotate the force rows and the velocity columns by alpha.
        let (xu_b, xw_b) = (c * xu + sn * xw, -sn * xu + c * xw); // d/du_s, d/dw_s of CX
        let (zu_b, zw_b) = (c * zu + sn * zw, -sn * zu + c * zw); // of CZ
        let xs_us = c * xu_b + sn * zu_b;
        let zs_us = -sn * xu_b + c * zu_b;
        let xs_ws = c * xw_b + sn * zw_b;
        let zs_ws = -sn * xw_b + c * zw_b;
        let at = format!("{name} at {deg} deg");
        close(xs_us, -2.0 * cd, &format!("{at}: CX_u = -2 CD"));
        close(zs_us, -2.0 * cl, &format!("{at}: CZ_u = -2 CL"));
        close(xs_ws, cl - cd_a, &format!("{at}: CX_w = CL - CD_a"));
        close(zs_ws, -(cl_a + cd), &format!("{at}: CZ_w = -(CL_a + CD)"));
        if deg == 0.0 {
            close(xu, -2.0 * cd, &format!("{at}: SB's CXu"));
            close(zw, -(cl_a + cd), &format!("{at}: SB's CZw"));
        }
    }
}

#[test]
fn body_axis_derivatives_meet_the_stability_axis_identities() {
    check("vanilla wing", &vanilla_wing());
    check("elliptic wing", &elliptic());
}
