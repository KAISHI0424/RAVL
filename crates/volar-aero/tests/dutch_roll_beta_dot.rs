//! T2674: what the beta-dot terms of the wing-to-fin lag (T1064, the wing's
//! surfaces paired with the fin by name, the alpha-dot terms off) do to the
//! Dutch roll of plane, b737 and supra at their run case 1.
//!
//! In straight flight the airplane yaws against its sideslip, `r = -β̇`, so
//! the yaw equation `Izz ṙ = N_β β + N_r r + N_β̇ β̇` gives the oscillation
//! the extra damping term `N_β̇ / Izz`, half of which moves the root:
//! `Δσ = Cn_β̇ q S b² / (4 V Izz)`, with `Cn_β̇` per `β̇ b / 2V`.
//!
//! Findings:
//! - The damping rises on every sample, by 1.0% to 1.4% of its own size
//!   (plane 1.17%, b737 1.44%, supra 1.01%), and the damping ratio with it.
//! - The estimate is 0.06% under the change on plane, 7.0% over it on b737
//!   and 3.1% on supra, inside the row's 15%.
//! - With the apparent yaw inertia of the air added to `Izz` the b737's
//!   estimate falls 9.6%, to 3.3% under the change; plane's falls 0.1%, to
//!   0.16% under, and supra's 1.7%, to 1.4% over. What is left is the rest of the mode shape: to first
//!   order in the terms' matrix `E` the root moves by `λ wᴴ E v` (`w`, `v`
//!   its left and right eigenvectors), which gives the change to 0.15%.

mod common;

use volar_aero::lag::{lag_distances_named, rate_terms_with};
use volar_aero::modeanim::MODE_ITERATIONS;
use volar_aero::{AxisOptions, Prepared, Session, case_constraints, sys_inputs};
use volar_dyn::eigen::{Mode, eigenmodes, left_modes};
use volar_dyn::lagterms::{rate_matrix, with_rate_terms};
use volar_dyn::names::{ModeInfo, ModeName, mode_infos};
use volar_dyn::sysmat::{NSYS, ip, sysmat};
use volar_io::case::RunFile;

struct Want {
    name: &'static str,
    wings: &'static [&'static str],
    fin: &'static str,
    /// The change of the root's real part, 1/s.
    change: f64,
    /// The estimate over the change, with `Izz` alone and with the
    /// apparent inertia added.
    ratios: [f64; 2],
    /// The damping ratio without and with the terms.
    zeta: [f64; 2],
}

#[test]
fn the_fin_lag_damps_the_dutch_roll_as_estimated() {
    let cases = [
        Want {
            name: "plane",
            wings: &["WING"],
            fin: "FIN",
            change: -2.9066e-3,
            ratios: [0.9994, 0.9984],
            zeta: [0.123067, 0.124517],
        },
        Want {
            name: "b737",
            wings: &["Wing"],
            fin: "Fin",
            change: -4.1995e-3,
            ratios: [1.0700, 0.9674],
            zeta: [0.154209, 0.156439],
        },
        Want {
            name: "supra",
            wings: &["Inner Wing", "Outer Wing"],
            fin: "Fin",
            change: -1.1147e-2,
            ratios: [1.0312, 1.0136],
            zeta: [0.393199, 0.397623],
        },
    ];
    for want in cases {
        let name = want.name;
        let (case, mesh) = common::load_case(name);
        let RunFile::Read { tables, .. } = &case.run else {
            panic!("{name} has a .run file");
        };
        let deldes = vec![0.0; mesh.n_designs];
        let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        let t = Session::new()
            .exec(
                &case.avl,
                &mesh,
                &run,
                &deldes,
                MODE_ITERATIONS,
                AxisOptions::default(),
            )
            .unwrap();
        let unitl = case.mass.as_ref().unwrap().length_unit.value;
        let inp = sys_inputs(&case.avl, &mesh, tables.parval[0], unitl, &t.solution);
        let base = sysmat(&inp).unwrap();
        let p = &t.point;
        let prep = Prepared::new(&case.avl, &mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
        let names: Vec<(&str, &str)> = want.wings.iter().map(|w| (*w, want.fin)).collect();
        let pairs = lag_distances_named(&mesh, &names).unwrap();
        let mut terms = rate_terms_with(&prep, &case.avl, &mesh, p, &deldes, &pairs).unwrap();
        terms.cf_alpha = [0.0; 3];
        terms.cm_alpha = [0.0; 3];

        let vee = inp.parval[ip::VEE];
        let dutch_roll = |a: &[[f64; NSYS]; NSYS]| -> (Vec<Mode>, usize, ModeInfo) {
            let modes = eigenmodes(a, vee, inp.bref, inp.unitl).unwrap();
            let infos = mode_infos(&modes, vee);
            let k = (0..modes.len())
                .find(|&k| infos[k].name == ModeName::DutchRoll && modes[k].value.im > 0.0)
                .unwrap();
            (modes, k, infos[k])
        };
        let (modes, k, before) = dutch_roll(&base.a);
        let with = with_rate_terms(&base, &inp, &terms).unwrap();
        let (after_modes, after_k, after) = dutch_roll(&with.a);
        let root = modes[k].value;
        let change = after_modes[after_k].value.re - root.re;

        // The yaw equation's estimate.
        let (rho, izz) = (inp.parval[ip::RHO], inp.parval[ip::IXX + 2]);
        let (s, b) = (inp.sref * unitl * unitl, inp.bref * unitl);
        let yaw = terms.cm_beta[2] * 0.5 * rho * vee * vee * s * b * b / (4.0 * vee);
        let ratios = [izz, izz + inp.ainer[2][2] * rho].map(|i| yaw / i / change);

        // To first order: the real part of `λ wᴴ E v`.
        let e = rate_matrix(&inp, &terms);
        let left = left_modes(&base.a, &modes).unwrap();
        let (w, v) = (&left[k].vector, &modes[k].vector);
        let (mut re, mut im) = (0.0, 0.0);
        for (row, w) in e.iter().zip(w) {
            for (e, v) in row.iter().zip(v) {
                re += e * (w.re * v.re + w.im * v.im);
                im += e * (w.re * v.im - w.im * v.re);
            }
        }
        let first_order = (root.re * re - root.im * im) / change;

        let zeta = [before.damping_ratio, after.damping_ratio];
        println!(
            "{name:<6} change {change:.5e} ({:.3}%), estimate {ratios:.4?}, first order {first_order:.5}, zeta {zeta:.6?}",
            100.0 * change / root.re
        );
        assert!(terms.cm_beta[2] < 0.0 && change < 0.0, "{name}");
        assert!(zeta[1] > zeta[0], "{name}: {zeta:?}");
        assert!(
            (change / want.change - 1.0).abs() < 1e-4,
            "{name}: {change:e}"
        );
        assert!((ratios[0] - 1.0).abs() < 0.15, "{name}: {ratios:?}");
        assert!((first_order - 1.0).abs() < 1.5e-3, "{name}: {first_order}");
        for k in 0..2 {
            assert!(
                (ratios[k] - want.ratios[k]).abs() < 1e-4,
                "{name}: {ratios:?}"
            );
            assert!((zeta[k] - want.zeta[k]).abs() < 1e-6, "{name}: {zeta:?}");
        }
    }
}
