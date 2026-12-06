//! Forces on the vortex lattice (AVL's `SFFORC`, aero.f), part 1 (T318):
//! each vortex's bound-leg force from Kutta-Joukowski and its loading
//! `DCP`, with their unit, control and design sensitivities.
//!
//! The effective velocity at the bound-leg midpoint `RV` is
//! `VEFF = VINF + (RV - XYZREF) x WROT + VV`, where `VV` is the horseshoes'
//! induced velocity there (bodies left out, AVL's default far-field option;
//! `LNFLD_WV` off). The force coefficient on the bound leg
//! `G = RV2 - RV1` is `FGAM = 2 GAM (VEFF x G)`, and the loading is its
//! normal part over the element area, `DCP = ENV . FGAM / (DXV WSTRIP)`.

use ravl_geom::Vec3;
use ravl_geom::mesh::{Mesh, VortexElement};

use crate::gamsum::{Circulation, Flow};
use crate::unit::{UNITS, cross};
use crate::velsum::Velocities;

/// One vortex's circulation and the induced velocity at its bound-leg
/// midpoint, with their sensitivities.
#[derive(Debug, Clone, Copy)]
pub struct VortexState<'a> {
    /// `GAM(I)`.
    pub gam: f64,
    /// `GAM_U(I, 1..6)`.
    pub gam_u: [f64; UNITS],
    /// `GAM_D(I, n)` per control variable.
    pub gam_d: &'a [f64],
    /// `GAM_G(I, n)` per design variable.
    pub gam_g: &'a [f64],
    /// `VV(:, I)`.
    pub induced: Vec3,
    /// `VV_U(:, I, 1..6)`.
    pub induced_u: [Vec3; UNITS],
    /// `VV_D(:, I, n)` (equal to `WV_D`: controls move no body source).
    pub induced_d: &'a [Vec3],
    /// `VV_G(:, I, n)`.
    pub induced_g: &'a [Vec3],
}

/// SFFORC's per-vortex results.
#[derive(Debug, Clone, PartialEq)]
pub struct VortexForce {
    /// `FGAM`: the bound-leg force coefficient `2 GAM (VEFF x G)`.
    pub force: Vec3,
    /// `FGAM_U` per unit.
    pub force_u: [Vec3; UNITS],
    /// `FGAM_D` per control variable.
    pub force_d: Vec<Vec3>,
    /// `FGAM_G` per design variable.
    pub force_g: Vec<Vec3>,
    /// `DCP`: the loading across the surface.
    pub dcp: f64,
    /// `DCP_U` per unit.
    pub dcp_u: [f64; UNITS],
    /// `DCP_D` per control variable (with the normal's own change `ENV_D`).
    pub dcp_d: Vec<f64>,
    /// `DCP_G` per design variable (with `ENV_G`).
    pub dcp_g: Vec<f64>,
}

/// AVL's `DOT`, left to right.
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

/// `2.0*GAM_Q*F(k) + 2.0*GAM*F_Q(k)`, component by component.
fn force_q(gam_q: f64, f: Vec3, gam: f64, f_q: Vec3) -> Vec3 {
    let (a, b) = (2.0 * gam_q, 2.0 * gam);
    Vec3::new(
        a * f.x + b * f_q.x,
        a * f.y + b * f_q.y,
        a * f.z + b * f_q.z,
    )
}

/// SFFORC's force and loading on one vortex `v` of a strip of width
/// `width` (`WSTRIP`).
///
/// # Panics
/// If `s` holds fewer control or design entries than `v`'s normals.
// Ported from AVL 3.52 aero.f: SFFORC (per-vortex force FGAM and DCP)
pub fn vortex_force(
    v: &VortexElement,
    width: f64,
    flow: &Flow,
    xyzref: [f64; 3],
    s: &VortexState,
) -> VortexForce {
    let rrot = Vec3::new(
        v.center.x - xyzref[0],
        v.center.y - xyzref[1],
        v.center.z - xyzref[2],
    );
    let vrot = cross(rrot, flow.wrot);
    let veff = add(add(flow.vinf, vrot), s.induced);
    let veff_u: [Vec3; UNITS] = std::array::from_fn(|k| {
        let w = s.induced_u[k];
        match k {
            0 => Vec3::new(1.0 + w.x, w.y, w.z),
            1 => Vec3::new(w.x, 1.0 + w.y, w.z),
            2 => Vec3::new(w.x, w.y, 1.0 + w.z),
            _ => {
                let mut e = [0.0; 3];
                e[k - 3] = 1.0;
                add(cross(rrot, Vec3::new(e[0], e[1], e[2])), w)
            }
        }
    });
    let g = Vec3::new(
        v.right.x - v.left.x,
        v.right.y - v.left.y,
        v.right.z - v.left.z,
    );
    let f = cross(veff, g);
    let two_gam = 2.0 * s.gam;
    let force = Vec3::new(two_gam * f.x, two_gam * f.y, two_gam * f.z);
    let force_u: [Vec3; UNITS] =
        std::array::from_fn(|n| force_q(s.gam_u[n], f, s.gam, cross(veff_u[n], g)));
    let force_d: Vec<Vec3> = s
        .gam_d
        .iter()
        .zip(s.induced_d)
        .map(|(&gd, &vd)| force_q(gd, f, s.gam, cross(vd, g)))
        .collect();
    let force_g: Vec<Vec3> = s
        .gam_g
        .iter()
        .zip(s.induced_g)
        .map(|(&gg, &vg)| force_q(gg, f, s.gam, cross(vg, g)))
        .collect();
    let area = v.dx * width;
    let env = v.normal_vortex;
    let dcp = dot(env, force) / area;
    let dcp_u = std::array::from_fn(|n| dot(env, force_u[n]) / area);
    let dcp_d = force_d
        .iter()
        .zip(&v.normal_vortex_d)
        .map(|(&fd, &ed)| (dot(env, fd) + dot(ed, force)) / area)
        .collect();
    let dcp_g = force_g
        .iter()
        .zip(&v.normal_vortex_g)
        .map(|(&fg, &eg)| (dot(env, fg) + dot(eg, force)) / area)
        .collect();
    VortexForce {
        force,
        force_u,
        force_d,
        force_g,
        dcp,
        dcp_u,
        dcp_d,
        dcp_g,
    }
}

/// [`vortex_force`] on every vortex of `mesh` at the circulation `circ`
/// and the velocities `vel` ([`crate::velsum::velsum`]) of the flight state
/// `flow`, strip by strip.
///
/// # Panics
/// If `circ` or `vel` does not match the mesh.
// Ported from AVL 3.52 aero.f: SFFORC (vortex loop, LNFLD_WV off)
pub fn vortex_forces(
    mesh: &Mesh,
    circ: &Circulation,
    vel: &Velocities,
    flow: &Flow,
    xyzref: [f64; 3],
) -> Vec<VortexForce> {
    let n = mesh.vortices.len();
    assert_eq!(circ.gam.len(), n, "one circulation per vortex");
    assert_eq!(vel.horseshoes.bound.len(), n, "one velocity per vortex");
    let mut out = Vec::with_capacity(n);
    for strip in &mesh.strips {
        for i in strip.first_vortex..strip.first_vortex + strip.n_vortices {
            let gam_d: Vec<f64> = circ.gam_d.iter().map(|g| g[i]).collect();
            let gam_g: Vec<f64> = circ.gam_g.iter().map(|g| g[i]).collect();
            let induced_d: Vec<Vec3> = vel.control.iter().map(|p| p.bound[i]).collect();
            let induced_g: Vec<Vec3> = vel.design.iter().map(|p| p.bound[i]).collect();
            let s = VortexState {
                gam: circ.gam[i],
                gam_u: std::array::from_fn(|u| circ.gam_u[u][i]),
                gam_d: &gam_d,
                gam_g: &gam_g,
                induced: vel.horseshoes.bound[i],
                induced_u: std::array::from_fn(|u| vel.horseshoes_unit[u].bound[i]),
                induced_d: &induced_d,
                induced_g: &induced_g,
            };
            assert_eq!(i, out.len(), "strips hold the vortices in order");
            out.push(vortex_force(
                &mesh.vortices[i],
                strip.width,
                flow,
                xyzref,
                &s,
            ));
        }
    }
    assert_eq!(out.len(), n, "every vortex in one strip");
    out
}

/// SFFORC's sums over one strip (T319): body-axis force and moment
/// coefficients normalized by the strip area `CHORD * WSTRIP` and chord.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripForce {
    /// `CFSTRP` (`CFX`, `CFY`, `CFZ`): the force.
    pub cf: Vec3,
    /// `CM_LSTRP`: the moment about the strip's quarter-chord point `RC4`.
    pub cm_c4: Vec3,
    /// `CMSTRP`: the moment about `XYZREF`.
    pub cm: Vec3,
}

/// SFFORC's force and moment sums of one strip from its vortices' forces
/// (`forces[k]` and `vortices[k]` for the strip's `k`-th vortex), in AVL's
/// order. Trailing-leg forces (`LTRFORCE`) and viscous drag are not
/// included.
///
/// # Panics
/// If `forces` and `vortices` differ in length.
// Ported from AVL 3.52 aero.f: SFFORC (strip sums CFSTRP, CM_LSTRP, CMSTRP)
pub fn strip_force(
    strip: &ravl_geom::mesh::Strip,
    vortices: &[VortexElement],
    forces: &[VortexForce],
    xyzref: [f64; 3],
) -> StripForce {
    assert_eq!(vortices.len(), forces.len(), "one force per vortex");
    let cr = strip.chord;
    let sr = strip.chord * strip.width;
    let rc4 = Vec3::new(strip.le.x + 0.25 * cr, strip.le.y, strip.le.z);
    let (mut cfx, mut cfy, mut cfz) = (0.0, 0.0, 0.0);
    let (mut cmx, mut cmy, mut cmz) = (0.0, 0.0, 0.0);
    for (v, f) in vortices.iter().zip(forces) {
        let r = Vec3::new(v.center.x - rc4.x, v.center.y - rc4.y, v.center.z - rc4.z);
        let dcfx = f.force.x / sr;
        let dcfy = f.force.y / sr;
        let dcfz = f.force.z / sr;
        cfx += dcfx;
        cfy += dcfy;
        cfz += dcfz;
        cmx += (dcfz * r.y - dcfy * r.z) / cr;
        cmy += (dcfx * r.z - dcfz * r.x) / cr;
        cmz += (dcfy * r.x - dcfx * r.y) / cr;
    }
    let r = Vec3::new(rc4.x - xyzref[0], rc4.y - xyzref[1], rc4.z - xyzref[2]);
    StripForce {
        cf: Vec3::new(cfx, cfy, cfz),
        cm_c4: Vec3::new(cmx, cmy, cmz),
        cm: Vec3::new(
            cmx + (cfz * r.y - cfy * r.z) / cr,
            cmy + (cfx * r.z - cfz * r.x) / cr,
            cmz + (cfy * r.x - cfx * r.y) / cr,
        ),
    }
}

/// [`strip_force`] for every strip of `mesh`, from
/// [`vortex_forces`]' result.
///
/// # Panics
/// If `forces` does not hold one entry per vortex.
// Ported from AVL 3.52 aero.f: SFFORC (strip loop)
pub fn strip_forces(mesh: &Mesh, forces: &[VortexForce], xyzref: [f64; 3]) -> Vec<StripForce> {
    assert_eq!(forces.len(), mesh.vortices.len(), "one force per vortex");
    mesh.strips
        .iter()
        .map(|s| {
            let k = s.first_vortex..s.first_vortex + s.n_vortices;
            strip_force(s, &mesh.vortices[k.clone()], &forces[k], xyzref)
        })
        .collect()
}

/// A strip's force in stability axes at angle of attack `ALFA`, referred
/// to the strip's area (`CDSTRP`, `CYSTRP`, `CLSTRP`), with the alpha
/// derivatives at fixed body-axis force (`CDST_A`, `CYST_A`, `CLST_A`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilityForce {
    /// `CDSTRP`: drag, along the freestream projected on the x-z plane.
    pub cd: f64,
    /// `CYSTRP`: side force (the body-axis y force).
    pub cy: f64,
    /// `CLSTRP`: lift, normal to the drag in the x-z plane.
    pub cl: f64,
    /// `CDST_A`.
    pub cd_a: f64,
    /// `CYST_A` (always zero).
    pub cy_a: f64,
    /// `CLST_A`.
    pub cl_a: f64,
}

/// Rotates a body-axis force coefficient `cf` into stability axes at
/// angle of attack `alpha` (radians), as SFFORC does for each strip.
// Ported from AVL 3.52 aero.f: SFFORC (CDSTRP, CYSTRP, CLSTRP)
#[must_use]
pub fn stability_force(cf: Vec3, alpha: f64) -> StabilityForce {
    let sina = alpha.sin();
    let cosa = alpha.cos();
    StabilityForce {
        cd: cf.x * cosa + cf.z * sina,
        cy: cf.y,
        cl: -cf.x * sina + cf.z * cosa,
        cd_a: -cf.x * sina + cf.z * cosa,
        cy_a: 0.0,
        cl_a: -cf.x * cosa - cf.z * sina,
    }
}

/// The case reference quantities AVL normalizes totals with (`SREF`,
/// `CREF`, `BREF`, after INPUT replaces values `<= 0` by 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct References {
    /// `SREF`.
    pub sref: f64,
    /// `CREF`.
    pub cref: f64,
    /// `BREF`.
    pub bref: f64,
}

/// One surface's (or the configuration's) loads, referred to `SREF`,
/// `CREF`, `BREF`: body-axis force and moment about `XYZREF`, and the
/// stability-axis lift, drag and side force with their alpha derivatives
/// at fixed body-axis force.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loads {
    /// `CFSURF` / `CFTOT`.
    pub cf: Vec3,
    /// `CMSURF` / `CMTOT`: roll and yaw over `BREF`, pitch over `CREF`.
    pub cm: Vec3,
    /// `CLSURF` / `CLTOT`.
    pub cl: f64,
    /// `CDSURF` / `CDTOT`.
    pub cd: f64,
    /// `CYSURF` / `CYTOT`.
    pub cy: f64,
    /// `CLS_A` / `CLTOT_A`.
    pub cl_a: f64,
    /// `CDS_A` / `CDTOT_A`.
    pub cd_a: f64,
    /// `CYS_A` / `CYTOT_A`.
    pub cy_a: f64,
}

impl Loads {
    /// All zero.
    pub const ZERO: Loads = Loads {
        cf: Vec3::ZERO,
        cm: Vec3::ZERO,
        cl: 0.0,
        cd: 0.0,
        cy: 0.0,
        cl_a: 0.0,
        cd_a: 0.0,
        cy_a: 0.0,
    };
}

/// Sums one surface's strips into surface loads, in AVL's order and
/// grouping (`X*SR/SREF` is `(X*SR)/SREF`; moments are
/// `CMSTRP*(SR/SREF)*(CR/BREF)` and `(CR/CREF)` for pitch).
///
/// # Panics
/// If `strips`, `forces` and `stability` differ in length.
// Ported from AVL 3.52 aero.f: SFFORC (surface sums, loop 120)
#[must_use]
pub fn surface_loads(
    strips: &[ravl_geom::mesh::Strip],
    forces: &[StripForce],
    stability: &[StabilityForce],
    refs: References,
) -> Loads {
    assert_eq!(strips.len(), forces.len(), "one force per strip");
    assert_eq!(
        strips.len(),
        stability.len(),
        "one stability force per strip"
    );
    let (sref, cref, bref) = (refs.sref, refs.cref, refs.bref);
    let mut l = Loads::ZERO;
    for ((s, f), st) in strips.iter().zip(forces).zip(stability) {
        let sr = s.chord * s.width;
        let cr = s.chord;
        l.cd += st.cd * sr / sref;
        l.cy += st.cy * sr / sref;
        l.cl += st.cl * sr / sref;
        l.cf.x += f.cf.x * sr / sref;
        l.cf.y += f.cf.y * sr / sref;
        l.cf.z += f.cf.z * sr / sref;
        l.cm.x += f.cm.x * (sr / sref) * (cr / bref);
        l.cm.y += f.cm.y * (sr / sref) * (cr / cref);
        l.cm.z += f.cm.z * (sr / sref) * (cr / bref);
        l.cd_a += st.cd_a * sr / sref;
        l.cy_a += st.cy_a * sr / sref;
        l.cl_a += st.cl_a * sr / sref;
    }
    l
}

/// [`surface_loads`] for every surface of `mesh` (images included).
///
/// # Panics
/// If `forces` or `stability` does not hold one entry per strip.
// Ported from AVL 3.52 aero.f: SFFORC (surface loop 150)
#[must_use]
pub fn surfaces_loads(
    mesh: &Mesh,
    forces: &[StripForce],
    stability: &[StabilityForce],
    refs: References,
) -> Vec<Loads> {
    assert_eq!(forces.len(), mesh.strips.len(), "one force per strip");
    assert_eq!(
        stability.len(),
        mesh.strips.len(),
        "one stability force per strip"
    );
    mesh.surfaces
        .iter()
        .map(|sf| {
            let k = sf.first_strip..sf.first_strip + sf.n_span;
            surface_loads(
                &mesh.strips[k.clone()],
                &forces[k.clone()],
                &stability[k],
                refs,
            )
        })
        .collect()
}

/// SFFORC's totals over the surfaces that count in the total loads
/// (`LFLOAD`, cleared by `NOLOAD`), summed in surface order. Bodies
/// (BDFORC) come on top of these.
///
/// # Panics
/// If `surfaces` does not hold one entry per surface of `mesh`.
// Ported from AVL 3.52 aero.f: SFFORC (IF(LFLOAD(IS)) totals)
#[must_use]
pub fn surface_totals(mesh: &Mesh, surfaces: &[Loads]) -> Loads {
    assert_eq!(surfaces.len(), mesh.surfaces.len(), "one load per surface");
    let mut t = Loads::ZERO;
    for (sf, l) in mesh.surfaces.iter().zip(surfaces) {
        if !sf.in_total_loads {
            continue;
        }
        t.cf.x += l.cf.x;
        t.cf.y += l.cf.y;
        t.cf.z += l.cf.z;
        t.cd += l.cd;
        t.cy += l.cy;
        t.cl += l.cl;
        t.cm.x += l.cm.x;
        t.cm.y += l.cm.y;
        t.cm.z += l.cm.z;
        t.cd_a += l.cd_a;
        t.cy_a += l.cy_a;
        t.cl_a += l.cl_a;
    }
    t
}
