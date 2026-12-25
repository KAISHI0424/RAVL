//! T1259: AVL adds the design variables linearly (`GAM_U_G * DELDES`, from
//! the undeflected lattice's normals); `Mesh::set_design_deflections` turns
//! the normals themselves, for a solve without that approximation. Both are
//! the same at zero and to first order; docs/designs.md's table is how far
//! apart they are at 1, 2 and 5 degrees.

mod common;

use common::load_case;
use volar_aero::aic::{Aic, core_size, image_planes, normalwash_aic};
use volar_aero::linsolve::Lu;
use volar_aero::{OperatingPoint, Prepared, Solution};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;

fn point(case: &Case) -> OperatingPoint {
    let h = &case.avl.header;
    OperatingPoint {
        alpha: 4.0_f64.to_radians(),
        beta: 0.0,
        wrot: Vec3::new(0.0, 0.0, 0.0),
        delcon: vec![0.0; case.avl.control_names().len()],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    }
}

/// AVL's solve with `deldes`, and the one with the normals turned by them.
fn both(case: &Case, mesh: &Mesh, deldes: &[f64]) -> [Solution; 2] {
    let p = point(case);
    let solve = |mesh: &Mesh, deldes: &[f64]| {
        Prepared::new(&case.avl, mesh, p.mach, p.xyz_ref, p.xyz_ref)
            .unwrap()
            .solve(&case.avl, mesh, &p, deldes)
            .unwrap()
    };
    let mut turned = mesh.clone();
    turned.set_design_deflections(deldes);
    [
        solve(mesh, deldes),
        solve(&turned, &vec![0.0; deldes.len()]),
    ]
}

/// CL, CD and Cm.
fn totals(s: &Solution) -> [f64; 3] {
    let t = &s.totals.loads;
    [t.cl, t.cd, t.cm.y]
}

#[test]
fn equal_at_zero() {
    for name in ["testdes", "supra"] {
        let (case, mesh) = load_case(name);
        let [linear, exact] = both(&case, &mesh, &vec![0.0; mesh.n_designs]);
        assert_eq!(linear, exact, "{name}");
    }
}

/// The normalwash matrix of `mesh`'s normals (at the first `row`s that hold
/// V.n = 0).
fn aic(case: &Case, mesh: &Mesh) -> Aic {
    let h = &case.avl.header;
    let beta = (1.0 - h.mach * h.mach).sqrt();
    normalwash_aic(mesh, beta, &image_planes(h), &core_size(h))
}

/// The circulation's slope with each design variable: AVL's (GUCALC: the
/// freestream's component along the turned normals only) and the full one,
/// with the vortices' own velocity along them too. AVL leaves that out: the
/// first is the tangent of the exact solve only on a flat wing (testdes),
/// where the vortices give no velocity along it.
#[test]
fn avls_slope_leaves_out_the_vortices_own_velocity() {
    for (name, flat) in [("testdes", true), ("supra", false)] {
        let (case, mesh) = load_case(name);
        let p = point(&case);
        let vinf = Vec3::new(p.alpha.cos(), 0.0, p.alpha.sin());
        let a = aic(&case, &mesh);
        let lu = Lu::from_rows(a.n, &a.matrix).unwrap();
        // The right-hand side for the normals `n`, on the V.n rows.
        let rhs = |n: &dyn Fn(usize) -> Vec3| -> Vec<f64> {
            (0..a.n)
                .map(|i| if a.lvnc[i] { -vinf.dot(n(i)) } else { 0.0 })
                .collect()
        };
        let base = lu
            .solve(&rhs(&|i| mesh.vortices[i].normal_control))
            .unwrap();
        for k in 0..mesh.n_designs {
            let what = format!("{name} {k}");
            let slope = lu
                .solve(&rhs(&|i| mesh.vortices[i].normal_control_g[k]))
                .unwrap();
            // The matrix of the normals' derivative, times the circulation.
            let mut turning = mesh.clone();
            for v in &mut turning.vortices {
                v.normal_control = v.normal_control_g[k];
            }
            let d = aic(&case, &turning);
            let own: Vec<f64> = (0..a.n)
                .map(|i| {
                    let w: f64 = d.row(i).iter().zip(&base).map(|(x, g)| x * g).sum();
                    if a.lvnc[i] { -w } else { 0.0 }
                })
                .collect();
            let own = lu.solve(&own).unwrap();
            let peak = slope.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
            let share = own.iter().fold(0.0_f64, |m, v| m.max(v.abs())) / peak;
            if flat {
                assert!(share < 1e-13, "{what}: {share}");
            } else {
                assert!((0.005..0.01).contains(&share), "{what}: {share}");
            }
            // The exact circulation at `x` against the two tangents.
            let gaps = |x: f64| -> [f64; 2] {
                let mut deldes = vec![0.0; mesh.n_designs];
                deldes[k] = x;
                let mut turned = mesh.clone();
                turned.set_design_deflections(&deldes);
                let at = aic(&case, &turned);
                let exact = Lu::from_rows(at.n, &at.matrix)
                    .unwrap()
                    .solve(&rhs(&|i| turned.vortices[i].normal_control))
                    .unwrap();
                let mut out = [0.0_f64; 2];
                for i in 0..a.n {
                    let avl = exact[i] - base[i] - x * slope[i];
                    out[0] = out[0].max(avl.abs());
                    out[1] = out[1].max((avl - x * own[i]).abs());
                }
                out.map(|g| g / peak)
            };
            let [small, one, two] = [1e-4, 1.0, 2.0].map(gaps);
            // The full slope is the tangent: to round-off at 1e-4 degrees,
            // and off by the square or more of the angle beyond.
            assert!(small[1] < 1e-10, "{what}: {small:?}");
            assert!(two[1] / one[1] > 3.5, "{what}: {one:?} {two:?}");
            if flat {
                assert!(small[0] < 1e-10, "{what}: {small:?}");
            } else {
                let first = small[0] / 1e-4;
                assert!(
                    (first / share - 1.0).abs() < 1e-3,
                    "{what}: {first} {share}"
                );
            }
        }
    }
}

/// docs/designs.md's table.
#[test]
fn the_page_has_the_table() {
    let mut table = String::new();
    for name in ["testdes", "supra"] {
        let (case, mesh) = load_case(name);
        let names = case.avl.design_names();
        for (k, v) in names.iter().enumerate() {
            for x in [1.0, 2.0, 5.0] {
                let mut d = vec![0.0; names.len()];
                d[k] = x;
                let [l, e] = both(&case, &mesh, &d).map(|s| totals(&s));
                let gap = [0, 1, 2].map(|i| format!("{:.1e}", e[i] - l[i]));
                table += &format!(
                    "| {name} | {v} | {x} | {:.5} | {:.5} | {} |\n",
                    l[0],
                    e[0],
                    gap.join(" | ")
                );
            }
        }
    }
    let page = volar_testdata::doc_text("docs/designs.md");
    assert!(
        page.contains(&table),
        "docs/designs.md should have:\n{table}"
    );
}

/// Turning the normals is what an edited `Ainc` gives, but for the span
/// between two sections: AVL interpolates the incidence there through its
/// sine and cosine, and a design variable moves by the slope of that at zero.
#[test]
fn the_same_as_an_edited_incidence() {
    let mut worst = 0.0_f64;
    for name in ["testdes", "supra"] {
        let (case, mesh) = load_case(name);
        let names: Vec<String> = case
            .avl
            .design_names()
            .iter()
            .map(|n| n.to_string())
            .collect();
        for (k, design) in names.iter().enumerate() {
            let mut file = case.avl.clone();
            for s in file.surfaces.iter_mut().flat_map(|s| &mut s.sections) {
                for d in &s.designs {
                    if d.name == *design {
                        s.ainc_deg += 5.0 * d.weight;
                    }
                }
            }
            let edited = Mesh::from_avl(&file, &volar_testdata::runs_dir(), false).unwrap();
            let mut deldes = vec![0.0; names.len()];
            deldes[k] = 5.0;
            let [_, exact] = both(&case, &mesh, &deldes);
            let [solved, _] = both(&case, &edited, &vec![0.0; names.len()]);
            for (a, b) in totals(&exact).iter().zip(totals(&solved)) {
                worst = worst.max((a - b).abs());
            }
        }
    }
    assert!((2e-6..3e-6).contains(&worst), "{worst}");
    // With one incidence over the whole wing both are the same.
    let (case, mesh) = load_case("testdes");
    let mut file = case.avl.clone();
    for s in &mut file.surfaces[0].sections {
        s.ainc_deg += 5.0;
    }
    let edited = Mesh::from_avl(&file, &volar_testdata::runs_dir(), false).unwrap();
    let [_, exact] = both(&case, &mesh, &[5.0; 5]);
    let [solved, _] = both(&case, &edited, &[0.0; 5]);
    for (a, b) in totals(&exact).iter().zip(totals(&solved)) {
        assert!((a - b).abs() <= 1e-12, "{a} {b}");
    }
}
