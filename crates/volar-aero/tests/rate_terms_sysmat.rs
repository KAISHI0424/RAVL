//! T1024 (plan A6): alpha-dot and beta-dot terms in the state-space
//! system. With zero rate terms `with_rate_terms` returns SYSMAT's
//! system bit for bit; with plane's lag derivatives (run case 1, trimmed)
//! the short period's damping rises, and the change of its eigenvalue
//! equals the first-order estimate from the rate terms (`dA = E A`, the
//! first term of `(I - E)^-1 A - A`, through left and right eigenvectors)
//! to 2 % in its real part (the damping).

// Matrix products read best with index loops.
#![allow(clippy::needless_range_loop)]

mod common;

use common::load_case;
use volar_aero::lag::rate_terms;
use volar_aero::{AxisOptions, Prepared, Session, TRIM_ITERATIONS, case_constraints, sys_inputs};
use volar_dyn::eigen::{eigenmodes, eigenvalue_change, left_modes};
use volar_dyn::lagterms::{RateTerms, rate_matrix, with_rate_terms};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{NSYS, ip, je, sysmat};
use volar_io::case::RunFile;
use volar_io::mass::read_mass_file;
use volar_testdata::runs_dir;

struct Case {
    inputs: volar_dyn::sysmat::SysInputs,
    terms: RateTerms,
}

fn plane_case(ir: usize) -> Case {
    let name = "plane";
    let (case, mesh) = load_case(name);
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("{name} has a .run file");
    };
    let deldes = vec![0.0; mesh.n_designs];
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, ir).unwrap();
    let trimmed = Session::new()
        .exec(
            &case.avl,
            &mesh,
            &run,
            &deldes,
            TRIM_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap();
    let mass = read_mass_file(&runs_dir().join(format!("{name}.mass"))).unwrap();
    let inputs = sys_inputs(
        &case.avl,
        &mesh,
        tables.parval[ir],
        mass.length_unit.value,
        &trimmed.solution,
    );
    let pt = &trimmed.point;
    let p = Prepared::new(&case.avl, &mesh, pt.mach, pt.xyz_ref, pt.xyz_ref).unwrap();
    let terms = rate_terms(&p, &case.avl, &mesh, pt, &deldes).unwrap();
    Case { inputs, terms }
}

#[test]
fn zero_rate_terms_leave_sysmat_bit_for_bit() {
    let c = plane_case(0);
    let ss = sysmat(&c.inputs).unwrap();
    let zero = RateTerms {
        cf_alpha: [0.0; 3],
        cm_alpha: [0.0; 3],
        cf_beta: [0.0; 3],
        cm_beta: [0.0; 3],
        ..c.terms
    };
    assert_eq!(rate_matrix(&c.inputs, &zero), [[0.0; NSYS]; NSYS]);
    let out = with_rate_terms(&ss, &c.inputs, &zero).unwrap();
    assert_eq!(out, ss);
}

#[test]
fn rate_terms_sit_in_the_speed_columns_only() {
    let c = plane_case(0);
    let e = rate_matrix(&c.inputs, &c.terms);
    let speed = [je::U, je::V, je::W];
    let accel = [je::U, je::V, je::W, je::P, je::Q, je::R];
    for (i, row) in e.iter().enumerate() {
        for (j, &x) in row.iter().enumerate() {
            if !(accel.contains(&i) && speed.contains(&j)) {
                assert_eq!(x, 0.0, "E[{i}][{j}]");
            }
        }
    }
    // Pitch: Cm per alpha-hat < 0 (alpha-dot adds pitch damping); w is
    // the body's speed along z (up), which lowers alpha, so M_wdot > 0.
    // Plane is symmetric, so w' makes no yawing or rolling moment.
    assert!(c.terms.cm_alpha[1] < 0.0, "{:?}", c.terms);
    assert!(e[je::Q][je::W] > 0.0, "M_wdot {}", e[je::Q][je::W]);
    let peak = e.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
    for (i, j) in [
        (je::P, je::W),
        (je::R, je::W),
        (je::V, je::W),
        (je::Q, je::V),
    ] {
        assert!(e[i][j].abs() <= 1e-12 * peak, "E[{i}][{j}] {}", e[i][j]);
    }
}

#[test]
fn short_period_damping_rises_as_the_first_order_estimate() {
    let c = plane_case(0);
    let vee = c.inputs.parval[ip::VEE];
    let (bref, unitl) = (c.inputs.bref, c.inputs.unitl);
    let ss = sysmat(&c.inputs).unwrap();
    let with = with_rate_terms(&ss, &c.inputs, &c.terms).unwrap();
    let before = eigenmodes(&ss.a, vee, bref, unitl).unwrap();
    let after = eigenmodes(&with.a, vee, bref, unitl).unwrap();
    let sp = |modes: &[volar_dyn::eigen::Mode]| {
        let infos = mode_infos(modes, vee);
        (0..modes.len())
            .filter(|&k| infos[k].name == ModeName::ShortPeriod && modes[k].value.im >= 0.0)
            .max_by(|&a, &b| modes[a].value.im.total_cmp(&modes[b].value.im))
            .expect("a short period")
    };
    let (kb, ka) = (sp(&before), sp(&after));
    let (lb, la) = (before[kb].value, after[ka].value);

    // dA = E A, the first-order part of (I - E)^-1 A - A.
    let e = rate_matrix(&c.inputs, &c.terms);
    let mut da = [[0.0; NSYS]; NSYS];
    for i in 0..NSYS {
        for j in 0..NSYS {
            da[i][j] = (0..NSYS).map(|k| e[i][k] * ss.a[k][j]).sum();
        }
    }
    let left = left_modes(&ss.a, &before).unwrap();
    let est = eigenvalue_change(&before[kb], &left[kb], &da);
    let (dre, dim) = (la.re - lb.re, la.im - lb.im);
    eprintln!(
        "short period {lb:?} -> {la:?}: change ({dre:.5}, {dim:.5}), first-order ({:.5}, {:.5})",
        est.re, est.im
    );
    assert!(dre < 0.0, "damping rises: {lb:?} -> {la:?}");
    // The damping change (real part) to 2 %; the frequency change, where
    // the second-order terms are larger (E is ~7 % of the mass here), to
    // 10 % (measured 1.2 % and 5.5 %).
    assert!(
        (dre - est.re).abs() <= 0.02 * est.re.abs(),
        "{dre} vs {est:?}"
    );
    assert!(
        (dim - est.im).abs() <= 0.10 * est.im.abs(),
        "{dim} vs {est:?}"
    );

    // The system solves (I - E) A' = A exactly (to round-off).
    let peak = ss.a.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs()));
    for i in 0..NSYS {
        for j in 0..NSYS {
            let lhs = with.a[i][j] - (0..NSYS).map(|k| e[i][k] * with.a[k][j]).sum::<f64>();
            assert!((lhs - ss.a[i][j]).abs() <= 1e-13 * peak, "A[{i}][{j}]");
        }
    }
}
