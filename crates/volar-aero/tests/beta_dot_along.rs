//! T1314: beta-dot derivatives with the lags measured along the
//! freestream (`beta_dot_derivatives_along`, `lag_distances_toward`). At
//! alpha = beta = 0 they equal the default (x lags) bit for bit on a
//! generated wing with front and aft fins and on plane. On the generated
//! model every projected lag stays positive at alpha 5, beta 4 degrees,
//! so the chain is linear in the lags: the derivatives equal
//! `vx` times those with x lags plus `vy` times y lags plus `vz` times z
//! lags (`beta_dot_derivatives_with`, `v` the freestream direction) to
//! 1e-12 of the peak. Plane's Cn per beta-hat at alpha 5 degrees is
//! pinned next to the default.

mod common;

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::freestream::vinfab;
use volar_aero::lag::{
    LagDerivatives, LagPair, beta_dot_derivatives, beta_dot_derivatives_along,
    beta_dot_derivatives_with, lag_distances, lag_distances_toward,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.25, 0.0, 0.0];

fn model() -> (AvlFile, Mesh) {
    let src = "Fins\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n6 1.0 12 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
         SURFACE\nFront fin\n8 1.0 16 1.0\nCOMPONENT\n1\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 0 2 1 0\n\
         SURFACE\nAft fin\n6 1.0 8 1.0\nCOMPONENT\n2\n\
         SECTION\n5 0 0.3 0.5 0\nSECTION\n5 0 1.8 0.5 0\n";
    let avl = parse_avl(src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

fn at(alpha_deg: f64, beta_deg: f64, xyz_ref: [f64; 3], n_controls: usize) -> OperatingPoint {
    OperatingPoint {
        alpha: alpha_deg.to_radians(),
        beta: beta_deg.to_radians(),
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
fn at_zero_angles_the_default_bit_for_bit() {
    let (avl, mesh) = model();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let pt = at(0.0, 0.0, XREF, 0);
    let a = beta_dot_derivatives_along(&p, &avl, &mesh, &pt, &[]).unwrap();
    let d = beta_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
    assert_eq!(bits(&a), bits(&d));
    assert!(d.cm[2] != 0.0);
    assert_eq!(
        lag_distances_toward(&mesh, vinfab(0.0, 0.0).v),
        lag_distances(&mesh)
    );
    let (case, mesh) = common::load_case("plane");
    let h = &case.avl.header;
    let p = Prepared::new(&case.avl, &mesh, 0.0, h.xyz_ref, h.xyz_ref).unwrap();
    let pt = at(0.0, 0.0, h.xyz_ref, mesh.n_controls);
    let deldes = vec![0.0; mesh.n_designs];
    let a = beta_dot_derivatives_along(&p, &case.avl, &mesh, &pt, &deldes).unwrap();
    let d = beta_dot_derivatives(&p, &case.avl, &mesh, &pt, &deldes).unwrap();
    assert_eq!(bits(&a), bits(&d));
}

/// `pairs` with each lag replaced by the offset's component `axis`.
fn component(mesh: &Mesh, pairs: &[LagPair], axis: usize) -> Vec<LagPair> {
    pairs
        .iter()
        .map(|q| {
            let (si, sj) = (&mesh.surfaces[q.upstream], &mesh.surfaces[q.downstream]);
            let ni = si.n_span * si.n_chord;
            let nj = sj.n_span * sj.n_chord;
            let distance = (0..nj)
                .flat_map(|k| (0..ni).map(move |m| (k, m)))
                .map(|(k, m)| {
                    mesh.vortices[sj.first_vortex + k].control_point[axis]
                        - mesh.vortices[si.first_vortex + m].center[axis]
                })
                .collect();
            LagPair {
                upstream: q.upstream,
                downstream: q.downstream,
                distance,
            }
        })
        .collect()
}

#[test]
fn the_projection_is_linear_in_the_offsets() {
    let (avl, mesh) = model();
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let x_pairs = lag_distances(&mesh);
    let parts: Vec<Vec<LagPair>> = (0..3).map(|k| component(&mesh, &x_pairs, k)).collect();
    for (a_deg, b_deg) in [(5.0, 0.0), (5.0, 4.0), (10.0, -4.0)] {
        let pt = at(a_deg, b_deg, XREF, 0);
        let v = vinfab(pt.alpha, pt.beta).v;
        // Every projected lag of the model stays positive: no clamping.
        let along = lag_distances_toward(&mesh, v);
        assert_eq!(along.len(), x_pairs.len());
        assert!(along.iter().all(|q| q.distance.iter().all(|d| *d > 0.0)));
        let a = values(&beta_dot_derivatives_along(&p, &avl, &mesh, &pt, &[]).unwrap());
        let d: Vec<[f64; 6]> = parts
            .iter()
            .map(|q| values(&beta_dot_derivatives_with(&p, &avl, &mesh, &pt, &[], q).unwrap()))
            .collect();
        let peak = a.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for k in 0..6 {
            let want = v.x * d[0][k] + v.y * d[1][k] + v.z * d[2][k];
            assert!(
                (a[k] - want).abs() <= 1e-12 * peak,
                "{a_deg}/{b_deg} deg, {k}: {} vs {want}",
                a[k]
            );
        }
        // The default is the x lags.
        let def = beta_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
        assert_eq!(values(&def), d[0]);
    }
}

#[test]
fn plane_at_five_degrees() {
    let (case, mesh) = common::load_case("plane");
    let h = &case.avl.header;
    let p = Prepared::new(&case.avl, &mesh, 0.0, h.xyz_ref, h.xyz_ref).unwrap();
    let deldes = vec![0.0; mesh.n_designs];
    let pt = at(5.0, 0.0, h.xyz_ref, mesh.n_controls);
    let a = beta_dot_derivatives_along(&p, &case.avl, &mesh, &pt, &deldes).unwrap();
    let d = beta_dot_derivatives(&p, &case.avl, &mesh, &pt, &deldes).unwrap();
    let (pd, pa) = PLANE_CN;
    assert!(
        (d.cm[2] - pd).abs() <= 1e-8 * pd.abs(),
        "default {}",
        d.cm[2]
    );
    assert!((a.cm[2] - pa).abs() <= 1e-8 * pa.abs(), "along {}", a.cm[2]);
}

/// Plane's Cn per beta-hat at alpha 5 degrees (default x lags, lags along
/// the flow).
const PLANE_CN: (f64, f64) = (-0.0004299972177936935, -0.0004338438572902255);
