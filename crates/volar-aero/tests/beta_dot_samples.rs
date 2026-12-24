//! T1064: the beta-dot derivatives of AVL's samples with a fin (plane, b737
//! and supra) against the fin-lag estimate from each sample's own lattice.
//!
//! The wing's sidewash per unit sideslip at the fin
//! ([`surface_normalwash`], the wing's surfaces only) reaches the fin
//! `l / V` late, so `Cn_βdot ≈ Cn_β,fin (∂σ/∂β) 2 l / b` per
//! `β̇ b / 2V`, with `Cn_β,fin` the airplane's yawing moment from unit
//! sideslip at the fin alone, `∂σ/∂β` the part of it the wing's sidewash
//! takes away, and one lag `l` from the wing's mean quarter chord to the
//! fin's. VOLAR ([`beta_dot_derivatives_with`]) gives every vortex of the
//! wing its own lag. Pairs by name, because b737 has all its surfaces in
//! one `COMPONENT`.
//!
//! Findings, at α 0, 2° and 5°, Mach 0:
//! - The wing takes away 1.65% (plane), 1.92% (b737) and 2.07% (supra) of
//!   the fin's sideslip.
//! - VOLAR is 3%, 11% and 8% above the estimate in `Cn` and in `CY` (the
//!   row's 30% holds): the wing's inboard vortices lie ahead of its mean
//!   quarter chord.
//! - The sign adds yaw damping: yawing at rate r in straight flight changes
//!   the sideslip at the same rate, and `Cn_βdot` has the sign of the
//!   airplane's own yaw damping `Cn_r`, of which it is 1.3% to 2.2%.
//! - The `COMPONENT` rule also lags the stabilizer (and supra's outer wing
//!   behind its inner one), which takes 7% to 16% off `Cn_βdot`; on b737 it
//!   finds no pair.

use volar_aero::exec::{OperatingPoint, Prepared, references};
use volar_aero::lag::{
    beta_dot_derivatives, beta_dot_derivatives_with, lag_distances_named, surface_normalwash,
    surfaces_named,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_testdata::runs_dir;

/// The area-weighted mean x of the quarter chords of the surfaces `ids`.
fn mean_quarter_chord(mesh: &Mesh, ids: &[usize]) -> f64 {
    let (mut area, mut moment) = (0.0, 0.0);
    for &i in ids {
        let s = &mesh.surfaces[i];
        for strip in &mesh.strips[s.first_strip..s.first_strip + s.n_span] {
            let a = strip.chord * strip.width;
            area += a;
            moment += a * (strip.le.x + 0.25 * strip.chord);
        }
    }
    moment / area
}

#[test]
fn beta_dot_against_the_fin_lag_of_each_sample() {
    // (sample, wing surfaces, fin, lag l, per α: [∂σ/∂β, Cn over the
    // estimate, CY over the estimate, Cn_βdot, Cn_βdot with the COMPONENT
    // rule's pairs, Cn_r])
    let cases = [
        (
            "plane",
            &["WING"][..],
            "FIN",
            6.0,
            [
                [0.01651, 1.0289, 1.0289, -4.792e-4, -4.435e-4, -0.030168],
                [0.01651, 1.0289, 1.0289, -4.809e-4, -4.385e-4, -0.029045],
                [0.01652, 1.0289, 1.0289, -4.824e-4, -4.300e-4, -0.027294],
            ],
        ),
        (
            "b737",
            &["Wing"],
            "Fin",
            48.8717,
            [
                [0.01923, 1.1132, 1.1010, -6.5052e-3, 0.0, -0.494968],
                [0.01924, 1.1134, 1.1014, -6.4925e-3, 0.0, -0.490192],
                [0.01924, 1.1137, 1.1020, -6.4587e-3, 0.0, -0.481909],
            ],
        ),
        (
            "supra",
            &["Inner Wing", "Outer Wing"],
            "Fin",
            42.2163,
            [
                [0.02072, 1.0818, 1.0797, -8.449e-4, -7.181e-4, -0.040144],
                [0.02072, 1.0818, 1.0797, -8.455e-4, -7.155e-4, -0.039204],
                [0.02071, 1.0819, 1.0798, -8.444e-4, -7.099e-4, -0.037703],
            ],
        ),
    ];
    println!("sample   a   l        dsigma   Cn/est  CY/est  Cn_bdot    default    Cn_r");
    for (name, wings, fin, want_lag, rows) in cases {
        let text = std::fs::read_to_string(runs_dir().join(format!("{name}.avl"))).unwrap();
        let avl = parse_avl(&text).unwrap();
        let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
        let xyz_ref = avl.header.xyz_ref;
        let p = Prepared::new(&avl, &mesh, 0.0, xyz_ref, xyz_ref).unwrap();
        let bref = references(&avl.header).bref;
        let design = vec![0.0; avl.design_names().len()];
        let fins = surfaces_named(&mesh, fin);
        let ups: Vec<usize> = wings
            .iter()
            .flat_map(|w| surfaces_named(&mesh, w))
            .collect();
        let names: Vec<(&str, &str)> = wings.iter().map(|w| (*w, fin)).collect();
        let pairs = lag_distances_named(&mesh, &names).unwrap();
        assert_eq!(pairs.len(), ups.len() * fins.len());
        let lag = mean_quarter_chord(&mesh, &fins) - mean_quarter_chord(&mesh, &ups);
        assert!((lag - want_lag).abs() < 1e-4, "{name}: {lag}");
        let n = mesh.vortices.len();
        let on_fin: Vec<bool> = (0..n)
            .map(|k| {
                fins.iter().any(|&j| {
                    let s = &mesh.surfaces[j];
                    (s.first_vortex..s.first_vortex + s.n_span * s.n_chord).contains(&k)
                })
            })
            .collect();
        for (alpha, want) in [0.0_f64, 2.0, 5.0].into_iter().zip(rows) {
            let point = OperatingPoint {
                alpha: alpha.to_radians(),
                beta: 0.0,
                wrot: Vec3::ZERO,
                delcon: vec![0.0; avl.control_names().len()],
                mach: 0.0,
                xyz_ref,
                cdref: 0.0,
            };
            let d = beta_dot_derivatives_with(&p, &avl, &mesh, &point, &design, &pairs).unwrap();
            let default = beta_dot_derivatives(&p, &avl, &mesh, &point, &design).unwrap();
            // (CY, Cn) of the circulation that cancels a normalwash.
            let loads = |wash: &[f64]| {
                let rhs: Vec<f64> = wash.iter().map(|w| -w).collect();
                let gam = p.lu().solve(&rhs).unwrap();
                let (cf, cm) = p
                    .circulation_coefficients(&avl, &mesh, &point, &design, &gam)
                    .unwrap();
                [cf[1], cm[2]]
            };
            // Unit sideslip is the onset -y; the wing's sidewash is what the
            // circulation it raises induces at the fin.
            let onset: Vec<f64> = (0..n)
                .map(|k| {
                    if on_fin[k] {
                        -mesh.vortices[k].normal_control.y
                    } else {
                        0.0
                    }
                })
                .collect();
            let gu = p.unit_gammas_at(&point, &design);
            let gam_beta: Vec<f64> = gu[1].iter().map(|g| -g).collect();
            let parts = surface_normalwash(&mesh, p.aic(), &gam_beta);
            let wash: Vec<f64> = (0..n)
                .map(|k| {
                    if on_fin[k] {
                        ups.iter().map(|&i| parts[i][k]).sum()
                    } else {
                        0.0
                    }
                })
                .collect();
            let (fin_beta, washed) = (loads(&onset), loads(&wash));
            let dsigma = -washed[1] / fin_beta[1];
            let estimate = [0, 1].map(|i| -washed[i] * 2.0 * lag / bref);
            let ratio = [d.cf[1] / estimate[0], d.cm[2] / estimate[1]];
            // The airplane's yaw damping per r b / 2V, geometry axes.
            let s = p.solve(&avl, &mesh, &point, &design).unwrap();
            let cn_r = s.totals.derivs.u[5].cm.z * 2.0 / bref;
            println!(
                "{name:<7} {alpha}  {lag:8.4}  {dsigma:.5}  {:.4}  {:.4}  {:.7} {:.7} {cn_r:.6}",
                ratio[1], ratio[0], d.cm[2], default.cm[2]
            );
            let got = [dsigma, ratio[1], ratio[0], d.cm[2], default.cm[2], cn_r];
            let tol = [1e-5, 1e-4, 1e-4, 1e-7, 1e-7, 1e-6];
            for ((g, w), t) in got.iter().zip(want).zip(tol) {
                assert!((g - w).abs() < t, "{name} at {alpha}: {got:?}");
            }
            // The row's 30%, and the sign that adds to the yaw damping.
            assert!(ratio.iter().all(|r| (r - 1.0).abs() < 0.3), "{ratio:?}");
            assert!(cn_r < 0.0 && d.cm[2] < 0.0, "{name} at {alpha}: {got:?}");
        }
    }
}
