//! T788 (improvement plan B2a): the unit solutions' velocities, summed once
//! per geometry. Velocity is linear in circulation, so `VELSUM`'s
//! horseshoe velocities at any state are sums of [`unit_velocities`] with
//! the deflections and the flow. On every sample that loads and solves:
//!
//! - at zero deflection, `VELSUM`'s per-unit horseshoe velocities equal
//!   the unit velocities exactly;
//! - at a state with every control and design variable deflected, the
//!   per-unit, per-control, per-design and total horseshoe velocities equal
//!   the sums of the unit velocities to 1e-13 of the compared array's peak;
//! - (T3039) every unit velocity is its row's sum in vortex order, bit for
//!   bit, though several are summed side by side.

use volar_aero::velsum::velsum_once;
use volar_aero::{
    Flow, PointVelocities, UNITS, UnitVelocities, all_unit_solutions, core_size, gamsum,
    image_planes, normalwash_aic, prandtl_glauert, unit_velocities, velocity_matrices, velsum,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, sample_cases};

const TOL: f64 = 1e-13;

fn load(case: &str) -> Option<(volar_io::avl::AvlFile, Mesh)> {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).ok()?;
    let mesh = Mesh::from_avl(&file, &dir, latin1).ok()?;
    Some((file, mesh))
}

/// `sum_k w[k] * parts[k]`, point by point.
fn combine(parts: &[(&PointVelocities, f64)], n: usize) -> PointVelocities {
    let sum = |pick: fn(&PointVelocities) -> &Vec<Vec3>| -> Vec<Vec3> {
        (0..n)
            .map(|i| {
                parts
                    .iter()
                    .fold(Vec3::ZERO, |s, (p, w)| s + pick(p)[i] * *w)
            })
            .collect()
    };
    PointVelocities {
        control: sum(|p| &p.control),
        bound: sum(|p| &p.bound),
    }
}

/// The largest difference over the peak of both arrays.
fn rel(a: &PointVelocities, b: &PointVelocities) -> f64 {
    let all = a
        .control
        .iter()
        .chain(&a.bound)
        .zip(b.control.iter().chain(&b.bound));
    let (mut peak, mut diff) = (0.0f64, 0.0f64);
    for (p, q) in all {
        peak = peak.max(p.abs().max_element()).max(q.abs().max_element());
        diff = diff.max((*p - *q).abs().max_element());
    }
    if peak == 0.0 { diff } else { diff / peak }
}

fn per_unit(uv: &[PointVelocities; UNITS], w: [f64; UNITS]) -> Vec<(&PointVelocities, f64)> {
    uv.iter().zip(w).collect()
}

/// The horseshoe velocities of unit `u` at deflections `delcon`, `deldes`.
fn unit_at<'a>(
    uv: &'a UnitVelocities,
    u: usize,
    delcon: &[f64],
    deldes: &[f64],
) -> Vec<(&'a PointVelocities, f64)> {
    let mut parts = vec![(&uv.unit[u], 1.0)];
    parts.extend(uv.control.iter().zip(delcon).map(|(c, d)| (&c[u], *d)));
    parts.extend(uv.design.iter().zip(deldes).map(|(g, d)| (&g[u], *d)));
    parts
}

#[test]
fn unit_velocities_sum_to_velsums_horseshoe_velocities() {
    let (mut samples, mut controls, mut designs) = (0, 0, 0);
    let mut worst = 0.0f64;
    for case in sample_cases() {
        let Some((file, m)) = load(&case) else {
            continue;
        };
        let Ok(beta) = prandtl_glauert(file.header.mach) else {
            continue;
        };
        let planes = image_planes(&file.header);
        let core = core_size(&file.header);
        let aic = normalwash_aic(&m, beta, &planes, &core);
        let Ok(sol) = all_unit_solutions(&m, &aic, file.header.xyz_ref, None) else {
            continue;
        };
        let vm = velocity_matrices(&m, beta, &planes, &core);
        let uv = unit_velocities(&vm, &sol);
        let n = vm.n;
        assert_eq!(
            (uv.control.len(), uv.design.len()),
            (m.n_controls, m.n_designs),
            "{case}"
        );
        let flow = Flow {
            vinf: Vec3::new(0.95, -0.08, 0.3),
            wrot: Vec3::new(0.02, -0.05, 0.03),
        };
        let w = [
            flow.vinf.x,
            flow.vinf.y,
            flow.vinf.z,
            flow.wrot.x,
            flow.wrot.y,
            flow.wrot.z,
        ];

        // T3039: row by row, one vector at a time (two units of each set).
        let plain = |w: &[Vec3], g: &[f64]| -> Vec<Vec3> {
            let rows = w.chunks(n.max(1));
            rows.map(|r| r.iter().zip(g).fold(Vec3::ZERO, |s, (a, g)| s + *a * *g))
                .collect()
        };
        let sets = std::iter::once((&sol.g0, &uv.unit))
            .chain(sol.gd.iter().zip(&uv.control))
            .chain(sol.gg.iter().zip(&uv.design));
        for (k, (g, v)) in sets.enumerate() {
            for u in [k % UNITS, (k + 3) % UNITS] {
                let want = (plain(&vm.at_control, &g[u]), plain(&vm.at_bound, &g[u]));
                assert_eq!(v[u].control, want.0, "{case}: set {k}, unit {u}");
                assert_eq!(v[u].bound, want.1, "{case}: set {k}, unit {u}");
            }
        }

        // Zero deflection: the per-unit velocities are the unit velocities.
        let zc = vec![0.0; m.n_controls];
        let zd = vec![0.0; m.n_designs];
        let circ = gamsum(&sol.g0, &sol.gd, &sol.gg, &zc, &zd, &flow);
        let v = velsum(&vm, &circ, None, &flow);
        for u in 0..UNITS {
            assert_eq!(
                v.horseshoes_unit[u], uv.unit[u],
                "{case}: unit {u} at zero deflection"
            );
        }

        // Every control and design variable deflected.
        let delcon: Vec<f64> = (0..m.n_controls).map(|k| 0.5 * k as f64 - 1.0).collect();
        let deldes: Vec<f64> = (0..m.n_designs).map(|k| 0.25 * (k + 1) as f64).collect();
        let circ = gamsum(&sol.g0, &sol.gd, &sol.gg, &delcon, &deldes, &flow);
        let v = velsum(&vm, &circ, None, &flow);
        // T3040: each of `velsum`'s sums too, with the matrices held or not.
        let once = velsum_once(&m, (beta, &planes, &core), &circ, None, &flow);
        assert_eq!(once, v, "{case}: velsum_once");
        let gs = std::iter::once((&circ.gam, &v.horseshoes))
            .chain(circ.gam_u.iter().zip(&v.horseshoes_unit))
            .chain(circ.gam_d.iter().zip(&v.control))
            .chain(circ.gam_g.iter().zip(&v.design));
        assert_eq!(gs.clone().count(), 7 + m.n_controls + m.n_designs, "{case}");
        for (k, (g, got)) in gs.enumerate() {
            assert_eq!(got.control, plain(&vm.at_control, g), "{case}: sum {k}");
            assert_eq!(got.bound, plain(&vm.at_bound, g), "{case}: sum {k}");
        }
        let mut check = |what: String, got: &PointVelocities, want: &PointVelocities| {
            assert_eq!(
                (got.control.len(), got.bound.len()),
                (n, n),
                "{case}: {what}"
            );
            let r = rel(got, want);
            assert!(r <= TOL, "{case}: {what} off by {r:e} of the peak");
            worst = worst.max(r);
        };
        let mut at_state = Vec::new();
        for (u, got) in v.horseshoes_unit.iter().enumerate() {
            let sum = combine(&unit_at(&uv, u, &delcon, &deldes), n);
            check(format!("unit {u}"), got, &sum);
            at_state.push(sum);
        }
        let total = combine(&at_state.iter().zip(w).collect::<Vec<_>>(), n);
        check("total".into(), &v.horseshoes, &total);
        for (k, c) in uv.control.iter().enumerate() {
            check(
                format!("control {k}"),
                &v.control[k],
                &combine(&per_unit(c, w), n),
            );
        }
        for (k, g) in uv.design.iter().enumerate() {
            check(
                format!("design {k}"),
                &v.design[k],
                &combine(&per_unit(g, w), n),
            );
        }
        samples += 1;
        controls += m.n_controls;
        designs += m.n_designs;
    }
    eprintln!("{samples} samples, {controls} controls, {designs} designs, worst {worst:e}");
    assert_eq!((samples, controls, designs), (55, 97, 12), "pin the counts");
}
