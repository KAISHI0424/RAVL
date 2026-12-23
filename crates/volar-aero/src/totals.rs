//! AVL's configuration totals (`AERO` in aero.f): the surfaces that count
//! in the total loads (SFFORC), then the bodies (BDFORC), then the y
//! symmetry plane's doubling, then the baseline drag `CDREF`.

use volar_geom::Vec3;
use volar_geom::mesh::Mesh;

use crate::bdforc::BodyForce;
use crate::sfforc::{Derivs, Loads, LoadsDeriv, References, derivs_totals, surface_totals};

/// AERO's totals: `CFTOT`, `CMTOT`, `CLTOT`, `CDTOT`, `CYTOT`, `CDVTOT`,
/// `CLTOT_A`, `CDTOT_A` and the sensitivities `CFTOT_U`, ..., `CYTOT_G`.
#[derive(Debug, Clone, PartialEq)]
pub struct Totals {
    /// Force and moment totals (body axes, moments about `XYZREF`) and the
    /// stability-axis lift, drag and side force. `cy_a` is the surfaces'
    /// sum alone: AVL has no `CYTOT_A` total (SFFORC's `CYTOT_A` is an
    /// unset local nobody reads).
    pub loads: Loads,
    /// `CDVTOT`: the viscous (profile) drag, from the strip polars and
    /// `CDREF`.
    pub cdv: f64,
    /// Sensitivities to the six unit components, the controls and the
    /// design variables.
    pub derivs: Derivs<LoadsDeriv>,
}

/// `CDVSURF`: each surface's viscous drag, the strips' `CDV_LSTRP`
/// (from [`crate::sfforc::strips_viscous`]) weighted by `SR/SREF`, summed
/// in strip order.
///
/// # Panics
/// If `cdv_lstrp` does not hold one value per strip of `mesh`.
// Ported from AVL 3.52 aero.f: SFFORC (CDVSURF)
#[must_use]
pub fn surface_viscous_drag(mesh: &Mesh, cdv_lstrp: &[f64], refs: References) -> Vec<f64> {
    assert_eq!(cdv_lstrp.len(), mesh.strips.len(), "one CDV per strip");
    mesh.surfaces
        .iter()
        .map(|sf| {
            let k = sf.first_strip..sf.first_strip + sf.n_span;
            let mut cdv = 0.0;
            for (s, c) in mesh.strips[k.clone()].iter().zip(&cdv_lstrp[k]) {
                let sr = s.chord * s.width;
                cdv += c * (sr / refs.sref);
            }
            cdv
        })
        .collect()
}

fn add(a: &mut LoadsDeriv, x: &LoadsDeriv) {
    a.cd += x.cd;
    a.cy += x.cy;
    a.cl += x.cl;
    a.cf.x += x.cf.x;
    a.cf.y += x.cf.y;
    a.cf.z += x.cf.z;
    a.cm.x += x.cm.x;
    a.cm.y += x.cm.y;
    a.cm.z += x.cm.z;
}

/// The y symmetry plane's images: doubles the symmetric parts and zeroes
/// the antisymmetric ones (side force, roll, yaw), with exact `+0.0`.
fn mirror(d: &mut LoadsDeriv) {
    d.cd *= 2.0;
    d.cy = 0.0;
    d.cl *= 2.0;
    d.cf = Vec3::new(2.0 * d.cf.x, 0.0, 2.0 * d.cf.z);
    d.cm = Vec3::new(0.0, 2.0 * d.cm.y, 0.0);
}

/// AERO's totals at one flight state.
///
/// - `surfaces`, `surface_derivs`, `cdvsurf`: every surface's loads
///   ([`crate::sfforc::surfaces_loads`], with the viscous terms when
///   `LVISC`), sensitivities and `CDVSURF` ([`surface_viscous_drag`];
///   zeros without viscous strips). Only the surfaces that count in the
///   total loads (`LFLOAD`) are summed, in surface order.
/// - `bodies`: BDFORC's body forces, added in body order (values and unit
///   sensitivities; bodies add nothing to `CDVTOT`, the alpha
///   derivatives, or the control and design sensitivities).
/// - `iysym`: the effective `IYSYM` ([`crate::aic::image_planes`]). With
///   1, AVL doubles `CD`, `CL`, `CF(1)`, `CF(3)`, `CM(2)`, `CDV`,
///   `CD_A`, `CL_A` and zeroes `CY`, `CF(2)`, `CM(1)`, `CM(3)`, and the
///   same for every sensitivity.
/// - `cdref`: the header's `CDp` (`CDREF`), drag along the freestream
///   `vinf`: `CDREF*|V|^2` added to `CD` and `CDV`, `CDREF*V*|V|` to `CF`
///   and `CDREF*V(2)*|V|` to `CY` (after the zeroing, as in AVL), with
///   the u, v, w sensitivities of `CD` and `CF` (not of `CY`).
///
/// # Panics
/// If `surfaces`, `surface_derivs` or `cdvsurf` does not hold one entry
/// per surface of `mesh`, or the variable counts differ.
// Ported from AVL 3.52 aero.f: AERO (with SFFORC's and BDFORC's totals)
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn aero_totals(
    mesh: &Mesh,
    surfaces: &[Loads],
    surface_derivs: &[Derivs<LoadsDeriv>],
    cdvsurf: &[f64],
    bodies: &[BodyForce],
    iysym: i32,
    cdref: f64,
    vinf: Vec3,
) -> Totals {
    assert_eq!(
        cdvsurf.len(),
        mesh.surfaces.len(),
        "one CDVSURF per surface"
    );
    // SFFORC
    let mut t = surface_totals(mesh, surfaces);
    let mut d = derivs_totals(mesh, surface_derivs);
    let mut cdv = 0.0;
    for (sf, c) in mesh.surfaces.iter().zip(cdvsurf) {
        if sf.in_total_loads {
            cdv += c;
        }
    }
    // BDFORC
    for b in bodies {
        t.cd += b.cd;
        t.cy += b.cy;
        t.cl += b.cl;
        t.cf.x += b.cf.x;
        t.cm.x += b.cm.x;
        t.cf.y += b.cf.y;
        t.cm.y += b.cm.y;
        t.cf.z += b.cf.z;
        t.cm.z += b.cm.z;
        for (a, x) in d.u.iter_mut().zip(&b.u) {
            add(a, x);
        }
    }
    // AERO: images in the y symmetry plane
    if iysym == 1 {
        t.cd *= 2.0;
        t.cy = 0.0;
        t.cl *= 2.0;
        t.cf = Vec3::new(2.0 * t.cf.x, 0.0, 2.0 * t.cf.z);
        t.cm = Vec3::new(0.0, 2.0 * t.cm.y, 0.0);
        cdv *= 2.0;
        t.cd_a *= 2.0;
        t.cl_a *= 2.0;
        for x in d.u.iter_mut().chain(&mut d.d).chain(&mut d.g) {
            mirror(x);
        }
    }
    // AERO: baseline drag CDREF along the freestream
    let v = [vinf.x, vinf.y, vinf.z];
    let vsq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let vmag = vsq.sqrt();
    cdv += cdref * vsq;
    t.cd += cdref * vsq;
    t.cy += cdref * v[1] * vmag;
    let mut cf = [t.cf.x, t.cf.y, t.cf.z];
    let mut cf_u: [[f64; 3]; 3] = std::array::from_fn(|iu| {
        let c = d.u[iu].cf;
        [c.x, c.y, c.z]
    });
    for (l, (c, vl)) in cf.iter_mut().zip(v).enumerate() {
        *c += cdref * vl * vmag;
        cf_u[l][l] += cdref * vmag;
    }
    for (iu, (du, cu)) in d.u.iter_mut().zip(&mut cf_u).enumerate() {
        du.cd += cdref * 2.0 * v[iu];
        for (c, vl) in cu.iter_mut().zip(v) {
            *c += cdref * vl * v[iu] / vmag;
        }
        du.cf = Vec3::new(cu[0], cu[1], cu[2]);
    }
    t.cf = Vec3::new(cf[0], cf[1], cf[2]);
    Totals {
        loads: t,
        cdv,
        derivs: d,
    }
}
