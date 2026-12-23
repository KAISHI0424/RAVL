//! T470: the gap between AVL's near-field (vortex-force) induced drag and
//! its Trefftz-plane drag, found in T414 on the elliptic wing. Wings of
//! span 2 with half-span strips 32 (equal spacing), AR 8 rectangle,
//! elliptic wing, taper 0.4 with a straight quarter-chord line or a
//! straight trailing edge, and a 30° swept constant-chord wing.
//!
//! Findings:
//! - Two parts. The α part is exact: AVL's wake leaves along the body x
//!   axis, so the near-field induced force points along body x, not along
//!   the free stream: `CD_near = CD_ff cos α` and
//!   `CL_near = CL_ff − CD_ff sin α` on the rectangle from α = 0.01 to
//!   0.2 rad, to 1e-10 apart from a constant 5.7e-9 in the drag (AVL's
//!   truncated 1/(4π) in the near-field kernel, T401, against the
//!   Trefftz plane's exact 1/(2π)).
//! - The planform part comes from swept bound legs. It is zero (below
//!   1e-4 at α = 0.01) on the rectangle for any number of chordwise
//!   vortices and either spacing, and with one chordwise vortex on a wing
//!   whose quarter-chord line is straight (elliptic, taper with straight
//!   c/4). Otherwise the near field misses drag: 7.0%, 3.8%, 2.1%, 1.4%
//!   for 1, 2, 4, 8 chordwise vortices on the 30° swept wing; 3.2%, 2.1%,
//!   1.2%, 0.7% on the tapered wing with a straight trailing edge; for
//!   2, 4, 8, 16 vortices 0.26% to 0.05% (taper, straight c/4) and 1.2%
//!   to 0.33% on the ellipse (cosine spacing; equal spacing keeps more,
//!   1.06% at 2 and 0.37% at 32). Each doubling keeps 0.55 to 0.8 of it,
//!   roughly first order in the chordwise spacing: a swept bound leg's
//!   Kutta-Joukowski force leaves out what the chordwise (trailing) legs
//!   would carry. The Trefftz plane, which AVL's documentation recommends
//!   for induced drag, has no such error.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::wings::EllipticWing;

/// Half wing (y symmetry), root chord `cr` at x = 0, tip leading edge at
/// `xt` with chord `ct`, `nc` chordwise vortices with `Cspace` `cs`.
fn wing(nc: u32, cs: f64, cr: f64, xt: f64, ct: f64) -> String {
    format!(
        "W\n0.0\n1 0 0.0\n{} {cr} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n{nc} {cs} 32 0.0\n\
         SECTION\n0.0 0.0 0.0 {cr} 0.0\nSECTION\n{xt} 1.0 0.0 {ct} 0.0\n",
        cr + ct
    )
}

fn rectangle(nc: u32, cs: f64) -> String {
    wing(nc, cs, 0.25, 0.0, 0.25)
}

fn ellipse(nc: u32, cs: f64) -> String {
    let w = EllipticWing {
        intervals: 32,
        n_span: 1,
        n_chord: nc,
        c_space: cs,
        ..Default::default()
    };
    w.avl_text().unwrap()
}

/// `(CL_near, CD_near, CL_ff, CD_ff)` at `alpha`.
fn loads(text: &str, alpha: f64) -> (f64, f64, f64, f64) {
    let f = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let (t, ff) = (&s.totals.loads, &s.far_field.value);
    (t.cl, t.cd, ff.cl, ff.cd)
}

/// `1 − CD_near/CD_ff` at α = 0.01 (the α part is 5e-5 there).
fn gap(text: &str) -> f64 {
    let (_, cd, _, cdff) = loads(text, 0.01);
    1.0 - cd / cdff
}

#[test]
fn near_field_induced_force_points_along_the_body_axis() {
    for nc in [1, 4] {
        for alpha in [0.01, 0.05, 0.1, 0.2] {
            let (cl, cd, clff, cdff) = loads(&rectangle(nc, 1.0), alpha);
            let drag = cd / (cdff * alpha.cos()) - 1.0;
            let lift = (cl - (clff - cdff * alpha.sin())) / cl;
            println!("nc {nc} alpha {alpha}: drag {drag:.2e} lift {lift:.2e}");
            assert!(
                drag.abs() < 1e-6,
                "nc {nc} alpha {alpha}: CD {cd} vs {cdff}"
            );
            assert!(
                lift.abs() < 1e-6,
                "nc {nc} alpha {alpha}: CL {cl} vs {clff}"
            );
        }
    }
}

#[test]
fn rectangle_and_straight_quarter_chord_have_no_planform_gap() {
    for cs in [1.0, 0.0] {
        for nc in [1, 2, 4, 8, 16] {
            let g = gap(&rectangle(nc, cs));
            assert!(g.abs() < 1e-4, "rectangle nc {nc} cs {cs}: {g}");
        }
    }
    assert!(gap(&ellipse(1, 1.0)).abs() < 1e-4);
    assert!(gap(&wing(1, 1.0, 0.35, 0.25 * (0.35 - 0.14), 0.14)).abs() < 1e-4);
}

/// A named planform family by chordwise vortex count, and the expected
/// gap range at its first count.
type Case = (&'static str, Box<dyn Fn(u32) -> String>, [f64; 2]);

#[test]
fn swept_bound_legs_lose_near_field_drag() {
    let cases: [Case; 4] = [
        (
            "swept 30",
            Box::new(|nc| wing(nc, 1.0, 0.35, 0.5774, 0.35)),
            [0.065, 0.075],
        ),
        (
            "taper, straight TE",
            Box::new(|nc| wing(nc, 1.0, 0.35, 0.21, 0.14)),
            [0.030, 0.035],
        ),
        (
            "taper, straight c/4",
            Box::new(|nc| wing(nc, 1.0, 0.35, 0.0525, 0.14)),
            [0.002, 0.003],
        ),
        (
            "ellipse, cosine",
            Box::new(|nc| ellipse(nc, 1.0)),
            [0.011, 0.013],
        ),
    ];
    for (name, make, first) in cases {
        let ncs: &[u32] = if name.contains("straight c/4") || name.contains("ellipse") {
            &[2, 4, 8, 16]
        } else {
            &[1, 2, 4, 8]
        };
        let g: Vec<f64> = ncs.iter().map(|&nc| gap(&make(nc))).collect();
        println!("{name}: gaps for nc {ncs:?}: {g:?}");
        assert!((first[0]..first[1]).contains(&g[0]), "{name}: {g:?}");
        for w in g.windows(2) {
            // Roughly first order in the chordwise spacing.
            assert!((0.45..0.85).contains(&(w[1] / w[0])), "{name}: {g:?}");
        }
    }
}

#[test]
fn equal_spacing_keeps_a_larger_gap_on_the_ellipse() {
    for nc in [4, 8, 16, 32] {
        let (cos, eq) = (gap(&ellipse(nc, 1.0)), gap(&ellipse(nc, 0.0)));
        assert!(eq > cos && cos > 0.0, "nc {nc}: {cos} {eq}");
    }
    let (g2, g32) = (gap(&ellipse(2, 0.0)), gap(&ellipse(32, 0.0)));
    assert!(
        (0.010..0.011).contains(&g2) && (0.0035..0.0038).contains(&g32),
        "{g2} {g32}"
    );
}
