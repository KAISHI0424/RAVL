//! AVL's body field at the surfaces against slender-body theory (T2009,
//! T2010, T2011), the bodies' effect on the wing lift (T2012) and the
//! bound-leg body-velocity force (T2013) and the bodies' own derivatives
//! (T2016), rates (T2018), their Mach trend (T2020) and a body near the
//! ground (T2022) and the image body at the wing (T2024) and its lift
//! (T2026): shared by the tests and the
//! theory page's table.

use crate::analytic;
use std::f64::consts::PI;
use volar_aero::{
    BodyForce, BodyVelocities, Flow, OperatingPoint, body_velocities, core_size, gamsum,
    image_planes, normalwash_aic, solve, source_core, unit_solutions, velocity_matrices, velsum,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};

/// 5° in radians.
const ALPHA: f64 = 0.087_266_462_599_716_48;

/// One right-side surface's gap to slender-body theory.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceGap {
    /// Surface name from the `.avl` file.
    pub name: String,
    /// Largest gap over the bound legs beyond 4 body radii from the plane
    /// of symmetry.
    pub near: f64,
    /// Largest gap beyond 15 body radii.
    pub far: f64,
    /// Bound legs beyond 4 radii.
    pub n_near: usize,
    /// Bound legs beyond 15 radii.
    pub n_far: usize,
}

/// The gaps of every right-side surface of sample `case` at α = 5°, and
/// the largest body radius `R` (the distance scale). The body part of
/// AVL's bound-leg velocity is total minus the horseshoes' own velocity
/// (WV − VV), split into the crossflow part (free stream `(0, 0, sin α)`)
/// and the axial part (`(cos α, 0, 0)`); theory is
/// [`analytic::slender_body_velocity`] on every body of the file, summed.
/// A bound leg's gap is the larger of the crossflow ratio's distance from
/// 1 and the axial difference over the largest |u| on its strip.
pub fn gaps(case: &str) -> (Vec<SurfaceGap>, f64) {
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let axes: Vec<Vec<[f64; 3]>> = mesh
        .bodies
        .iter()
        .map(|b| {
            mesh.body_nodes[b.first_node..b.first_node + b.n_nodes]
                .iter()
                .map(|n| [n.point.x, n.point.z, n.radius])
                .collect()
        })
        .collect();
    // Largest radius over all bodies: the distance scale.
    let rmax = axes.iter().flatten().map(|a| a[2]).fold(0.0, f64::max);
    let r = f.header.xyz_ref;
    let planes = image_planes(&f.header);
    let core = core_size(&f.header);
    let aic = normalwash_aic(&mesh, 1.0, &planes, &core);
    let bv = body_velocities(
        &mesh,
        1.0,
        &planes,
        source_core(&f.header),
        Vec3::new(r[0], r[1], r[2]),
    );
    let g0 = unit_solutions(&mesh, &aic, r, Some(&bv.at_control)).unwrap();
    let flow = Flow {
        vinf: vinfab(ALPHA, 0.0).v,
        wrot: Vec3::ZERO,
    };
    let circ = gamsum(&g0, &[], &[], &[], &[], &flow);
    let vm = velocity_matrices(&mesh, 1.0, &planes, &core);
    let body_part = |vinf: Vec3| {
        let v = velsum(
            &vm,
            &circ,
            Some(&bv),
            &Flow {
                vinf,
                wrot: Vec3::ZERO,
            },
        );
        (0..mesh.vortices.len())
            .map(|i| v.total.bound[i] - v.horseshoes.bound[i])
            .collect::<Vec<_>>()
    };
    let (sa, ca) = (ALPHA.sin(), ALPHA.cos());
    let cross = body_part(Vec3::new(0.0, 0.0, sa));
    let axial = body_part(Vec3::new(ca, 0.0, 0.0));
    let mut out = Vec::new();
    for (k, s) in mesh.surfaces.iter().enumerate() {
        let strips: Vec<_> = mesh.strips.iter().filter(|st| st.surface == k).collect();
        let y0 = mesh.vortices[strips[0].first_vortex].center.y;
        if s.reflected || y0 < 0.0 {
            continue;
        }
        let (mut near, mut far, mut n_near, mut n_far) = (0.0f64, 0.0f64, 0, 0);
        for st in strips {
            let range = st.first_vortex..st.first_vortex + st.n_vortices;
            let upeak = range
                .clone()
                .map(|i| axial[i].x.abs() / ca)
                .fold(0.0, f64::max);
            for i in range {
                let p = mesh.vortices[i].center;
                if p.y < 4.0 * rmax {
                    continue;
                }
                let (mut ws, mut us) = (0.0, 0.0);
                for a in &axes {
                    let [w, u] = analytic::slender_body_velocity(a, [p.x, p.y, p.z], 20_000);
                    ws += w;
                    us += u;
                }
                let e = (ws / (cross[i].z / sa) - 1.0)
                    .abs()
                    .max((us - axial[i].x / ca).abs() / upeak);
                near = near.max(e);
                n_near += 1;
                if p.y > 15.0 * rmax {
                    far = far.max(e);
                    n_far += 1;
                }
            }
        }
        out.push(SurfaceGap {
            name: s.name.clone(),
            near,
            far,
            n_near,
            n_far,
        });
    }
    (out, rmax)
}

/// Mesh and per-surface CL of `f` at α 5°.
fn surface_cls(f: &AvlFile, dir: &std::path::Path) -> (Mesh, Vec<f64>) {
    let mesh = Mesh::from_avl(f, dir, false).unwrap();
    let op = OperatingPoint {
        alpha: ALPHA,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
    let cls = s.surfaces.iter().map(|l| l.cl).collect();
    (mesh, cls)
}

/// One right-side wing strip: `(y, chord, width, Δα crossflow, Δα
/// displacement)`; the displacement part is the body's velocity for a
/// unit free stream along x.
type Row = (f64, f64, f64, f64, f64);

/// The bodies' change of a sample's wing lift at α = 5° (T2012).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiftChange {
    /// AVL's change of the wings' CL and of the other surfaces' CL.
    pub d_wing: f64,
    pub d_rest: f64,
    /// Lifting line (thin-airfoil weights, then a plain chord average)
    /// and strip theory.
    pub lifting_line: f64,
    pub lifting_line_plain: f64,
    pub strip: f64,
    /// Crossflow share of the strip-theory estimate (the rest is the
    /// displacement flow of the body's sources).
    pub cross_share: f64,
}

/// Strip rows of the right-side wings, with thin-airfoil (`thin`) or
/// plain chord weights.
fn rows(f: &AvlFile, mesh: &Mesh, thin: bool) -> Vec<Row> {
    let r = f.header.xyz_ref;
    let bv = body_velocities(
        mesh,
        1.0,
        &image_planes(&f.header),
        source_core(&f.header),
        Vec3::new(r[0], r[1], r[2]),
    );
    let vin = vinfab(ALPHA, 0.0).v;
    let wing = |k: usize| {
        let s = &mesh.surfaces[k];
        s.name.to_lowercase().contains("wing") && !s.reflected
    };
    let mut out: Vec<Row> = Vec::new();
    for st in mesh.strips.iter().filter(|st| wing(st.surface)) {
        let (mut wsum, mut ac, mut aa) = (0.0, 0.0, 0.0);
        for i in st.first_vortex..st.first_vortex + st.n_vortices {
            let v = &mesh.vortices[i];
            let n = v.normal_control;
            let dot = |u: Vec3| u.x * n.x + u.y * n.y + u.z * n.z;
            let x0 = (v.center.x - 0.25 * v.dx - st.le.x) / st.chord;
            let x1 = x0 + v.dx / st.chord;
            let th = |x: f64| (1.0 - 2.0 * x.clamp(0.0, 1.0)).acos();
            let (t0, t1) = (th(x0), th(x1));
            let wt = if thin {
                (t1 - t0) - (t1.sin() - t0.sin())
            } else {
                v.dx / st.chord
            };
            wsum += wt;
            ac += wt * dot(bv.at_control[i * 6 + 2] * vin.z);
            aa += wt * dot(bv.at_control[i * 6] * vin.x);
        }
        out.push((
            mesh.vortices[st.first_vortex].center.y,
            st.chord,
            st.width,
            ac / wsum,
            aa / wsum,
        ));
    }
    assert!(out.iter().all(|r| r.0 > 0.0));
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Lifting-line ΔCL on Sref from strip rows.
fn lifting_line(rows: &[Row], sref: f64) -> f64 {
    lifting_line_in(rows, sref, None, |r| r.3 + r.4)
}

/// Lifting-line ΔCL on Sref from strip rows, driven by `twist(row)`:
/// Prandtl's ([`analytic::lifting_line_lift`]) in free air, or with the
/// wing's ground image at `h` above the ground
/// ([`analytic::ground_lifting_line`], 320 horseshoes).
fn lifting_line_in(rows: &[Row], sref: f64, h: Option<f64>, twist: fn(&Row) -> f64) -> f64 {
    let last = rows[rows.len() - 1];
    let half = last.0 + 0.5 * last.2;
    let sw: f64 = 2.0 * rows.iter().map(|r| r.1 * r.2).sum::<f64>();
    let ar = (2.0 * half).powi(2) / sw;
    let interp = |eta: f64, f: &dyn Fn(&Row) -> f64| {
        let y = eta.abs() * half;
        if y <= rows[0].0 {
            return f(&rows[0]);
        }
        for w in rows.windows(2) {
            if y <= w[1].0 {
                let t = (y - w[0].0) / (w[1].0 - w[0].0);
                return f(&w[0]) + t * (f(&w[1]) - f(&w[0]));
            }
        }
        f(&last)
    };
    let chord = |e: f64| interp(e, &|r: &Row| r.1);
    let tw = |e: f64| interp(e, &twist);
    let cl = match h {
        None => analytic::lifting_line_lift(chord, ar, tw, 320),
        Some(h) => analytic::ground_lifting_line(chord, ar, h / (2.0 * half), tw, 320).0,
    };
    cl * sw / sref
}

/// Solves sample `name` with and without its `BODY` blocks and returns
/// AVL's change of the wings' CL with the lifting-line and strip-theory
/// estimates (T2012).
pub fn lift_change(name: &str) -> LiftChange {
    let path = volar_testdata::sample_path(&format!("{name}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let dir = path.parent().unwrap();
    let mut bare = f.clone();
    bare.bodies.clear();
    let (mesh, with) = surface_cls(&f, dir);
    let (bare_mesh, without) = surface_cls(&bare, dir);
    assert_eq!(mesh.vortices.len(), bare_mesh.vortices.len());
    let (mut d_wing, mut d_rest) = (0.0, 0.0);
    for (k, s) in mesh.surfaces.iter().enumerate() {
        if s.name.to_lowercase().contains("wing") {
            d_wing += with[k] - without[k];
        } else {
            d_rest += with[k] - without[k];
        }
    }
    let sref = f.header.sref_used();
    let thin = rows(&f, &mesh, true);
    let strip_of = |r: &Row, part: f64| 2.0 * 2.0 * PI * part * r.1 * r.2 / sref;
    let strip: f64 = thin.iter().map(|r| strip_of(r, r.3 + r.4)).sum();
    let cross: f64 = thin.iter().map(|r| strip_of(r, r.3)).sum();
    LiftChange {
        d_wing,
        d_rest,
        lifting_line: lifting_line(&thin, sref),
        lifting_line_plain: lifting_line(&rows(&f, &mesh, false), sref),
        strip,
        cross_share: cross / strip,
    }
}

/// The bound-leg body-velocity force (`LNFLD_WV`) on a sample's wings
/// at α = 5° and the naive `2u` estimate (T2013).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundLegSplit {
    /// Wings' CL (free-stream lift) with the bodies, the bodies' whole
    /// change of it, and the change from their x velocity alone.
    pub cl: f64,
    pub d_all: f64,
    pub d_u: f64,
    /// Stability-axis CL and CD of the bound-leg body velocity, and the
    /// u part of that CL.
    pub wv_cl: f64,
    pub wv_cd: f64,
    pub wv_u: f64,
    /// Naive `2u` estimate.
    pub naive: f64,
}

fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// The [`BoundLegSplit`] of sample `case` (T2013).
pub fn bound_leg_split(case: &str) -> BoundLegSplit {
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let r = f.header.xyz_ref;
    let planes = image_planes(&f.header);
    let core = core_size(&f.header);
    let aic = normalwash_aic(&mesh, 1.0, &planes, &core);
    let bv = body_velocities(
        &mesh,
        1.0,
        &planes,
        source_core(&f.header),
        Vec3::new(r[0], r[1], r[2]),
    );
    let flow = Flow {
        vinf: vinfab(ALPHA, 0.0).v,
        wrot: Vec3::ZERO,
    };
    let only_u = BodyVelocities {
        at_control: bv
            .at_control
            .iter()
            .map(|v| Vec3::new(v.x, 0.0, 0.0))
            .collect(),
        at_bound: bv.at_bound.clone(),
    };
    let circ = |b: Option<&[Vec3]>| {
        let g = unit_solutions(&mesh, &aic, r, b).unwrap();
        gamsum(&g, &[], &[], &[], &[], &flow)
    };
    let full = circ(Some(&bv.at_control));
    let g_u = circ(Some(&only_u.at_control)).gam;
    let g_0 = circ(None).gam;
    let vel = velsum(
        &velocity_matrices(&mesh, 1.0, &planes, &core),
        &full,
        Some(&bv),
        &flow,
    );
    let k = 2.0 / f.header.sref_used();
    let (sa, ca) = (ALPHA.sin(), ALPHA.cos());
    let mut s = BoundLegSplit {
        cl: 0.0,
        d_all: 0.0,
        d_u: 0.0,
        wv_cl: 0.0,
        wv_cd: 0.0,
        wv_u: 0.0,
        naive: 0.0,
    };
    for st in &mesh.strips {
        if !mesh.surfaces[st.surface]
            .name
            .to_lowercase()
            .contains("wing")
        {
            continue;
        }
        for i in st.first_vortex..st.first_vortex + st.n_vortices {
            let v = &mesh.vortices[i];
            let l = Vec3::new(
                v.right.x - v.left.x,
                v.right.y - v.left.y,
                v.right.z - v.left.z,
            );
            let g = full.gam[i];
            let b = vel.total.bound[i] - vel.horseshoes.bound[i];
            let fb = cross3(b, l);
            s.cl += k * g * l.y;
            s.d_all += k * (g - g_0[i]) * l.y;
            s.d_u += k * (g_u[i] - g_0[i]) * l.y;
            s.wv_cl += k * g * (fb.z * ca - fb.x * sa);
            s.wv_cd += k * g * (fb.x * ca + fb.z * sa);
            s.wv_u += k * g * b.x * l.y * ca;
            s.naive += 2.0 * b.x * k * g * l.y;
        }
    }
    s
}

/// Sample `case` with its surfaces removed, and its mesh. AVL's body
/// forces see only the free stream (BDFORC), so the bodies' own forces
/// are the same without the surfaces, and the solve is much cheaper;
/// `tests/body_pitch.rs` checks that on bd.
pub fn bodies_only(case: &str) -> (AvlFile, Mesh) {
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let mut f = parse_avl(&text).unwrap();
    f.surfaces.clear();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    (f, mesh)
}

/// A sample's body-only derivatives at α = β = 0 (BDFORC, ±2° central
/// differences) and slender-body theory with the open-base term (T2015,
/// T2016).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyDerivs {
    /// AVL's body Cm_α, CL_α, Cn_β and CY_β, per radian.
    pub cm: f64,
    pub cl: f64,
    pub cn: f64,
    pub cy: f64,
    /// Slender-body theory with the base, and Munk's couple alone.
    pub cm_sbt: f64,
    pub cl_sbt: f64,
    pub munk: f64,
    /// Cref over Bref.
    pub c_over_b: f64,
}

/// The [`BodyDerivs`] of sample `case`.
pub fn body_derivatives(case: &str) -> BodyDerivs {
    let (f, mesh) = bodies_only(case);
    assert!(!mesh.bodies.is_empty(), "{case}");
    // (Cm, CL, Cn, CY) of the bodies.
    let at = |alpha: f64, beta: f64| {
        let op = OperatingPoint {
            alpha,
            beta,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
        let sum = |g: fn(&BodyForce) -> f64| s.bodies.iter().map(g).sum::<f64>();
        [
            sum(|b| b.cm.y),
            sum(|b| b.cl),
            sum(|b| -b.cm.z),
            sum(|b| b.cy),
        ]
    };
    let h = 2f64.to_radians();
    let (ap, am) = (at(h, 0.0), at(-h, 0.0));
    let (bp, bm) = (at(0.0, h), at(0.0, -h));
    let (sref, cref) = (f.header.sref_used(), f.header.cref);
    let vol: f64 = mesh.bodies.iter().map(|b| b.volume).sum();
    let (mut moment, mut base) = (vol, 0.0);
    for b in &mesh.bodies {
        let nose = mesh.body_nodes[b.first_node];
        let tail = mesh.body_nodes[b.first_node + b.n_nodes - 1];
        let sb = PI * (tail.radius.powi(2) - nose.radius.powi(2));
        base += sb;
        moment -= sb * (tail.point.x - f.header.xyz_ref[0]);
    }
    BodyDerivs {
        cm: (ap[0] - am[0]) / (2.0 * h),
        cl: (ap[1] - am[1]) / (2.0 * h),
        cn: (bp[2] - bm[2]) / (2.0 * h),
        cy: (bp[3] - bm[3]) / (2.0 * h),
        cm_sbt: 2.0 * moment / (sref * cref),
        cl_sbt: 2.0 * base / sref,
        munk: 2.0 * vol / (sref * cref),
        c_over_b: cref / f.header.bref,
    }
}

/// A sample's body-only rate derivatives at α = β = 0 with the closed
/// form of AVL's Lagally body force and slender-body theory (T2018).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyRates {
    /// VOLAR's (AVL's) body CL_q, Cm_q, Cn_r and CY_r.
    pub clq: f64,
    pub cmq: f64,
    pub cnr: f64,
    pub cyr: f64,
    /// The Lagally closed form and slender-body theory.
    pub clq_lagally: f64,
    pub cmq_lagally: f64,
    pub clq_slender: f64,
    pub cmq_slender: f64,
    /// Bref over Cref.
    pub b_over_c: f64,
}

/// The [`BodyRates`] of sample `case`.
pub fn body_rates(case: &str) -> BodyRates {
    let (f, mesh) = bodies_only(case);
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
    let (sref, c, b) = (f.header.sref_used(), f.header.cref, f.header.bref);
    let xr = f.header.xyz_ref[0];
    // Unit rotations are per unit length at unit speed: q = 2 q̂ / c in
    // geometry axes (pitch agrees with standard axes), r_std = −w_z.
    let sum = |g: &dyn Fn(&BodyForce) -> f64| s.bodies.iter().map(g).sum::<f64>();
    let clq = sum(&|x| x.u[4].cl) * 2.0 / c;
    let cmq = sum(&|x| x.u[4].cm.y) * 2.0 / c;
    let cnr = sum(&|x| x.u[5].cm.z) * 2.0 / b;
    let cyr = sum(&|x| -x.u[5].cy) * 2.0 / b;
    let (mut l1, mut l2, mut sb_arm, mut sb_arm2, mut vol, mut vx) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for body in &mesh.bodies {
        let nodes = &mesh.body_nodes[body.first_node..body.first_node + body.n_nodes];
        for w in nodes.windows(2) {
            let ds = PI * (w[1].radius.powi(2) - w[0].radius.powi(2));
            let xm = 0.5 * (w[0].point.x + w[1].point.x);
            l1 += ds * (xm - xr);
            l2 += ds * (xm - xr).powi(2);
            let a = PI
                * 0.5
                * (w[1].radius.powi(2) + w[0].radius.powi(2))
                * (w[1].point.x - w[0].point.x);
            vol += a;
            vx += a * xm;
        }
        let (nose, tail) = (nodes[0], nodes[nodes.len() - 1]);
        let sb = PI * (tail.radius.powi(2) - nose.radius.powi(2));
        sb_arm += sb * (tail.point.x - xr);
        sb_arm2 += sb * (tail.point.x - xr).powi(2);
    }
    let xc = vx / vol;
    BodyRates {
        clq,
        cmq,
        cnr,
        cyr,
        clq_lagally: 4.0 * l1 / (sref * c),
        cmq_lagally: -4.0 * l2 / (sref * c * c),
        clq_slender: 4.0 * sb_arm / (sref * c),
        cmq_slender: -4.0 * (sb_arm2 - vol * (xc - xr)) / (sref * c * c),
        b_over_c: b / c,
    }
}

/// The Mach numbers of [`body_mach_derivatives`] (T2020).
pub const MACHS: [f64; 4] = [0.0, 0.3, 0.5, 0.7];

/// The bodies' `(Cm_α, CL_α, Cn_β)` of sample `case` per radian at each
/// of [`MACHS`], from BDFORC's unit sensitivities at α = β = 0 (T2020).
pub fn body_mach_derivatives(case: &str) -> Vec<[f64; 3]> {
    let (f, mesh) = bodies_only(case);
    MACHS
        .iter()
        .map(|&mach| {
            let op = OperatingPoint {
                alpha: 0.0,
                beta: 0.0,
                wrot: Vec3::ZERO,
                delcon: vec![0.0; mesh.n_controls],
                mach,
                xyz_ref: f.header.xyz_ref,
                cdref: 0.0,
            };
            let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
            // Unit w is α per radian at α = 0; unit v is −β (AVL's
            // VINF = (cos α cos β, −sin β, sin α cos β)).
            let sum = |g: &dyn Fn(&BodyForce) -> f64| s.bodies.iter().map(g).sum::<f64>();
            [
                sum(&|b| b.u[2].cm.y),
                sum(&|b| b.u[2].cl),
                sum(&|b| b.u[1].cm.z),
            ]
        })
        .collect()
}

/// The heights of [`body_ground`], in body diameters below the axis (T2022).
pub const GROUND_HEIGHTS: [f64; 5] = [1.0, 1.5, 2.0, 3.0, 5.0];

/// A sample's single body near a ground plane (T2022).
#[derive(Debug, Clone, PartialEq)]
pub struct BodyGround {
    /// Body `[Fx, Fy, Fz, Mx, My, Mz]` coefficients in free air at α = 0.05.
    pub free: [f64; 6],
    /// The same with the ground at each of [`GROUND_HEIGHTS`].
    pub ground: Vec<[f64; 6]>,
    /// Lagally image theory's CFz at each height.
    pub theory: Vec<f64>,
}

/// The [`BodyGround`] of sample `case`'s only body, its surfaces removed.
/// The theory is Lagally's force `−ρ m w` of the wall's image source
/// line on the body's sources: `CFz = −2 Σ ΔS w̃ / Sref` with `w̃` from
/// [`analytic::source_line_velocity`] on the image axis.
pub fn body_ground(case: &str) -> BodyGround {
    let (f0, mesh0) = bodies_only(case);
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let dir = path.parent().unwrap();
    assert_eq!(mesh0.bodies.len(), 1, "{case}");
    let b = &mesh0.bodies[0];
    let nodes = mesh0.body_nodes[b.first_node..b.first_node + b.n_nodes].to_vec();
    let d = 2.0 * nodes.iter().map(|n| n.radius).fold(0.0, f64::max);
    let za = nodes[nodes.len() / 2].point.z;
    let run = |izsym: i32, zsym: f64| {
        let mut f = f0.clone();
        f.header.izsym = izsym;
        f.header.zsym = zsym;
        let mesh = Mesh::from_avl(&f, dir, false).unwrap();
        let op = OperatingPoint {
            alpha: 0.05,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
        let body = &s.bodies[0];
        [
            body.cf.x, body.cf.y, body.cf.z, body.cm.x, body.cm.y, body.cm.z,
        ]
    };
    let sref = f0.header.sref_used();
    let mut out = BodyGround {
        free: run(0, 0.0),
        ground: Vec::new(),
        theory: Vec::new(),
    };
    for hd in GROUND_HEIGHTS {
        let zg = za - hd * d;
        out.ground.push(run(1, zg));
        let image: Vec<[f64; 3]> = nodes
            .iter()
            .map(|n| [n.point.x, 2.0 * zg - n.point.z, n.radius])
            .collect();
        out.theory.push(
            nodes
                .windows(2)
                .map(|w| {
                    let ds = PI * (w[1].radius.powi(2) - w[0].radius.powi(2));
                    let p = [
                        0.5 * (w[0].point.x + w[1].point.x),
                        0.0,
                        0.5 * (w[0].point.z + w[1].point.z),
                    ];
                    -2.0 * ds * analytic::source_line_velocity(&image, p, 20_000)[2] / sref
                })
                .sum(),
        );
    }
    out
}

/// The heights of [`body_image_wing`], in pod diameters below the pod
/// axis (T2024).
pub const IMAGE_HEIGHTS: [f64; 4] = [0.5, 1.0, 2.0, 3.0];

/// The image body's normalwash at a wing, at one ground height (T2024).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageHeight {
    /// Height below the body axis, in body diameters.
    pub hd: f64,
    /// Largest gaps to the image slender-body field beyond 4 body radii
    /// from the image axis: `(crossflow, displacement)`.
    pub near: (f64, f64),
    /// The same beyond 15 body radii.
    pub far: (f64, f64),
    /// Control points beyond 4 and 15 body radii.
    pub n_near: usize,
    pub n_far: usize,
    /// Largest image crossflow normalwash over the body's own on the
    /// first strip.
    pub root_ratio: f64,
}

/// Sample `case` with the image plane `(izsym, zsym)`: its mesh and body
/// velocities.
fn with_ground(case: &str, izsym: i32, zsym: f64) -> (Mesh, BodyVelocities) {
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let mut f = parse_avl(&text).unwrap();
    f.header.izsym = izsym;
    f.header.zsym = zsym;
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let r = f.header.xyz_ref;
    let bv = body_velocities(
        &mesh,
        1.0,
        &image_planes(&f.header),
        source_core(&f.header),
        Vec3::new(r[0], r[1], r[2]),
    );
    (mesh, bv)
}

/// The image part of sample `case`'s body velocity at its first
/// surface's control points (ground minus free air, `WCSRD_U`) with a
/// ground plane at each of [`IMAGE_HEIGHTS`] below its only body, against
/// the wall's image slender body: minus [`analytic::doublet_line_velocity`]
/// (the wall flips a normal dipole) and [`analytic::source_line_velocity`]
/// on the mirrored axis. A point's gap is `|w − w_theory|` over the size
/// of the theoretical image velocity there.
pub fn body_image_wing(case: &str) -> Vec<ImageHeight> {
    let (mesh, free) = with_ground(case, 0, 0.0);
    assert_eq!(mesh.bodies.len(), 1, "{case}");
    let b = &mesh.bodies[0];
    let nodes = &mesh.body_nodes[b.first_node..b.first_node + b.n_nodes];
    let rmax = nodes.iter().map(|n| n.radius).fold(0.0, f64::max);
    let za = nodes[nodes.len() / 2].point.z;
    let mag = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let mut out = Vec::new();
    for hd in IMAGE_HEIGHTS {
        let zg = za - 2.0 * hd * rmax;
        let (gmesh, ground) = with_ground(case, 1, zg);
        assert_eq!(gmesh.vortices.len(), mesh.vortices.len());
        let image: Vec<[f64; 3]> = nodes
            .iter()
            .map(|n| [n.point.x, 2.0 * zg - n.point.z, n.radius])
            .collect();
        let zi = 2.0 * zg - za;
        let mut h = ImageHeight {
            hd,
            near: (0.0, 0.0),
            far: (0.0, 0.0),
            n_near: 0,
            n_far: 0,
            root_ratio: 0.0,
        };
        for (k, st) in mesh.strips.iter().filter(|s| s.surface == 0).enumerate() {
            let (mut wi, mut wo) = (0.0f64, 0.0f64);
            for i in st.first_vortex..st.first_vortex + st.n_vortices {
                let p = mesh.vortices[i].control_point;
                assert_eq!(p, gmesh.vortices[i].control_point);
                let wc = ground.at_control[i * 6 + 2].z - free.at_control[i * 6 + 2].z;
                let wa = ground.at_control[i * 6].z - free.at_control[i * 6].z;
                wi = wi.max(wc.abs());
                wo = wo.max(free.at_control[i * 6 + 2].z.abs());
                let c = analytic::doublet_line_velocity(&image, [p.x, p.y, p.z], 20_000);
                let a = analytic::source_line_velocity(&image, [p.x, p.y, p.z], 20_000);
                let ec = (wc + c[2]).abs() / mag(c);
                let ea = (wa - a[2]).abs() / mag(a);
                let dist = (p.y * p.y + (p.z - zi).powi(2)).sqrt() / rmax;
                if dist > 4.0 {
                    h.near = (h.near.0.max(ec), h.near.1.max(ea));
                    h.n_near += 1;
                }
                if dist > 15.0 {
                    h.far = (h.far.0.max(ec), h.far.1.max(ea));
                    h.n_far += 1;
                }
            }
            if k == 0 {
                h.root_ratio = wi / wo;
            }
        }
        out.push(h);
    }
    out
}

/// The image body's change of a sample's wing lift at one ground height
/// (T2026).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageLift {
    /// Height below the body axis, in body diameters.
    pub hd: f64,
    /// AVL's wing CL change from the bodies in free air and with the
    /// ground, and the image's part (their difference).
    pub d_free: f64,
    pub d_ground: f64,
    pub d_image: f64,
    /// The bare wings' CL with the ground over the same in free air (the
    /// wings' own ground effect at α = 5°).
    pub k: f64,
    /// Lifting line (free air, no wing image) driven by the image body's
    /// angle change, thin-airfoil chord weights as in [`lift_change`].
    pub lifting_line: f64,
    /// The wing's own ground-effect factor from the lifting line with the
    /// wing's image at the wing's height ([`analytic::ground_lifting_line`]).
    pub k_ll: f64,
    /// The image's part from lifting lines: the one with the wing's
    /// image driven by the whole body flow with the ground, minus the
    /// free-air one driven by the free-air body flow.
    pub image_ll_ground: f64,
    /// The wing's height above the ground over its span.
    pub h_over_b: f64,
}

/// The wings' CL without the bodies of `f` and its change from them.
fn wing_body_dcl(f: &AvlFile, dir: &std::path::Path) -> (Mesh, f64, f64) {
    let mut bare = f.clone();
    bare.bodies.clear();
    let (mesh, with) = surface_cls(f, dir);
    let (_, without) = surface_cls(&bare, dir);
    let wings: Vec<usize> = (0..mesh.surfaces.len())
        .filter(|&k| mesh.surfaces[k].name.to_lowercase().contains("wing"))
        .collect();
    let cl = wings.iter().map(|&k| without[k]).sum();
    let d = wings.iter().map(|&k| with[k] - without[k]).sum();
    (mesh, cl, d)
}

/// The [`ImageLift`] of sample `case`'s only body at each of
/// [`IMAGE_HEIGHTS`], α = 5°.
pub fn image_body_lift(case: &str) -> Vec<ImageLift> {
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let dir = path.parent().unwrap();
    let (mesh, cl_free, d_free) = wing_body_dcl(&f, dir);
    assert_eq!(mesh.bodies.len(), 1, "{case}");
    let b = &mesh.bodies[0];
    let nodes = &mesh.body_nodes[b.first_node..b.first_node + b.n_nodes];
    let rmax = nodes.iter().map(|n| n.radius).fold(0.0, f64::max);
    let za = nodes[nodes.len() / 2].point.z;
    let free_rows = rows(&f, &mesh, true);
    let sref = f.header.sref_used();
    let last = free_rows[free_rows.len() - 1];
    let span_half = last.0 + 0.5 * last.2;
    // Mean height of the right wings' strip leading edges.
    let wing_strips: Vec<f64> = mesh
        .strips
        .iter()
        .filter(|st| {
            let s = &mesh.surfaces[st.surface];
            s.name.to_lowercase().contains("wing") && !s.reflected
        })
        .map(|st| st.le.z)
        .collect();
    let h_wing = wing_strips.iter().sum::<f64>() / wing_strips.len() as f64;
    IMAGE_HEIGHTS
        .iter()
        .map(|&hd| {
            let mut g = f.clone();
            g.header.izsym = 1;
            g.header.zsym = za - 2.0 * hd * rmax;
            let (gmesh, cl_ground, d_ground) = wing_body_dcl(&g, dir);
            let ground_rows = rows(&g, &gmesh, true);
            let hw = h_wing - g.header.zsym;
            let unit = |_: &Row| 1.0;
            let image: Vec<Row> = ground_rows
                .iter()
                .zip(&free_rows)
                .map(|(a, b)| {
                    assert_eq!(a.0, b.0);
                    (a.0, a.1, a.2, a.3 - b.3, a.4 - b.4)
                })
                .collect();
            ImageLift {
                hd,
                d_free,
                d_ground,
                d_image: d_ground - d_free,
                k: cl_ground / cl_free,
                lifting_line: lifting_line(&image, sref),
                k_ll: lifting_line_in(&ground_rows, sref, Some(hw), unit)
                    / lifting_line_in(&ground_rows, sref, None, unit),
                image_ll_ground: lifting_line_in(&ground_rows, sref, Some(hw), |r| r.3 + r.4)
                    - lifting_line(&free_rows, sref),
                h_over_b: hw / (2.0 * span_half),
            }
        })
        .collect()
}
