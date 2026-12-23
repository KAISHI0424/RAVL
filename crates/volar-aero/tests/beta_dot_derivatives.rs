//! T1023 (plan A5): beta-dot derivatives from the sidewash lag.
//! A model symmetric in y gives no lateral alpha-dot terms and no
//! longitudinal beta-dot terms (1e-15); Cn per
//! beta-hat of a model with a forward and an aft fin is within 15 % of
//! the fin-lag estimate 2 a_F V_V (l_F / b) d(sigma)/d(beta), with
//! d(sigma)/d(beta) from the same lattice and a_F from the fin alone.

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::lag::{
    alpha_dot_derivatives, beta_dot_derivatives, lag_distances, lag_gamma, surface_normalwash,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_testdata::runs_dir;

const XREF: [f64; 3] = [0.25, 0.0, 0.0];
const BREF: f64 = 8.0;

fn mesh_of(src: &str) -> (AvlFile, Mesh) {
    let avl = parse_avl(src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

/// Wing (chord 1, half span 4, component 1), tail (component 2) and a
/// fin on the tail (component 2), all at alpha 0 with dihedral `dih`
/// on the wing so that its sidewash is not zero.
fn symmetric_model(dih: f64) -> (AvlFile, Mesh) {
    mesh_of(&format!(
        "Symmetric\n0.0\n0 0 0.0\n8.0 1.0 {BREF}\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n6 1.0 12 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 2\nSECTION\n0 4 {dih} 1 2\n\
         SURFACE\nTail\n4 1.0 6 1.0\nCOMPONENT\n2\nYDUPLICATE\n0.0\n\
         SECTION\n4 0 0.3 0.5 0\nSECTION\n4 1.5 0.3 0.5 0\n\
         SURFACE\nFin\n4 1.0 6 1.0\nCOMPONENT\n2\n\
         SECTION\n4 0 0.3 0.5 0\nSECTION\n4.2 0 1.5 0.4 0\n"
    ))
}

/// A forward fin (chord 1, height 2, component 1) and an aft fin
/// (chord 0.5, height 1.5, component 2) at x `fin_x`, plus a wing in
/// component 1 for the references (flat, so it makes no sidewash).
fn fins_model(fin_x: f64) -> (AvlFile, Mesh) {
    mesh_of(&format!(
        "Fins\n0.0\n0 0 0.0\n8.0 1.0 {BREF}\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n6 1.0 12 1.0\nCOMPONENT\n1\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
         SURFACE\nFront fin\n8 1.0 16 1.0\nCOMPONENT\n1\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 0 2 1 0\n\
         SURFACE\nAft fin\n6 1.0 8 1.0\nCOMPONENT\n2\n\
         SECTION\n{fin_x} 0 0.3 0.5 0\nSECTION\n{fin_x} 0 1.8 0.5 0\n"
    ))
}

fn fin_alone(x: f64) -> (AvlFile, Mesh) {
    mesh_of(&format!(
        "Fin\n0.0\n0 0 0.0\n0.75 0.5 1.5\n{} 0.0 1.05\n0.0\n\
         SURFACE\nAft fin\n6 1.0 8 1.0\n\
         SECTION\n{x} 0 0.3 0.5 0\nSECTION\n{x} 0 1.8 0.5 0\n",
        x + 0.125
    ))
}

fn level(xyz_ref: [f64; 3]) -> OperatingPoint {
    OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach: 0.0,
        xyz_ref,
        cdref: 0.0,
    }
}

#[test]
fn symmetric_model_separates_longitudinal_and_lateral() {
    for dih in [0.0, 0.4] {
        let (avl, mesh) = symmetric_model(dih);
        let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
        let pt = level(XREF);
        let a = alpha_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
        let b = beta_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
        eprintln!("dihedral {dih}: alpha-dot {a:?}\nbeta-dot {b:?}");
        // alpha-dot: lift and pitch only.
        let tol = 1e-15;
        for v in [a.cf[1], a.cm[0], a.cm[2], a.cy] {
            assert!(v.abs() <= tol, "dihedral {dih}: alpha-dot lateral {a:?}");
        }
        assert!(a.cl > 0.0 && a.cm[1] < 0.0, "{a:?}");
        // beta-dot: side force, roll and yaw only.
        for v in [b.cf[0], b.cf[2], b.cm[1], b.cl, b.cd] {
            assert!(
                v.abs() <= tol,
                "dihedral {dih}: beta-dot longitudinal {b:?}"
            );
        }
        // The fin's side force turns the wing's circulation, and the
        // wing's sidewash (more of it with dihedral) lags at the fin.
        assert!(b.cy.abs() > 1e-6 && b.cm[2].abs() > 1e-6, "{b:?}");
    }
}

/// The fin-lag estimate against VOLAR for one aft-fin position. Returns
/// (VOLAR's Cn per beta-hat, the estimate, VOLAR with every lag set to
/// the estimate's l_F). Yawing moment in AVL's geometry axes (`cm[2]`).
fn fin_case(fin_x: f64) -> (f64, f64, f64) {
    let (avl, mesh) = fins_model(fin_x);
    let p = Prepared::new(&avl, &mesh, 0.0, XREF, XREF).unwrap();
    let pt = level(XREF);
    let d = beta_dot_derivatives(&p, &avl, &mesh, &pt, &[]).unwrap();
    let n = mesh.vortices.len();
    let front_n: usize = mesh.surfaces[..mesh.surfaces.len() - 1]
        .iter()
        .map(|s| s.n_span * s.n_chord)
        .sum();
    let cn_of = |dw: &[f64]| {
        let rhs: Vec<f64> = dw.iter().map(|x| -x).collect();
        let g = p.lu().solve(&rhs).unwrap();
        p.circulation_coefficients(&avl, &mesh, &pt, &[], &g)
            .unwrap()
            .1[2]
    };
    // The beta unit circulation: GAM_U . dV/dbeta (V = (cos b, -sin b, 0)
    // at alpha 0, so -y onset).
    let gu = p.unit_gammas_at(&pt, &[]);
    let gam_b: Vec<f64> = gu[1].iter().map(|g| -g).collect();
    let parts = surface_normalwash(&mesh, p.aic(), &gam_b);
    let front_wash: Vec<f64> = (0..n)
        .map(|k| {
            if k >= front_n {
                parts[..parts.len() - 1].iter().map(|w| w[k]).sum()
            } else {
                0.0
            }
        })
        .collect();
    let unit_angle: Vec<f64> = (0..n)
        .map(|k| if k >= front_n { 1.0 } else { 0.0 })
        .collect();
    let cn_unit = cn_of(&unit_angle);
    // The aft fin's yawing moment per unit sideslip: the freestream's
    // beta derivative on its rows only.
    let onset: Vec<f64> = (0..n)
        .map(|k| {
            if k >= front_n {
                -mesh.vortices[k].normal_control.y
            } else {
                0.0
            }
        })
        .collect();
    let cn_beta = cn_of(&onset);
    assert!(
        (cn_beta.abs() - cn_unit.abs()).abs() <= 1e-12 * cn_unit.abs(),
        "a vertical fin's normal is +-y"
    );
    // The fraction of the aft fin's sideslip that the front fin's
    // sidewash takes away (as epsilon for a tail).
    let dsigma = -cn_of(&front_wash) / cn_beta;

    let (favl, fmesh) = fin_alone(fin_x);
    let fref = [fin_x + 0.125, 0.0, 1.05];
    let fp = Prepared::new(&favl, &fmesh, 0.0, fref, fref).unwrap();
    // a_F: the fin alone's side-force slope per unit sideways onset, on
    // its own area.
    let a_f = fp
        .solve(&favl, &fmesh, &level(fref), &[])
        .unwrap()
        .totals
        .derivs
        .u[1]
        .cf
        .y
        .abs();
    let (s_f, s) = (0.75, 8.0);
    let l_f = fin_x + 0.125 - XREF[0];
    let v_v = s_f * l_f / (s * BREF);
    let estimate = cn_beta.signum() * 2.0 * a_f * v_v * (l_f / BREF) * dsigma;

    let mut pairs = lag_distances(&mesh);
    for q in &mut pairs {
        q.distance.iter_mut().for_each(|x| *x = l_f);
    }
    let g = lag_gamma(&mesh, p.aic(), p.lu(), &gam_b, &pairs, 1.0).unwrap();
    let g: Vec<f64> = g.iter().map(|x| x * 2.0 / BREF).collect();
    let uniform = p
        .circulation_coefficients(&avl, &mesh, &pt, &[], &g)
        .unwrap()
        .1[2];
    eprintln!(
        "fin at x {fin_x}: dsigma {dsigma:.4}, a_F {a_f:.4}, V_V {v_v:.4}, Cn per unit sideslip \
         {cn_beta:.4} (a_F V_V {:.4}): estimate {estimate:.4}, VOLAR {:.4}, uniform lag {uniform:.4}",
        a_f * v_v,
        d.cm[2]
    );
    assert!(dsigma > 0.02 && dsigma < 0.8, "{dsigma}");
    (d.cm[2], estimate, uniform)
}

#[test]
fn cn_beta_dot_against_the_fin_lag_estimate() {
    let mut last_gap = f64::INFINITY;
    for fin_x in [4.0, 8.0, 16.0] {
        let (volar, estimate, uniform) = fin_case(fin_x);
        let gap = (volar - estimate).abs() / estimate.abs();
        assert!(gap <= 0.15, "fin at {fin_x}: {volar} vs {estimate}");
        assert!(
            (uniform - estimate).abs() <= 0.02 * estimate.abs(),
            "fin at {fin_x}: {uniform} vs {estimate}"
        );
        assert!(
            gap < last_gap,
            "fin at {fin_x}: gap {gap} not below {last_gap}"
        );
        last_gap = gap;
    }
}
