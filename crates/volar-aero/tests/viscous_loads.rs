//! T988: the strips' viscous drag as loads. On the two samples with a
//! `CDCL` polar (per section and per surface), element loads plus viscous
//! loads sum per surface to the surface totals (force and moment about
//! `XYZREF`) to 1e-12 of the largest; without the viscous loads they do
//! not; each viscous load's drag along the freestream is the strip's
//! `CDV_LSTRP` times its area. Samples without a polar give none.

mod common;

use common::load_case;
use volar_aero::loads::{ElementLoad, element_loads, resultant, viscous_loads};
use volar_aero::{OperatingPoint, Prepared, references};
use volar_geom::Vec3;

fn point(case: &volar_io::case::Case, n_controls: usize, alpha: f64, k: f64) -> OperatingPoint {
    let h = &case.avl.header;
    OperatingPoint {
        alpha: alpha.to_radians(),
        beta: (2.0 * k).to_radians(),
        wrot: Vec3::new(0.02 * k, -0.01 * k, 0.015 * k),
        delcon: vec![k; n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    }
}

#[test]
fn element_plus_viscous_loads_sum_to_the_totals() {
    for name in ["testcdcl-section", "testcdcl_surface"] {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let refs = references(h);
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        for (alpha, k) in [(2.0, 0.0), (6.0, 1.0), (-3.0, -1.0)] {
            let what = format!("{name} alpha {alpha}");
            let p = point(&case, mesh.n_controls, alpha, k);
            let sol = prep.solve(&case.avl, &mesh, &p, &deldes).unwrap();
            let forces = prep.vortex_forces(&mesh, &p, &deldes).unwrap();
            let visc = viscous_loads(&mesh, &forces, &p).unwrap();
            let n_visc = mesh.strips.iter().filter(|s| s.viscous).count();
            assert!(n_visc > 0, "{what}");
            assert_eq!(visc.len(), n_visc, "{what}");
            // Each load's drag along the freestream is CDV_LSTRP * area.
            let vinf = volar_aero::vinfab(p.alpha, p.beta).v;
            for v in &visc {
                let s = &mesh.strips[v.strip];
                let drag = v.force.x * vinf.x + v.force.y * vinf.y + v.force.z * vinf.z;
                let want = sol.strip_cdv[v.strip] * s.chord * s.width;
                assert!(
                    (drag - want).abs() <= 1e-12 * want.abs().max(1e-12),
                    "{what} strip {}: {drag:e} vs {want:e}",
                    v.strip
                );
                assert!(mesh.surface_strips(v.surface).contains(&v.strip));
            }
            let mut all: Vec<ElementLoad> = element_loads(&mesh, &forces);
            let inviscid = all.clone();
            all.extend(visc.iter().map(|v| ElementLoad::from(*v)));
            let (mut worst, mut off, mut peak) = (0.0f64, 0.0f64, 0.0f64);
            for (i, t) in sol.surfaces.iter().enumerate() {
                let s = refs.sref;
                let want = [
                    t.cf.x * s,
                    t.cf.y * s,
                    t.cf.z * s,
                    t.cm.x * s * refs.bref,
                    t.cm.y * s * refs.cref,
                    t.cm.z * s * refs.bref,
                ];
                let mine: Vec<_> = all.iter().filter(|l| l.surface == i).copied().collect();
                let (f, m) = resultant(&mine, h.xyz_ref);
                let got = [f.x, f.y, f.z, m.x, m.y, m.z];
                let bare: Vec<_> = inviscid
                    .iter()
                    .filter(|l| l.surface == i)
                    .copied()
                    .collect();
                let (f0, _) = resultant(&bare, h.xyz_ref);
                for k in 0..6 {
                    peak = peak.max(want[k].abs());
                    worst = worst.max((got[k] - want[k]).abs());
                }
                off = off.max((f0.x - want[0]).abs());
            }
            assert!(worst <= 1e-12 * peak, "{what}: {worst:e} of {peak:e}");
            // The viscous part is not negligible: leaving it out shows.
            assert!(off > 1e-9 * peak, "{what}: {off:e}");
        }
    }
}

#[test]
fn no_polar_no_viscous_loads() {
    for name in ["plane", "b737", "bd"] {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let p = point(&case, mesh.n_controls, 4.0, 0.0);
        let forces = prep.vortex_forces(&mesh, &p, &[]).unwrap();
        assert!(
            viscous_loads(&mesh, &forces, &p).unwrap().is_empty(),
            "{name}"
        );
    }
}
