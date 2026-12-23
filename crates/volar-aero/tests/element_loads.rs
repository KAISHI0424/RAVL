//! T367: element loads for the FEM export. Each vortex's force (per unit
//! dynamic pressure, at its bound leg's midpoint) summed per surface, and
//! its moment about `XYZREF`, equal the surface totals (`CFSURF`,
//! `CMSURF` times `Sref`, and `Bref` or `Cref`) to 1e-12 of the largest,
//! on six samples at three states each (none has viscous drag or
//! trailing-leg forces, which the element loads leave out); the surfaces'
//! loads partition the vortices. Property test on a generated wing.

mod common;

use common::load_case;
use proptest::prelude::*;
use volar_aero::loads::{ElementLoad, element_loads, resultant};
use volar_aero::{OperatingPoint, Prepared, Solution, references, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::runs_dir;

const SAMPLES: [&str; 6] = ["vanilla", "plane", "b737", "bd", "supra", "sub"];

/// The largest relative difference of the surfaces' sums against their
/// totals (forces and moments, against the largest of each).
fn check(file: &AvlFile, mesh: &Mesh, sol: &Solution, loads: &[ElementLoad], what: &str) -> f64 {
    let refs = references(&file.header);
    let xyzref = file.header.xyz_ref;
    assert!(
        sol.strip_cdv.iter().all(|&c| c == 0.0),
        "{what}: viscous drag"
    );
    assert_eq!(loads.len(), mesh.vortices.len(), "{what}");
    let mut seen = vec![false; mesh.vortices.len()];
    let mut want = Vec::new();
    let mut got = Vec::new();
    for (i, total) in sol.surfaces.iter().enumerate() {
        let mine: Vec<ElementLoad> = loads.iter().filter(|l| l.surface == i).copied().collect();
        for l in &mine {
            assert!(!seen[l.vortex], "{what}: vortex {} twice", l.vortex);
            seen[l.vortex] = true;
            assert!(mesh.surface_vortices(i).contains(&l.vortex), "{what}");
            assert!(mesh.strip_vortices(l.strip).contains(&l.vortex), "{what}");
            assert_eq!(l.point, mesh.vortices[l.vortex].center, "{what}");
        }
        let (f, m) = resultant(&mine, xyzref);
        got.extend([f.x, f.y, f.z, m.x, m.y, m.z]);
        let s = refs.sref;
        want.extend([
            total.cf.x * s,
            total.cf.y * s,
            total.cf.z * s,
            total.cm.x * s * refs.bref,
            total.cm.y * s * refs.cref,
            total.cm.z * s * refs.bref,
        ]);
    }
    assert!(seen.iter().all(|&s| s), "{what}: every vortex has a load");
    let peak_f = want
        .chunks(6)
        .flat_map(|c| c[..3].to_vec())
        .fold(0.0f64, |a, x| a.max(x.abs()));
    let peak_m = want
        .chunks(6)
        .flat_map(|c| c[3..].to_vec())
        .fold(0.0f64, |a, x| a.max(x.abs()));
    assert!(peak_f > 1e-6, "{what}: a load");
    let mut worst = 0.0f64;
    for (k, (g, w)) in got.iter().zip(&want).enumerate() {
        let peak = if k % 6 < 3 { peak_f } else { peak_m };
        let d = (g - w).abs() / peak;
        worst = worst.max(d);
        assert!(
            d <= 1e-12,
            "{what}: surface {} item {}: {g:e} vs {w:e}",
            k / 6,
            k % 6
        );
    }
    worst
}

#[test]
fn surface_sums_equal_the_surface_totals() {
    let dtr = std::f64::consts::PI / 180.0;
    let mut worst = 0.0f64;
    for name in SAMPLES {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.3; mesh.n_designs];
        for (alpha, beta, k) in [(3.0, 0.0, 0.0), (-2.0, 4.0, 1.0), (8.0, -3.0, -1.0)] {
            let point = OperatingPoint {
                alpha: alpha * dtr,
                beta: beta * dtr,
                wrot: Vec3::new(0.02 * k, -0.03 * k, 0.01),
                delcon: (0..mesh.n_controls).map(|n| k * (1.5 + n as f64)).collect(),
                mach: h.mach,
                xyz_ref: h.xyz_ref,
                cdref: h.cdp_used(),
            };
            let what = format!("{name} alpha {alpha}");
            let sol = prep.solve(&case.avl, &mesh, &point, &deldes).unwrap();
            let forces = prep.vortex_forces(&mesh, &point, &deldes).unwrap();
            let loads = element_loads(&mesh, &forces);
            worst = worst.max(check(&case.avl, &mesh, &sol, &loads, &what));
        }
    }
    eprintln!("worst {worst:e} of the peak");
}

/// A wrong point of application (the vortex's control point instead of
/// its bound leg) shows in the moments, so the check sees it.
#[test]
fn the_point_of_application_matters() {
    let (case, mesh) = load_case("vanilla");
    let h = &case.avl.header;
    let point = OperatingPoint {
        alpha: 0.08,
        beta: 0.05,
        wrot: Vec3::new(0.0, 0.0, 0.0),
        delcon: vec![0.0; mesh.n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    };
    let sol = solve(&case.avl, &mesh, &point, &[]).unwrap();
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let forces = prep.vortex_forces(&mesh, &point, &[]).unwrap();
    let loads = element_loads(&mesh, &forces);
    let moved: Vec<ElementLoad> = loads
        .iter()
        .map(|l| ElementLoad {
            point: mesh.vortices[l.vortex].control_point,
            ..*l
        })
        .collect();
    let refs = references(h);
    let (_, m) = resultant(&moved, h.xyz_ref);
    let want = sol.totals.loads.cm.y * refs.sref * refs.cref;
    let (_, m0) = resultant(&loads, h.xyz_ref);
    assert!((m0.y - want).abs() <= 1e-12 * want.abs().max(1e-3));
    assert!(
        (m.y - want).abs() > 1e-6 * want.abs().max(1e-3),
        "{} vs {want}",
        m.y
    );
}

/// A tapered, swept, twisted wing mirrored about y = 0.
fn wing(span: f64, root: f64, tip: f64, sweep: f64, twist: f64, nc: usize, ns: usize) -> AvlFile {
    let src = format!(
        "Generated wing\n0.0\n0 0 0.0\n{sref} {cref} {bref}\n0.1 0.0 0.05\n0.0\n\
         SURFACE\nWing\n{nc} 1.0 {ns} 1.0\nYDUPLICATE\n0.0\nANGLE\n2.0\n\
         SECTION\n0 0 0 {root} 0\nSECTION\n{sweep} {span} 0.2 {tip} {twist}\n",
        sref = span * (root + tip),
        cref = 0.5 * (root + tip),
        bref = 2.0 * span,
    );
    parse_avl(&src).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn generated_wing_sums_equal_its_totals(
        span in 1.0..6.0f64,
        root in 0.3..1.5f64,
        tip in 0.1..1.0f64,
        sweep in -0.5..1.5f64,
        twist in -4.0..2.0f64,
        nc in 1usize..5,
        ns in 2usize..9,
        alpha in -6.0..10.0f64,
        beta in -8.0..8.0f64,
        rates in [-0.1..0.1f64, -0.05..0.05f64, -0.1..0.1f64],
    ) {
        let file = wing(span, root, tip, sweep, twist, nc, ns);
        let mesh = Mesh::from_avl(&file, &runs_dir(), false).unwrap();
        let h = &file.header;
        let point = OperatingPoint {
            alpha: alpha.to_radians(),
            beta: beta.to_radians(),
            wrot: Vec3::new(rates[0], rates[1], rates[2]),
            delcon: Vec::new(),
            mach: 0.0,
            xyz_ref: h.xyz_ref,
            cdref: 0.0,
        };
        let sol = solve(&file, &mesh, &point, &[]).unwrap();
        let forces = {
            let prep = Prepared::new(&file, &mesh, 0.0, h.xyz_ref, h.xyz_ref).unwrap();
            prep.vortex_forces(&mesh, &point, &[]).unwrap()
        };
        let loads = element_loads(&mesh, &forces);
        check(&file, &mesh, &sol, &loads, "wing");
        prop_assert_eq!(mesh.surfaces.len(), 2);
    }
}
