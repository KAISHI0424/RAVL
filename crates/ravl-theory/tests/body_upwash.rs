//! T2009: the velocity that bd's fuselage pod induces at the wing's
//! bound legs, against slender-body theory, at α = 5°.
//!
//! AVL's body velocity at a point is linear in the free stream; the test
//! splits it into the crossflow part (free stream `(0, 0, sin α)`) and
//! the axial part (`(cos α, 0, 0)`) by running `velsum` with each, and
//! takes the body part as total minus the horseshoes' own velocity
//! (WV − VV, as in T2008).
//!
//! Theory (Munk; Katz & Plotkin §4; Ashley & Landahl ch. 6): a slender
//! body is a line of 3D dipoles of density `−2π R(x)² U sin α` along z
//! (the crossflow) and of sources of density `U cos α dS/dx` with
//! `S = π R²` (the displacement). The test integrates both along the pod
//! axis with `R(x)` and the axis height taken piecewise linear between
//! AVL's body nodes (20 000 midpoint steps).
//!
//! Findings:
//! - AVL's body field is slender-body theory: beyond 15 body radii the
//!   crossflow upwash and the axial velocity agree with the integrals
//!   within 0.5% (the integrals' π ∫R² dx is 0.5% above AVL's body
//!   volume); from 4 radii out within 6%, the gap coming from AVL's
//!   segment-wise constant strengths on 11 segments. The axial velocity
//!   changes sign near the trailing edge inboard, so its gap is taken
//!   relative to the largest |u| on the strip.
//! - The 2D cylinder formula `w = U sin α R² (y² − Δz²)/r⁴` holds only
//!   close in: it is already 20-30% high at y = 4.6 (y/L = 0.19) and
//!   6.6 times too high at the tip, because the pod's length is finite.
//! - Far out the upwash falls off as r⁻³ (a point dipole of moment
//!   `2 U sin α Vol`, 8-15% high at r ≈ 1.3-2.4 L); inboard (y 4.6 to 10.6) the
//!   local decay exponent is near 2, as in 2D.
//! - Near the root the wing sits close to the line Δz = y where the
//!   crossflow upwash changes sign, so ratios there are not meaningful
//!   (checks start at y > 4).

use ravl_aero::{
    Flow, body_velocities, core_size, gamsum, image_planes, normalwash_aic, source_core,
    unit_solutions, velocity_matrices, velsum, vinfab,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::{BodyNode, Mesh};
use ravl_io::avl::parse_avl;
use std::f64::consts::PI;

/// 5° in radians.
const ALPHA: f64 = 0.087_266_462_599_716_48;

/// `(R, axis z)` at `x`, linear between the body nodes.
fn radius(nodes: &[BodyNode], x: f64) -> (f64, f64) {
    let k = nodes
        .windows(2)
        .position(|w| w[1].point.x >= x)
        .unwrap_or(nodes.len() - 2);
    let (a, b) = (nodes[k], nodes[k + 1]);
    let t = (x - a.point.x) / (b.point.x - a.point.x);
    (
        a.radius + t * (b.radius - a.radius),
        a.point.z + t * (b.point.z - a.point.z),
    )
}

/// Slender-body `(w per unit sin α, u per unit cos α)` at `p`.
fn slender(nodes: &[BodyNode], p: Vec3) -> (f64, f64) {
    let n: u32 = 20_000;
    let (x0, x1) = (nodes[0].point.x, nodes[nodes.len() - 1].point.x);
    let h = (x1 - x0) / f64::from(n);
    let (mut w, mut u) = (0.0, 0.0);
    for k in 0..n {
        let xm = x0 + (f64::from(k) + 0.5) * h;
        let (rm, zm) = radius(nodes, xm);
        let (ra, _) = radius(nodes, xm - 0.5 * h);
        let (rb, _) = radius(nodes, xm + 0.5 * h);
        let d = Vec3::new(p.x - xm, p.y, p.z - zm);
        let r2 = d.x * d.x + d.y * d.y + d.z * d.z;
        let r3 = r2 * r2.sqrt();
        let m = -2.0 * PI * rm * rm * h;
        w += m * (3.0 * d.z * d.z / r2 - 1.0) / (4.0 * PI * r3);
        let q = PI * (rb * rb - ra * ra);
        u += q * d.x / (4.0 * PI * r3);
    }
    (w, u)
}

struct Point {
    p: Vec3,
    /// Body crossflow upwash and axial velocity from AVL's chain.
    wc: f64,
    ua: f64,
    /// Slender-body values.
    ws: f64,
    us: f64,
    /// 2D cylinder upwash and far-field point-dipole upwash.
    w2: f64,
    w3: f64,
    /// Largest |axial velocity| on the point's strip.
    upeak: f64,
    /// True for the strip's first (leading-edge) vortex.
    lead: bool,
}

fn points() -> Vec<Point> {
    let path = ravl_testdata::sample_path("bd.avl");
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    assert_eq!(mesh.bodies.len(), 1);
    let b = &mesh.bodies[0];
    let nodes = &mesh.body_nodes[b.first_node..b.first_node + b.n_nodes];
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
    let all = body_part(flow.vinf);
    let cross = body_part(Vec3::new(0.0, 0.0, sa));
    let axial = body_part(Vec3::new(ca, 0.0, 0.0));
    // Superposition of the two parts (velsum is linear in the free stream).
    for i in 0..all.len() {
        let e = all[i] - cross[i] - axial[i];
        assert!(e.x.abs() + e.y.abs() + e.z.abs() < 1e-15, "{i}: {e:?}");
    }
    // Volume centroid for the point dipole.
    let (mut s0, mut s1) = (0.0, 0.0);
    for w in nodes.windows(2) {
        let a = 0.5 * (w[0].radius.powi(2) + w[1].radius.powi(2)) * (w[1].point.x - w[0].point.x);
        s0 += a;
        s1 += a * 0.5 * (w[0].point.x + w[1].point.x);
    }
    let (xc, zc) = (s1 / s0, nodes[0].point.z);
    let vol = PI * s0;
    assert!(
        (vol / b.volume - 1.0).abs() < 0.006,
        "{vol} vs {}",
        b.volume
    );
    let mut out = Vec::new();
    for st in mesh.strips.iter().filter(|s| s.surface == 0) {
        let range = st.first_vortex..st.first_vortex + st.n_vortices;
        let upeak = range
            .clone()
            .map(|i| axial[i].x.abs() / ca)
            .fold(0.0, f64::max);
        for i in range {
            let p = mesh.vortices[i].center;
            let (ws, us) = slender(nodes, p);
            let (rr, za) = radius(nodes, p.x);
            let dz = p.z - za;
            let r2 = p.y * p.y + dz * dz;
            let d3 = ((p.x - xc).powi(2) + p.y * p.y + (p.z - zc).powi(2)).powf(1.5);
            out.push(Point {
                p,
                wc: cross[i].z / sa,
                ua: axial[i].x / ca,
                ws,
                us,
                w2: rr * rr * (p.y * p.y - dz * dz) / (r2 * r2),
                w3: 2.0 * vol / (4.0 * PI * d3),
                upeak,
                lead: i == st.first_vortex,
            });
        }
    }
    out
}

#[test]
fn bd_pod_is_slender_body_theory() {
    let pts = points();
    let (mut near, mut far) = (0.0f64, 0.0f64);
    for q in pts.iter().filter(|q| q.p.y > 4.0) {
        let e = (q.ws / q.wc - 1.0).abs().max((q.us - q.ua).abs() / q.upeak);
        near = near.max(e);
        if q.p.y > 15.0 {
            far = far.max(e);
        }
    }
    println!("slender-body gap: y > 4 {near:.4}, y > 15 {far:.4}");
    assert!(near < 0.06, "{near}");
    assert!(far < 0.006, "{far}");
}

#[test]
fn bd_pod_2d_and_point_dipole_limits() {
    let pts = points();
    let le: Vec<&Point> = pts.iter().filter(|q| q.lead && q.p.y > 4.0).collect();
    // 2D cylinder: high everywhere past y = 4, growing outboard.
    let r2d: Vec<f64> = le.iter().map(|q| q.w2 / q.wc).collect();
    let (lo, hi) = r2d
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    println!("2D cylinder / AVL: {lo:.3} .. {hi:.3}");
    assert!(lo > 1.15 && hi > 4.5 && hi < 7.0, "{lo} {hi}");
    // Point dipole beyond y = 30: 8-15% high.
    let r3d: Vec<f64> = le
        .iter()
        .filter(|q| q.p.y > 30.0)
        .map(|q| q.w3 / q.wc)
        .collect();
    let (lo, hi) = r3d
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    println!("point dipole / AVL beyond y 30: {lo:.3} .. {hi:.3}");
    assert!(lo > 1.0 && hi < 1.16, "{lo} {hi}");
    // Local decay exponents of the leading-edge upwash.
    let at = |y: f64| {
        le.iter()
            .min_by(|a, b| (a.p.y - y).abs().total_cmp(&(b.p.y - y).abs()))
            .unwrap()
    };
    let slope = |a: &Point, b: &Point, ra: f64, rb: f64| (a.wc / b.wc).ln() / (rb / ra).ln();
    let (a, b) = (at(4.6), at(10.6));
    let n_in = slope(a, b, a.p.y, b.p.y);
    let (c, d) = (at(40.5), at(58.3));
    let dist = |q: &Point| (q.p.y * q.p.y + (q.p.z + 1.4).powi(2)).sqrt();
    let n_out = slope(c, d, dist(c), dist(d));
    println!("decay exponent: inboard {n_in:.3}, outboard {n_out:.3}");
    assert!((1.8..2.4).contains(&n_in), "{n_in}");
    assert!((2.7..3.3).contains(&n_out), "{n_out}");
}
