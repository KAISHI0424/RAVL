//! T789 (improvement plan B2b): `velsum_fast`, VELSUM's results from the
//! unit velocities of the geometry (T788) in O(N) per state.
//!
//! - Every reference state (each FT output's printed state, with the
//!   bodies' setup at its own reference point): every array `velsum_fast`
//!   gives equals exact `velsum`'s at `gamsum`'s circulation to 1e-12 of
//!   that array's peak; the bodies' part is the same code, bit for bit.
//! - Random states (angles, rates, deflections) on a sample with controls
//!   and a design variable: the same bound.
//! - On b737 (release builds only), a state takes under 1 ms (the best of
//!   21 runs, since other tests share the machine).

mod common;

use std::collections::HashMap;
use std::sync::OnceLock;

use common::{load_case, printed_point};
use proptest::prelude::*;
use volar_aero::{
    BodyVelocities, Flow, PointVelocities, UnitVelocities, Velocities, VelocityMatrices,
    all_unit_solutions, body_velocities, core_size, gamsum, image_planes, normalwash_aic,
    prandtl_glauert, source_core, unit_velocities, velocity_matrices, velsum, velsum_fast, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::AvlFile;
use volar_testdata::{reference_case, sample_cases};

const TOL: f64 = 1e-12;

/// What the solve keeps per geometry, Mach number and reference point.
struct Setup {
    mats: VelocityMatrices,
    sol: volar_aero::UnitSolutions,
    uv: UnitVelocities,
    bodies: Option<BodyVelocities>,
}

fn setup(file: &AvlFile, mesh: &Mesh, mach: f64, r: [f64; 3]) -> Option<Setup> {
    let beta = prandtl_glauert(mach).ok()?;
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(mesh, beta, &planes, &core);
    let bodies = (!mesh.bodies.is_empty()).then(|| {
        body_velocities(
            mesh,
            beta,
            &planes,
            source_core(&file.header),
            Vec3::new(r[0], r[1], r[2]),
        )
    });
    let sol = all_unit_solutions(
        mesh,
        &aic,
        r,
        bodies.as_ref().map(|b| b.at_control.as_slice()),
    )
    .ok()?;
    let mats = velocity_matrices(mesh, beta, &planes, &core);
    let uv = unit_velocities(&mats, &sol);
    Some(Setup {
        mats,
        sol,
        uv,
        bodies,
    })
}

/// The largest difference over the larger peak of the two arrays.
fn rel(a: &PointVelocities, b: &PointVelocities) -> f64 {
    assert_eq!(a.control.len(), b.control.len());
    assert_eq!(a.bound.len(), b.bound.len());
    let pairs = a
        .control
        .iter()
        .chain(&a.bound)
        .zip(b.control.iter().chain(&b.bound));
    let (mut peak, mut diff) = (0.0f64, 0.0f64);
    for (p, q) in pairs {
        peak = peak.max(p.abs().max_element()).max(q.abs().max_element());
        diff = diff.max((*p - *q).abs().max_element());
    }
    if peak == 0.0 { diff } else { diff / peak }
}

/// Both results at one state; returns the worst error over the arrays.
fn compare(s: &Setup, delcon: &[f64], deldes: &[f64], flow: &Flow) -> Result<f64, String> {
    let circ = gamsum(&s.sol.g0, &s.sol.gd, &s.sol.gg, delcon, deldes, flow);
    let exact = velsum(&s.mats, &circ, s.bodies.as_ref(), flow);
    let fast = velsum_fast(&s.uv, s.bodies.as_ref(), delcon, deldes, flow);
    if fast.bodies != exact.bodies {
        return Err("the bodies' part differs".into());
    }
    let Velocities {
        total,
        unit,
        control,
        design,
        horseshoes,
        horseshoes_unit,
        ..
    } = &exact;
    let mut arrays: Vec<(String, &PointVelocities, &PointVelocities)> = vec![
        ("total".into(), total, &fast.total),
        ("horseshoes".into(), horseshoes, &fast.horseshoes),
    ];
    for u in 0..unit.len() {
        arrays.push((format!("unit {u}"), &unit[u], &fast.unit[u]));
        arrays.push((
            format!("horseshoes unit {u}"),
            &horseshoes_unit[u],
            &fast.horseshoes_unit[u],
        ));
    }
    if (control.len(), design.len()) != (fast.control.len(), fast.design.len()) {
        return Err("control or design count".into());
    }
    for (k, (a, b)) in control.iter().zip(&fast.control).enumerate() {
        arrays.push((format!("control {k}"), a, b));
    }
    for (k, (a, b)) in design.iter().zip(&fast.design).enumerate() {
        arrays.push((format!("design {k}"), a, b));
    }
    let mut worst = 0.0f64;
    for (what, a, b) in arrays {
        let r = rel(a, b);
        if r.is_nan() || r > TOL {
            return Err(format!("{what} off by {r:e} of the peak"));
        }
        worst = worst.max(r);
    }
    Ok(worst)
}

#[test]
fn every_reference_state_matches_velsum() {
    let (mut states, mut samples, mut with_bodies) = (0, 0, 0);
    let mut worst = 0.0f64;
    for name in sample_cases() {
        let Ok(reference) = reference_case(&name) else {
            continue;
        };
        if reference.forces.is_empty() {
            continue;
        }
        let (case, mesh) = load_case(&name);
        let mut setups: HashMap<[u64; 4], Setup> = HashMap::new();
        for (ir, ft) in reference.forces.iter().enumerate() {
            let what = format!("{name} ft-{}", ir + 1);
            let p = printed_point(&case, ft, ir, &what);
            let key = [
                p.mach.to_bits(),
                p.xyz_ref[0].to_bits(),
                p.xyz_ref[1].to_bits(),
                p.xyz_ref[2].to_bits(),
            ];
            let s = setups
                .entry(key)
                .or_insert_with(|| setup(&case.avl, &mesh, p.mach, p.xyz_ref).expect(&what));
            let flow = Flow {
                vinf: vinfab(p.alpha, p.beta).v,
                wrot: p.wrot,
            };
            let deldes = vec![0.0; mesh.n_designs];
            let w = compare(s, &p.delcon, &deldes, &flow).unwrap_or_else(|e| panic!("{what}: {e}"));
            worst = worst.max(w);
            states += 1;
        }
        samples += 1;
        with_bodies += usize::from(!mesh.bodies.is_empty());
    }
    eprintln!("{states} states on {samples} samples ({with_bodies} with bodies), worst {worst:e}");
    assert_eq!(
        (states, samples, with_bodies),
        (89, 55, 9),
        "pin the counts"
    );
}

/// supra: controls and design variables at once.
fn supra() -> &'static (Mesh, Setup) {
    static S: OnceLock<(Mesh, Setup)> = OnceLock::new();
    S.get_or_init(|| {
        let (case, mesh) = load_case("supra");
        assert!(mesh.n_controls > 0 && mesh.n_designs > 0, "supra has both");
        let h = &case.avl.header;
        let s = setup(&case.avl, &mesh, h.mach, h.xyz_ref).unwrap();
        (mesh, s)
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn random_states_match_velsum(
        alpha in -20.0f64..20.0,
        beta in -15.0f64..15.0,
        rates in proptest::array::uniform3(-0.3f64..0.3),
        seed in proptest::collection::vec(-1.0f64..1.0, 32),
    ) {
        let (mesh, s) = supra();
        let dtr = std::f64::consts::PI / 180.0;
        let flow = Flow {
            vinf: vinfab(alpha * dtr, beta * dtr).v,
            wrot: Vec3::new(rates[0], rates[1], rates[2]),
        };
        let delcon: Vec<f64> = (0..mesh.n_controls).map(|k| 20.0 * seed[k % 32]).collect();
        let deldes: Vec<f64> = (0..mesh.n_designs).map(|k| 5.0 * seed[(k + 7) % 32]).collect();
        let r = compare(s, &delcon, &deldes, &flow);
        prop_assert!(r.is_ok(), "{:?}", r);
    }
}

#[test]
fn a_b737_state_takes_under_a_millisecond() {
    if cfg!(debug_assertions) {
        eprintln!("timing is checked in release builds only");
        return;
    }
    let (case, mesh) = load_case("b737");
    let h = &case.avl.header;
    let s = setup(&case.avl, &mesh, h.mach, h.xyz_ref).unwrap();
    let flow = Flow {
        vinf: vinfab(0.05, 0.02).v,
        wrot: Vec3::new(0.01, -0.02, 0.005),
    };
    let delcon: Vec<f64> = (0..mesh.n_controls).map(|k| k as f64 - 1.5).collect();
    let deldes = vec![0.0; mesh.n_designs];
    let mut times: Vec<f64> = (0..21)
        .map(|_| {
            let t = std::time::Instant::now();
            let v = velsum_fast(&s.uv, s.bodies.as_ref(), &delcon, &deldes, &flow);
            let dt = t.elapsed().as_secs_f64();
            std::hint::black_box(v);
            dt
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let t = std::time::Instant::now();
    let circ = gamsum(&s.sol.g0, &s.sol.gd, &s.sol.gg, &delcon, &deldes, &flow);
    std::hint::black_box(velsum(&s.mats, &circ, s.bodies.as_ref(), &flow));
    let exact = t.elapsed().as_secs_f64();
    eprintln!(
        "b737 ({} vortices, {} controls): velsum_fast best {:.3} ms, median {:.3} ms, gamsum + velsum {:.3} ms",
        s.mats.n,
        mesh.n_controls,
        times[0] * 1e3,
        times[10] * 1e3,
        exact * 1e3
    );
    // The 1 ms budget is measured with glibc's math library (Linux);
    // Kaishi agreed on 2026-12-12 that it is enforced there only, since
    // musl's slower libm on a shared runner ran 1.05 to 1.15 ms.
    if volar_testdata::GLIBC_MATH {
        assert!(times[0] < 1e-3, "best {:.3} ms", times[0] * 1e3);
    }
}
