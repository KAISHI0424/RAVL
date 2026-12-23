//! T757: properties of EXEC's Newton loop. From any reasonable start state
//! the trim of a run case lands on the same state, and re-trimming a
//! converged state takes one iteration whose steps are all below `EPS`.

mod common;

use common::{DTR, load_case};
use proptest::prelude::*;
use volar_aero::{
    AxisOptions, OperatingPoint, RunConstraints, TRIM_EPS, TRIM_ITERATIONS, Trimmed,
    case_constraints, exec,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;

struct Sample {
    case: Case,
    mesh: Mesh,
    run: RunConstraints,
    /// The trim from AVL's start-up state.
    reference: Trimmed,
}

fn trim_parts(case: &Case, mesh: &Mesh, run: &RunConstraints, start: &OperatingPoint) -> Trimmed {
    exec(
        &case.avl,
        mesh,
        &run.icon,
        &run.conval,
        start,
        &vec![0.0; mesh.n_designs],
        TRIM_ITERATIONS,
        AxisOptions::default(),
        run.xyz_ref,
    )
    .unwrap()
}

fn trim(s: &Sample, start: &OperatingPoint) -> Trimmed {
    trim_parts(&s.case, &s.mesh, &s.run, start)
}

fn start(
    run: &RunConstraints,
    alpha: f64,
    beta: f64,
    w: [f64; 3],
    delcon: Vec<f64>,
) -> OperatingPoint {
    OperatingPoint {
        alpha,
        beta,
        wrot: Vec3::new(w[0], w[1], w[2]),
        delcon,
        mach: run.mach,
        xyz_ref: run.xyz_ref,
        cdref: run.cdref,
    }
}

fn sample(name: &str) -> &'static Sample {
    static PLANE: std::sync::OnceLock<Sample> = std::sync::OnceLock::new();
    static B737: std::sync::OnceLock<Sample> = std::sync::OnceLock::new();
    let cell = match name {
        "plane" => &PLANE,
        "b737" => &B737,
        _ => unreachable!(),
    };
    cell.get_or_init(|| {
        let (case, mesh) = load_case(name);
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        let p0 = start(&run, 0.0, 0.0, [0.0; 3], vec![0.0; mesh.n_controls]);
        let reference = trim_parts(&case, &mesh, &run, &p0);
        Sample {
            case,
            mesh,
            run,
            reference,
        }
    })
}

/// The largest difference between two states: angles in radians, rates
/// per unit length, deflections in degrees.
fn distance(a: &OperatingPoint, b: &OperatingPoint) -> f64 {
    let d = [
        a.alpha - b.alpha,
        a.beta - b.beta,
        a.wrot.x - b.wrot.x,
        a.wrot.y - b.wrot.y,
        a.wrot.z - b.wrot.z,
    ];
    d.iter()
        .chain(
            &a.delcon
                .iter()
                .zip(&b.delcon)
                .map(|(x, y)| x - y)
                .collect::<Vec<_>>(),
        )
        .fold(0.0f64, |m, x| m.max(x.abs()))
}

#[test]
fn re_trimming_a_converged_state_takes_one_small_step() {
    for name in ["plane", "b737"] {
        let s = sample(name);
        let again = trim(s, &s.reference.point);
        assert_eq!(again.steps.len(), 1, "{name}");
        let step = &again.steps[0].step;
        // Printed units: degrees for the angles.
        assert!(
            step[0].abs() * DTR < TRIM_EPS && step[1].abs() * DTR < TRIM_EPS,
            "{name}"
        );
        assert!(
            step[2..].iter().all(|x| x.abs() < TRIM_EPS),
            "{name}: {step:?}"
        );
        assert!(distance(&again.point, &s.reference.point) < 1e-10, "{name}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn every_start_lands_on_the_same_trim(
        plane in any::<bool>(),
        alpha in -8.0f64..12.0,
        beta in -4.0f64..4.0,
        w in prop::array::uniform3(-0.02f64..0.02),
        d in prop::collection::vec(-6.0f64..6.0, 8),
    ) {
        let name = if plane { "plane" } else { "b737" };
        let s = sample(name);
        let n = s.mesh.n_controls;
        let p = start(&s.run, alpha * DTR, beta * DTR, w, d[..n].to_vec());
        let t = trim(s, &p);
        let dist = distance(&t.point, &s.reference.point);
        prop_assert!(dist < 1e-10, "{name}: {dist:e} from {p:?}");
        prop_assert!((2..=TRIM_ITERATIONS).contains(&t.steps.len()));
    }
}
