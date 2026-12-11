//! T1121: sweep-corrected section coefficients (simple sweep theory,
//! `PolarSetup::swept`). On an unswept rectangular wing the swept setup
//! solves bit for bit as the plain one (every cosine is 1); on a wing of
//! 30 degrees quarter-chord sweep each strip's cd and cm are the polar's
//! at `cl / cos^2` times `cos^2`, checked against the lookups by hand
//! (bit for bit through `solve_with_polar_moments`, and each asked cd to
//! 1e-12 of the hand formula), and the solve differs from the plain one.

use ravl_aero::exec::{OperatingPoint, Prepared};
use ravl_aero::polar::{
    PolarSetup, SpanPolars, lookup, quarter_chord_sweep_cos, solve_with_polar_setup, strip_lookup,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;
use ravl_io::polar::read_polar_csv;

const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   1e6,0,-6,-0.5,0.012,-0.02\n1e6,0,0,0.1,0.008,-0.04\n\
                   1e6,0,6,0.7,0.011,-0.05\n1e6,0,14,1.3,0.030,-0.06\n";

fn wing(x_tip: f64) -> String {
    format!(
        "Swept\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n4 1.0 10 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n{x_tip} 4 0 1 0\n"
    )
}

fn at(alpha: f64) -> OperatingPoint {
    OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref: [0.25, 0.0, 0.0],
        cdref: 0.0,
    }
}

fn polars() -> SpanPolars {
    SpanPolars {
        tables: vec![read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0); 2]],
    }
}

#[test]
fn unswept_wing_is_unchanged() {
    let file = parse_avl(&wing(0.0)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let polars = polars();
    let plain = PolarSetup::new(&polars, &file).unwrap();
    let swept = PolarSetup::new(&polars, &file).unwrap().swept(&mesh);
    assert!(swept.sweep_cos.as_ref().unwrap().iter().all(|&c| c == 1.0));
    let re = vec![1e6; mesh.strips.len()];
    for alpha in [0.0, 0.05, 0.12] {
        let a = solve_with_polar_setup(&p, &file, &mesh, &at(alpha), &[], Some(&plain), &re);
        let b = solve_with_polar_setup(&p, &file, &mesh, &at(alpha), &[], Some(&swept), &re);
        assert_eq!(a, b, "alpha {alpha}");
    }
}

#[test]
fn swept_wing_uses_the_normal_section_coefficients() {
    // Quarter-chord line at 30 degrees: tip leading edge 4 tan 30 aft.
    let tan30 = 30f64.to_radians().tan();
    let file = parse_avl(&wing(4.0 * tan30)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let polars = polars();
    let plain = PolarSetup::new(&polars, &file).unwrap();
    let swept = PolarSetup::new(&polars, &file).unwrap().swept(&mesh);
    let cos = swept.sweep_cos.clone().unwrap();
    let cos30 = 30f64.to_radians().cos();
    for (j, &c) in cos.iter().enumerate() {
        assert!((c - cos30).abs() < 1e-12, "strip {j}: {c}");
        assert_eq!(c, quarter_chord_sweep_cos(&mesh.strips[j]));
    }
    let n = mesh.strips.len();
    let re = vec![1e6; n];
    let w = &plain.weights;
    let asked = std::cell::RefCell::new(vec![None; n]);
    let hand = |j: usize, cl: f64| {
        let c2 = cos[j] * cos[j];
        strip_lookup(&polars, &w[j], cl / c2, 1e6, 0.0).map(|s| (s.cd * c2, s.cm * c2, s))
    };
    let drag = |j: usize, cl: f64| {
        let r = hand(j, cl);
        asked.borrow_mut()[j] = r.map(|(cd, _, _)| (cl, cd));
        r.map(|(cd, _, s)| (cd, s.dcd_dcl))
    };
    let moment = |j: usize, cl: f64| hand(j, cl).map(|(_, cm, s)| (cm, s.dcm_dcl));
    for alpha in [0.02, 0.1] {
        let want = p
            .solve_with_polar_moments(&file, &mesh, &at(alpha), &[], &drag, &moment)
            .unwrap();
        let got =
            solve_with_polar_setup(&p, &file, &mesh, &at(alpha), &[], Some(&swept), &re).unwrap();
        assert_eq!(got, want, "alpha {alpha}");
        // Each strip's last asked cd against the formula from `lookup`
        // (both sections share the table: no blending).
        for (j, a) in asked.borrow().iter().enumerate() {
            let (cl, cd) = a.expect("every strip has a polar");
            let c2 = cos[j] * cos[j];
            let formula = lookup(&polars.tables[0], cl / c2, 1e6, 0.0).cd * c2;
            assert!((cd - formula).abs() <= 1e-12 * formula.abs(), "strip {j}");
        }
        let base =
            solve_with_polar_setup(&p, &file, &mesh, &at(alpha), &[], Some(&plain), &re).unwrap();
        assert_ne!(got.totals.cdv, base.totals.cdv, "alpha {alpha}");
    }
}

#[test]
#[should_panic(expected = "one sweep cosine per strip")]
fn a_short_cosine_list_panics() {
    let file = parse_avl(&wing(0.0)).unwrap();
    let mesh = Mesh::from_avl(&file, std::path::Path::new("."), false).unwrap();
    let xyz = [0.25, 0.0, 0.0];
    let p = Prepared::new(&file, &mesh, 0.0, xyz, xyz).unwrap();
    let polars = polars();
    let mut setup = PolarSetup::new(&polars, &file).unwrap();
    setup.sweep_cos = Some(vec![1.0; 3]);
    let re = vec![1e6; mesh.strips.len()];
    let _ = solve_with_polar_setup(&p, &file, &mesh, &at(0.0), &[], Some(&setup), &re);
}
