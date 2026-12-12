//! T2012: how much the bodies of bd and supra change the wing lift, at
//! α = 5°, against lifting-line theory driven by the body's flow.
//!
//! AVL's surfaces feel a body only through the normalwash it adds at the
//! control points (the body velocity at the bound legs is left out of the
//! forces, `LNFLD_WV` off; T2008), so the "dynamic-pressure" part of a
//! body's effect is absent and only the angle change counts. The test
//! solves each sample with and without its `BODY` blocks and compares the
//! change in the wings' CL (right and image surfaces) with:
//!
//! - lifting-line theory ([`analytic::lifting_line_lift`], 320 terms)
//!   with each strip's angle change `Δα` = the body normalwash at its
//!   control points averaged with thin-airfoil weights `(1 − cos θ) dθ / π`
//!   (`x = c (1 − cos θ)/2`; Abbott and von Doenhoff §4.3, the zero-lift
//!   angle of a cambered section), interpolated linearly across the span;
//! - strip theory (`2π Δα` per strip, no induced relief).
//!
//! Findings:
//! - The bodies reduce the wing lift (bd −3.52e-3, supra −1.39e-3 on
//!   Sref). It is the displacement flow that does it: under both wings
//!   the pod narrows, so its sources draw the flow in and down. The
//!   crossflow part, a downwash only where |y| < Δz and an upwash
//!   further out, adds lift: it is −0.44 (bd) and −0.72 (supra) times the
//!   total change in strip theory. The tails gain lift (the wing's
//!   downwash weakens), bd +7.2e-4, supra +1.6e-4.
//! - Lifting line with thin-airfoil weights: bd 9.4% above AVL's change,
//!   supra 2.0% below. Strip theory: 22% and 10% above.
//! - With a plain chord average of the normalwash instead, lifting line
//!   is 33% low on bd and 28% high on supra: the body's flow varies a lot
//!   along the root chord, and its trailing part counts more.

use ravl_aero::{OperatingPoint, body_velocities, image_planes, solve, source_core, vinfab};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::{AvlFile, parse_avl};
use ravl_theory::analytic;
use std::f64::consts::PI;

/// 5° in radians.
const ALPHA: f64 = 0.087_266_462_599_716_48;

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

struct Case {
    /// AVL's change of the wings' CL and of the other surfaces' CL.
    d_wing: f64,
    d_rest: f64,
    /// Lifting line (thin-airfoil weights, then a plain chord average)
    /// and strip theory.
    lifting_line: f64,
    lifting_line_plain: f64,
    strip: f64,
    /// Crossflow share of the strip-theory estimate (the rest is the
    /// displacement flow of the body's sources).
    cross_share: f64,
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
    let last = rows[rows.len() - 1];
    let half = last.0 + 0.5 * last.2;
    let sw: f64 = 2.0 * rows.iter().map(|r| r.1 * r.2).sum::<f64>();
    let ar = (2.0 * half).powi(2) / sw;
    let interp = |eta: f64, f: fn(&Row) -> f64| {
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
    analytic::lifting_line_lift(
        |e| interp(e, |r| r.1),
        ar,
        |e| interp(e, |r| r.3 + r.4),
        320,
    ) * sw
        / sref
}

fn case(name: &str) -> Case {
    let path = ravl_testdata::sample_path(&format!("{name}.avl"));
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
    Case {
        d_wing,
        d_rest,
        lifting_line: lifting_line(&thin, sref),
        lifting_line_plain: lifting_line(&rows(&f, &mesh, false), sref),
        strip,
        cross_share: cross / strip,
    }
}

fn check(name: &str, ll: [f64; 2], strip: [f64; 2], plain_off: f64, share: [f64; 2]) {
    let c = case(name);
    let (a, b, p, s) = (
        c.lifting_line / c.d_wing,
        c.strip / c.d_wing,
        c.lifting_line_plain / c.d_wing,
        c.d_rest,
    );
    println!(
        "{name}: wings dCL {:.4e}, rest {s:.3e}; lifting line / AVL {a:.4}, strip {b:.4}, plain-average lifting line {p:.4}, crossflow share {:.3}",
        c.d_wing, c.cross_share
    );
    assert!(c.d_wing < 0.0 && s > 0.0, "{name}");
    assert!((ll[0]..ll[1]).contains(&a), "{name}: {a}");
    assert!((strip[0]..strip[1]).contains(&b), "{name}: {b}");
    assert!((p - 1.0).abs() > plain_off, "{name}: {p}");
    assert!(
        (share[0]..share[1]).contains(&c.cross_share),
        "{name}: {}",
        c.cross_share
    );
}

#[test]
fn bd() {
    check("bd", [1.08, 1.11], [1.20, 1.24], 0.3, [-0.46, -0.42]);
}

#[test]
fn supra() {
    check("supra", [0.97, 0.99], [1.08, 1.12], 0.25, [-0.74, -0.69]);
}
