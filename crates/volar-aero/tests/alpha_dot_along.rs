//! T1313: alpha-dot derivatives with the lags measured along the
//! freestream (`alpha_dot_derivatives_along`). At alpha 0 they equal the
//! default (x lags) bit for bit on a generated wing and tail and on
//! plane. On the generated model (tail 0.3 above the wing, every lag
//! positive) the chain is linear in the lags, so at 5 and 10 degrees the
//! derivatives equal cos(alpha) times those with x lags plus sin(alpha)
//! times those with z lags (each from `alpha_dot_derivatives_with` at the
//! same point) to 1e-12 of the peak. Plane's Cm per alpha-hat at 5 and
//! 10 degrees is pinned next to the default.

mod common;

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::lag::{
    LagDerivatives, LagPair, alpha_dot_derivatives, alpha_dot_derivatives_along,
    alpha_dot_derivatives_with, lag_distances,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.25, 0.0, 0.0];

fn model() -> (AvlFile, Mesh) {
    let src = "Wing and tail\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n8 1.0 16 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
         SURFACE\nTail\n6 1.0 8 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
         SECTION\n4 0 0.3 0.5 0\nSECTION\n4 1.5 0.3 0.5 0\n";
    let avl = parse_avl(src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

fn at(alpha_deg: f64, xyz_ref: [f64; 3], n_controls: usize) -> OperatingPoint {
    OperatingPoint {
        alpha: alpha_deg.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; n_controls],
        mach: 0.0,
        xyz_ref,
        cdref: 0.0,
    }
}

fn values(d: &LagDerivatives) -> [f64; 6] {
    [d.cf[0], d.cf[1], d.cf[2], d.cm[0], d.cm[1], d.cm[2]]
}

fn bits(d: &LagDerivatives) -> Vec<u64> {
    values(d).iter().map(|x| x.to_bits()).collect()
}

#[test]
fn at_alpha_zero_the_default_bit_for_bit() {
    let (avl, mesh) = model();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let pt = at(0.0, XREF, 0);
    let a = alpha_dot_derivatives_along(&p, &avl, &mesh, &pt, &[]).unwrap();
    let d = alpha_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
    assert_eq!(bits(&a), bits(&d));
    assert!(d.cm[1] != 0.0);
    let (case, mesh) = common::load_case("plane");
    let h = &case.avl.header;
    let p = Prepared::new(&case.avl, &mesh, 0.0, h.xyz_ref, h.xyz_ref).unwrap();
    let pt = at(0.0, h.xyz_ref, mesh.n_controls);
    let deldes = vec![0.0; mesh.n_designs];
    let a = alpha_dot_derivatives_along(&p, &case.avl, &mesh, &pt, &deldes).unwrap();
    let d = alpha_dot_derivatives(&p, &case.avl, &mesh, &pt, &deldes).unwrap();
    assert_eq!(bits(&a), bits(&d));
}

#[test]
fn the_projection_is_cos_x_plus_sin_z() {
    let (avl, mesh) = model();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let x_pairs = lag_distances(&mesh);
    assert!(x_pairs.iter().all(|q| q.distance.iter().all(|d| *d > 0.0)));
    // The same pairs with the z offsets (tail control point minus wing
    // bound-leg midpoint) as lags.
    let z_pairs: Vec<LagPair> = x_pairs
        .iter()
        .map(|q| {
            let (si, sj) = (&mesh.surfaces[q.upstream], &mesh.surfaces[q.downstream]);
            let ni = si.n_span * si.n_chord;
            let nj = sj.n_span * sj.n_chord;
            let distance = (0..nj)
                .flat_map(|k| (0..ni).map(move |m| (k, m)))
                .map(|(k, m)| {
                    mesh.vortices[sj.first_vortex + k].control_point.z
                        - mesh.vortices[si.first_vortex + m].center.z
                })
                .collect();
            LagPair {
                upstream: q.upstream,
                downstream: q.downstream,
                distance,
            }
        })
        .collect();
    for deg in [5.0, 10.0] {
        let pt = at(deg, XREF, 0);
        let a = values(&alpha_dot_derivatives_along(&p, &avl, &mesh, &pt, &[]).unwrap());
        let dx = values(&alpha_dot_derivatives_with(&p, &avl, &mesh, &pt, &[], &x_pairs).unwrap());
        let dz = values(&alpha_dot_derivatives_with(&p, &avl, &mesh, &pt, &[], &z_pairs).unwrap());
        let (s, c) = f64::to_radians(deg).sin_cos();
        let peak = a.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        for k in 0..6 {
            let want = c * dx[k] + s * dz[k];
            assert!(
                (a[k] - want).abs() <= 1e-12 * peak,
                "{deg} deg, {k}: {} vs {want}",
                a[k]
            );
        }
        // The default (x lags) is `dx` itself.
        let d = alpha_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
        assert_eq!(values(&d), dx);
    }
}

#[test]
fn plane_at_five_and_ten_degrees() {
    let (case, mesh) = common::load_case("plane");
    let h = &case.avl.header;
    let p = Prepared::new(&case.avl, &mesh, 0.0, h.xyz_ref, h.xyz_ref).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let mut out = Vec::new();
    for deg in [5.0, 10.0] {
        let pt = at(deg, h.xyz_ref, mesh.n_controls);
        let a = alpha_dot_derivatives_along(&p, &case.avl, &mesh, &pt, &deldes).unwrap();
        let d = alpha_dot_derivatives(&p, &case.avl, &mesh, &pt, &deldes).unwrap();
        out.push((deg, d.cm[1], a.cm[1]));
    }
    let pinned = PLANE_CM;
    for ((deg, d, a), (pd, pa)) in out.iter().zip(pinned) {
        assert!((d - pd).abs() <= 1e-9 * pd.abs(), "{deg}: default {d}");
        assert!((a - pa).abs() <= 1e-9 * pa.abs(), "{deg}: along {a}");
    }
}

/// Plane's Cm per alpha-hat (default x lags, lags along the flow) at 5
/// and 10 degrees.
const PLANE_CM: [(f64, f64); 2] = [
    (-7.187714852817279, -7.226922128327491),
    (-7.01474603123861, -7.037599581302682),
];
