//! T1582: `Prepared::circulations`, each vortex's `GAM` at a state.
//!
//! On plane, vanilla, supra, bd and b737, at two states with rates and
//! deflections:
//! - decambering's lattice lift of them equals `Prepared::strip_cl0` (its
//!   own GAMSUM) bit for bit;
//! - summed as TPFORC sums them, `2 GAM dy / Sref` over the strips' widths
//!   in y, they give the solve's `CLFF` to 1e-12;
//! - they are linear in the flow and the deflections: the state halfway
//!   between two deflections has the mean circulation to 1e-12 of the
//!   largest;
//! - each force `Prepared::vortex_forces` gives is normal to its bound leg,
//!   and zero where the circulation is zero.
//!
//! A wrong number of deflections is refused.

use volar_aero::{OperatingPoint, Prepared, SolveError};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_testdata::runs_dir;

#[test]
fn circulations_are_the_solves() {
    for name in ["plane", "vanilla", "supra", "bd", "b737"] {
        let path = runs_dir().join(format!("{name}.avl"));
        let case = volar_io::case::load(&path).unwrap();
        let mesh = Mesh::from_avl(&case.avl, &runs_dir(), false).unwrap();
        let xyz = case.avl.header.xyz_ref;
        let prep = Prepared::new(&case.avl, &mesh, 0.2, xyz, xyz).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        let point = |alpha: f64, beta: f64, rate: f64, deg: f64| OperatingPoint {
            alpha,
            beta,
            wrot: Vec3::new(rate, 2.0 * rate, -rate),
            delcon: (0..mesh.n_controls).map(|k| deg * (k + 1) as f64).collect(),
            mach: 0.2,
            xyz_ref: xyz,
            cdref: 0.0,
        };
        for (alpha, beta, rate) in [(0.06, 0.0, 0.0), (-0.03, 0.05, 0.004)] {
            let at = |deg: f64| {
                let p = point(alpha, beta, rate, deg);
                prep.circulations(&mesh, &p, &deldes).unwrap()
            };
            let p = point(alpha, beta, rate, 1.5);
            let gam = at(1.5);
            assert_eq!(gam.len(), mesh.vortices.len());
            assert_eq!(
                volar_aero::decamber::strip_cl_gamma(&mesh, &gam),
                prep.strip_cl0(&mesh, &p, &deldes),
                "{name}"
            );

            let s = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
            let mut cl = 0.0;
            for (j, strip) in mesh.strips.iter().enumerate() {
                let sum: f64 = mesh.strip_vortices(j).map(|i| gam[i]).sum();
                cl += 2.0 * sum * (strip.le_right.y - strip.le_left.y);
            }
            cl /= case.avl.header.sref;
            let want = s.far_field.value.cl;
            assert!((cl - want).abs() < 1e-12, "{name}: {cl} {want}");

            let peak = gam.iter().fold(0.0, |m: f64, g| m.max(g.abs()));
            let (lo, hi) = (at(-2.0), at(5.0));
            for ((g, a), b) in gam.iter().zip(&lo).zip(&hi) {
                assert!((g - 0.5 * (a + b)).abs() < 1e-12 * peak, "{name}");
            }

            let forces = prep.vortex_forces(&mesh, &p, &deldes).unwrap();
            for ((f, v), g) in forces.iter().zip(&mesh.vortices).zip(&gam) {
                let leg = v.right - v.left;
                let (f, l) = (f.force, leg);
                let dot = f.x * l.x + f.y * l.y + f.z * l.z;
                let size = |a: Vec3| (a.x * a.x + a.y * a.y + a.z * a.z).sqrt();
                assert!(dot.abs() <= 1e-12 * size(f) * size(l), "{name}");
                assert!(*g != 0.0 || size(f) == 0.0, "{name}");
            }
        }
        let mut p = point(0.0, 0.0, 0.0, 0.0);
        p.delcon.push(0.0);
        assert!(matches!(
            prep.circulations(&mesh, &p, &deldes),
            Err(SolveError::Deflections { .. })
        ));
    }
}
