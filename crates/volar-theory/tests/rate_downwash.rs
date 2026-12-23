//! T2102: the rate-induced downwash at the tail.
//!
//! The pair of T2098 (flat AR 8 wing of chord 0.25; flat AR 4 tail of
//! chord 0.2 and span 0.8, 4 wing chords behind and one wing chord above
//! the wing) pitching about the wing's quarter chord, in free air, over
//! AVL's ground plane at wing h/c 0.25 and 1 and under its
//! constant-pressure plane with the tail at depth/c 0.25 and 1. AVL's
//! tail lift per pitch rate (surface loads, `q = ±0.01`) in the pair over
//! that of the tail alone: one minus it is the interference that T2098
//! and T2100 found the sum of the parts leaves out.
//!
//! Theory: the wing alone's rate load (AVL's own wing strips' `Γ = c cl/2`
//! per unit q) cut into horseshoes on its quarter-chord line, with
//! images (opposite circulation below a ground, the same below a free
//! surface), sends a downwash `ε_q(y)` to the tail's three-quarter chord
//! line (`analytic::horseshoe_upwash`); the tail's image lifting line
//! answers it against its own rate angle `q (x_3/4 − x_ref)/V`
//! (Pistolesi), so the ratio is `1 − LL_t(ε_q)/LL_t(q l)`.
//!
//! Findings:
//! - The wing's rate load costs the tail 3.35% of its rate lift in free
//!   air, 1.72% and 0.65% over the ground at h/c 1 and 0.25, and 4.99%
//!   and 5.84% under the surface at tail depth/c 1 and 0.25: the same
//!   sizes as the parts' overshoot of `Cm_q` in T2098 and T2100 (3.4%,
//!   1.7%, 0.6%, 5.1%, 6.0%), which this term explains.
//! - The horseshoe model gives 3.04%, 1.58%, 0.64%, 4.47% and 5.17%,
//!   within 1.5% to 11.5% of AVL's term, always a little low (the
//!   row's 25% holds).

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    free_surface_lifting_line_loads, ground_lifting_line, horseshoe_upwash,
};

const C_W: f64 = 0.25;
const C_T: f64 = 0.2;
const B_T: f64 = 0.8;
const X_T: f64 = 1.0;
const ZT: f64 = 1.0;
const NC: usize = 8;

/// An image plane: `Ground(h)` wing chords below the wing, `Surface(d)`
/// wing chords above the tail.
#[derive(Clone, Copy, Debug)]
enum Plane {
    Free,
    Ground(f64),
    Surface(f64),
}

impl Plane {
    fn header(self) -> String {
        match self {
            Plane::Free => "1 0 0.0".into(),
            Plane::Ground(h) => format!("1 1 {}", -h * C_W),
            Plane::Surface(d) => format!("1 -1 {}", (ZT + d) * C_W),
        }
    }
    /// The plane's height and image sign (−1 ground, +1 surface).
    fn image(self) -> Option<(f64, f64)> {
        match self {
            Plane::Free => None,
            Plane::Ground(h) => Some((-h * C_W, -1.0)),
            Plane::Surface(d) => Some(((ZT + d) * C_W, 1.0)),
        }
    }
}

/// Per unit q: (wing strips `(y_left, y_right, Γ)`, tail surface CL).
fn avl(plane: Plane, wing: bool, tail: bool) -> (Vec<(f64, f64, f64)>, f64) {
    let w = format!(
        "SURFACE\nWing\n{NC} 0.0 24 -2.0\nSECTION\n0.0 0.0 0.0 {C_W} 0.0\nSECTION\n0.0 1.0 0.0 {C_W} 0.0\n"
    );
    let t = format!(
        "SURFACE\nTail\n{NC} 0.0 12 -2.0\nSECTION\n{X_T} 0.0 {z} {C_T} 0.0\nSECTION\n{X_T} {} {z} {C_T} 0.0\n",
        B_T / 2.0,
        z = ZT * C_W
    );
    let text = format!(
        "WT\n0.0\n{}\n{} {C_W} 2.0\n{} 0.0 0.0\n{}{}",
        plane.header(),
        2.0 * C_W,
        0.25 * C_W,
        if wing { w.as_str() } else { "" },
        if tail { t.as_str() } else { "" }
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let dq = 0.01;
    let at = |q: f64| {
        let op = OperatingPoint {
            alpha: 0.0,
            beta: 0.0,
            wrot: Vec3::new(0.0, q, 0.0),
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap()
    };
    let (p, m) = (at(dq), at(-dq));
    let strips = if wing {
        (0..24)
            .map(|j| {
                let st = &mesh.strips[j];
                (
                    st.le_left.y,
                    st.le_right.y,
                    (p.strips[j].cnc - m.strips[j].cnc) / (2.0 * dq) / 2.0,
                )
            })
            .collect()
    } else {
        vec![]
    };
    let ti = usize::from(wing);
    let tcl = if tail {
        (p.surfaces[ti].cl - m.surfaces[ti].cl) / (2.0 * dq)
    } else {
        0.0
    };
    (strips, tcl)
}

/// The model's pair-over-alone tail rate lift with the wing's rate load
/// `wing` and the tail's own rate angle of sign `s`.
fn model(plane: Plane, wing: &[(f64, f64, f64)], s: f64) -> f64 {
    let xw = C_W / 4.0;
    let zt = ZT * C_W;
    let mut legs: Vec<(f64, f64, f64)> = wing.to_vec();
    legs.extend(wing.iter().map(|&(l, r, g)| (-r, -l, g)));
    let img = plane.image();
    let down = |y: f64| -> f64 {
        let p = [X_T + 0.75 * C_T, y, zt];
        -legs
            .iter()
            .map(|&(l, r, g)| {
                let own = horseshoe_upwash([xw, l, 0.0], [xw, r, 0.0], p);
                let im = img.map_or(0.0, |(zp, sign)| {
                    sign * horseshoe_upwash([xw, l, 2.0 * zp], [xw, r, 2.0 * zp], p)
                });
                g * (own + im)
            })
            .sum::<f64>()
    };
    let eps = |eta: f64| down(eta * B_T / 2.0);
    let theta = s * (X_T + 0.75 * C_T - C_W / 4.0);
    let ar = B_T / C_T;
    let n = 100;
    let line = |twist: &dyn Fn(f64) -> f64| match plane {
        Plane::Free => ground_lifting_line(|_| 1.0, ar, 1e6, twist, n).0,
        Plane::Ground(h) => ground_lifting_line(|_| 1.0, ar, (h + ZT) * C_W / B_T, twist, n).0,
        Plane::Surface(d) => {
            free_surface_lifting_line_loads(|_| 1.0, ar, d * C_W / B_T, twist, n).0
        }
    };
    1.0 - line(&eps) / line(&|_| theta)
}

#[test]
fn rate_induced_downwash_at_the_tail() {
    // (plane, AVL interference, model interference)
    let want = [
        (Plane::Free, 0.0335, 0.0304),
        (Plane::Ground(1.0), 0.0172, 0.0158),
        (Plane::Ground(0.25), 0.0065, 0.0064),
        (Plane::Surface(1.0), 0.0499, 0.0447),
        (Plane::Surface(0.25), 0.0584, 0.0517),
    ];
    for (plane, w_avl, w_model) in want {
        let (_, pair) = avl(plane, true, true);
        let (wing, _) = avl(plane, true, false);
        let (_, alone) = avl(plane, false, true);
        let ratio = pair / alone;
        let m = model(plane, &wing, alone.signum());
        println!(
            "{plane:?}: tail CL_q pair/alone AVL {ratio:.4} (interference {:.4}), model {m:.4} ({:.4})",
            1.0 - ratio,
            1.0 - m
        );
        assert!(
            (1.0 - ratio - w_avl).abs() < 1e-4 && (1.0 - m - w_model).abs() < 1e-4,
            "{plane:?}: {ratio} {m}"
        );
        // The row: the model's term within 25% of AVL's.
        assert!(((1.0 - m) / (1.0 - ratio) - 1.0).abs() < 0.25, "{plane:?}");
    }
}
