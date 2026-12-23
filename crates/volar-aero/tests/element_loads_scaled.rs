//! T986: element loads at a dynamic pressure. On plane, the scaled loads
//! of each surface sum to `q Sref CF` (and their moment to `q Sref Cref
//! Cm`) to 1e-12 of the largest; the points stay; zero `q` gives zero
//! forces; a negative, NaN or infinite `q` is refused with the exact
//! message.

mod common;

use common::load_case;
use volar_aero::loads::{ElementLoad, ScaleError, element_loads, resultant, scaled};
use volar_aero::{OperatingPoint, Prepared, references};
use volar_geom::Vec3;

#[test]
fn scaled_sums_equal_q_sref_cf() {
    let (case, mesh) = load_case("plane");
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let point = OperatingPoint {
        alpha: 0.07,
        beta: -0.03,
        wrot: Vec3::new(0.01, 0.0, -0.02),
        delcon: vec![1.0; mesh.n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    };
    let sol = prep.solve(&case.avl, &mesh, &point, &[]).unwrap();
    let loads = element_loads(&mesh, &prep.vortex_forces(&mesh, &point, &[]).unwrap());
    let refs = references(h);
    for q in [0.5 * 1.225 * 30.0f64.powi(2), 1.0, 1234.5] {
        let s = scaled(&loads, q).unwrap();
        assert_eq!(s.len(), loads.len());
        for (a, b) in s.iter().zip(&loads) {
            assert_eq!(a.point, b.point);
            assert_eq!(
                (a.surface, a.strip, a.vortex),
                (b.surface, b.strip, b.vortex)
            );
        }
        let mut got = Vec::new();
        let mut want = Vec::new();
        for (i, t) in sol.surfaces.iter().enumerate() {
            let mine: Vec<_> = s.iter().filter(|l| l.surface == i).copied().collect();
            let (f, m) = resultant(&mine, h.xyz_ref);
            got.extend([f.x, f.y, f.z, m.y]);
            let k = q * refs.sref;
            want.extend([k * t.cf.x, k * t.cf.y, k * t.cf.z, k * refs.cref * t.cm.y]);
        }
        let peak = want.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        assert!(peak > 1e-6 * q);
        for (g, w) in got.iter().zip(&want) {
            assert!((g - w).abs() <= 1e-12 * peak, "q {q}: {g:e} vs {w:e}");
        }
    }
    let zero = scaled(&loads, 0.0).unwrap();
    assert!(zero.iter().all(|l| l.force == Vec3::new(0.0, 0.0, 0.0)));
}

#[test]
fn bad_dynamic_pressure_is_refused() {
    let loads = [ElementLoad {
        surface: 0,
        strip: 0,
        vortex: 0,
        point: Vec3::new(1.0, 2.0, 3.0),
        force: Vec3::new(0.1, -0.2, 0.3),
    }];
    assert_eq!(
        scaled(&loads, 2.0).unwrap()[0].force,
        Vec3::new(0.2, -0.4, 0.6)
    );
    for (q, text) in [
        (
            -1.0,
            "dynamic pressure -1 is not a finite number of zero or more",
        ),
        (
            f64::NAN,
            "dynamic pressure NaN is not a finite number of zero or more",
        ),
        (
            f64::INFINITY,
            "dynamic pressure inf is not a finite number of zero or more",
        ),
    ] {
        let e = scaled(&loads, q).unwrap_err();
        assert!(matches!(e, ScaleError::DynamicPressure(_)));
        assert_eq!(e.to_string(), text);
    }
}
