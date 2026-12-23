//! T1320: the lag-axis comparison table of docs/dynamics.md. For plane,
//! b737 and supra at alpha 0, 5 and 10 degrees (beta 0, no rotation, the
//! .avl file's Mach number and reference point, controls at zero): Cm per
//! alpha-hat and Cn per beta-hat with x lags and with lags along the
//! freestream. At 0 degrees the two equal bit for bit; every number is
//! pinned (1e-8 relative), and the page prints each to 4 significant
//! digits.

mod common;

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::lag::{
    alpha_dot_derivatives, alpha_dot_derivatives_along, beta_dot_derivatives,
    beta_dot_derivatives_along,
};
use volar_geom::Vec3;

/// [Cm_ad x, Cm_ad along, Cn_bd x, Cn_bd along] per sample and angle.
fn rows() -> Vec<(&'static str, f64, [f64; 4])> {
    let mut out = Vec::new();
    for name in ["plane", "b737", "supra"] {
        let (case, mesh) = common::load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        for deg in [0.0, 5.0, 10.0] {
            let p = OperatingPoint {
                alpha: f64::to_radians(deg),
                beta: 0.0,
                wrot: Vec3::ZERO,
                delcon: vec![0.0; mesh.n_controls],
                mach: h.mach,
                xyz_ref: h.xyz_ref,
                cdref: h.cdp_used(),
            };
            let f = &case.avl;
            let ax = alpha_dot_derivatives(&prep, f, &mesh, &p, &deldes).unwrap();
            let aa = alpha_dot_derivatives_along(&prep, f, &mesh, &p, &deldes).unwrap();
            let bx = beta_dot_derivatives(&prep, f, &mesh, &p, &deldes).unwrap();
            let ba = beta_dot_derivatives_along(&prep, f, &mesh, &p, &deldes).unwrap();
            out.push((name, deg, [ax.cm[1], aa.cm[1], bx.cm[2], ba.cm[2]]));
        }
    }
    out
}

#[test]
fn the_table_is_pinned_and_on_the_page() {
    let rows = rows();
    let page = std::fs::read_to_string(volar_testdata::workspace_root().join("docs/dynamics.md"))
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(rows.len(), PINNED.len());
    for ((name, deg, v), (pn, pd, pv)) in rows.iter().zip(PINNED) {
        assert_eq!((*name, *deg), (pn, pd));
        if *deg == 0.0 {
            assert_eq!(v[0].to_bits(), v[1].to_bits(), "{name}");
            assert_eq!(v[2].to_bits(), v[3].to_bits(), "{name}");
        }
        for k in 0..4 {
            assert!(
                (v[k] - pv[k]).abs() <= 1e-8 * pv[k].abs(),
                "{name} {deg} {k}: {}",
                v[k]
            );
        }
        let line = format!(
            "| {name} | {deg} | {:.4e} | {:.4e} | {:.4e} | {:.4e} |",
            v[0], v[1], v[2], v[3]
        );
        assert!(page.contains(&line), "{line}");
    }
    assert!(page.contains("crates/volar-aero/tests/lag_axis_table.rs"));
}

const PINNED: [(&str, f64, [f64; 4]); 9] = [
    (
        "plane",
        0.0,
        [
            -7.2520378525998055,
            -7.2520378525998055,
            -0.00044345782531755824,
            -0.00044345782531755824,
        ],
    ),
    (
        "plane",
        5.0,
        [
            -7.187714852817279,
            -7.226922128327491,
            -0.0004299972177936935,
            -0.0004338438572902255,
        ],
    ),
    (
        "plane",
        10.0,
        [
            -7.01474603123861,
            -7.037599581302682,
            -0.00041326407180299974,
            -0.00041817566854428776,
        ],
    ),
    ("b737", 0.0, [0.0, 0.0, 0.0, 0.0]),
    ("b737", 5.0, [0.0, 0.0, 0.0, 0.0]),
    ("b737", 10.0, [0.0, 0.0, 0.0, 0.0]),
    (
        "supra",
        0.0,
        [
            -4.0200782760251785,
            -4.0200782760251785,
            -0.0007181058230996683,
            -0.0007181058230996683,
        ],
    ),
    (
        "supra",
        5.0,
        [
            -3.9746387588302925,
            -3.9933452942997043,
            -0.0007098949967427252,
            -0.0007149732415695905,
        ],
    ),
    (
        "supra",
        10.0,
        [
            -3.86945530123698,
            -3.8762788378441866,
            -0.0006962814408142515,
            -0.000700954864258941,
        ],
    ),
];
