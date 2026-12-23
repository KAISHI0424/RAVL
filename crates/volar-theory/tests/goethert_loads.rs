//! T439: the Prandtl-Glauert (Göthert) rule on span loads and moments,
//! extending T149 (lift slope). AVL's compressible solution of a planar
//! wing at Mach M is the incompressible solution of the wing with every x
//! stretched by 1/β (β = √(1 − M²)), with the same angles (α, twist): a
//! swept, tapered, twisted planar wing at Mach 0.3, 0.5 and 0.7 against
//! its stretched copy at Mach 0, reference point stretched too.
//!
//! Findings (planar wing, all to round-off, 1e-12 relative):
//! - Strip loads `c cl` (FS's `CNC`, the circulation), CL, the near-field
//!   CD and the Trefftz-plane CDi are equal. The forces need no 1/β²
//!   factor: AVL's reference area is the unstretched one in both runs.
//! - The pitching moment scales with the x arms: `Cm(M) = β Cm(stretched)`,
//!   so the neutral point, in the wing's own x, is `β` times the
//!   stretched wing's: compressibility moves `Xnp` aft in chords by
//!   exactly the stretch of the swept planform's lift centroid.
//!
//! With dihedral the identity is no longer exact (CL 1e-4 to 2e-3 apart
//! at 8.5° to 17° dihedral, Mach 0.3 to 0.7; swept or not). AVL's kernel
//! (`aic.f` VORVELC) returns the perturbation u divided by β, as the
//! Prandtl-Glauert potential `φ(x/β, y, z)` gives, while the stretched
//! wing's u is not divided. The bound legs of a non-planar wing induce u
//! on each other, and u enters the Kutta-Joukowski force, a term of
//! second order in the perturbation: on an untwisted wing the relative
//! gap is proportional to CL, and it grows with Mach.

use std::path::Path;

use volar_aero::{OperatingPoint, Solution, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const MACHS: [f64; 3] = [0.3, 0.5, 0.7];
const XREF: f64 = 0.3;

/// Half wing (y symmetry) of span 2: root chord 0.6 at incidence 2°, tip
/// chord 0.25 at −1° (untwisted with dihedral), tip 0.5 aft and `z_tip`
/// up; every x times `xs`,
/// reference point at x = 0.3 `xs`, header Sref/Cref unstretched.
fn wing(xs: f64, z_tip: f64) -> String {
    let (root, tip) = if z_tip == 0.0 {
        (2.0, -1.0)
    } else {
        (0.0, 0.0)
    };
    format!(
        "T\n0.0\n1 0 0.0\n0.85 0.425 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 1.0 12 1.0\n\
         SECTION\n0.0 0.0 0.0 {} {root}\nSECTION\n{} 1.0 {z_tip} {} {tip}\n",
        XREF * xs,
        0.6 * xs,
        0.5 * xs,
        0.25 * xs
    )
}

fn run(xs: f64, mach: f64, alpha: f64) -> Solution {
    run_z(xs, 0.0, mach, alpha)
}

fn run_z(xs: f64, z_tip: f64, mach: f64, alpha: f64) -> Solution {
    let f = parse_avl(&wing(xs, z_tip)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    solve(&f, &mesh, &op, &[]).unwrap()
}

fn close(a: f64, b: f64, what: &str) {
    assert!(
        (a - b).abs() <= 1e-12 * a.abs().max(b.abs()),
        "{what}: {a} {b}"
    );
}

/// `Xnp` (x of the neutral point, in the run's own x) by central
/// differences at α = ±0.01: `xref − cref dCm/dCL`.
fn xnp(xs: f64, mach: f64) -> f64 {
    let (p, m) = (run(xs, mach, 0.01), run(xs, mach, -0.01));
    let dcm = p.totals.loads.cm.y - m.totals.loads.cm.y;
    let dcl = p.totals.loads.cl - m.totals.loads.cl;
    XREF * xs - 0.425 * dcm / dcl
}

#[test]
fn compressible_loads_equal_the_stretched_wing() {
    for mach in MACHS {
        let beta = (1.0 - mach * mach).sqrt();
        let at_mach = run(1.0, mach, 0.05);
        let stretched = run(1.0 / beta, 0.0, 0.05);
        let (a, b) = (&at_mach.totals.loads, &stretched.totals.loads);
        close(a.cl, b.cl, "CL");
        close(a.cd, b.cd, "CD");
        close(
            at_mach.far_field.value.cd,
            stretched.far_field.value.cd,
            "CDff",
        );
        close(a.cm.y, beta * b.cm.y, "Cm");
        let peak = at_mach
            .strips
            .iter()
            .map(|s| s.cnc.abs())
            .fold(0.0, f64::max);
        for (k, (sa, sb)) in at_mach.strips.iter().zip(&stretched.strips).enumerate() {
            assert!(
                (sa.cnc - sb.cnc).abs() <= 1e-12 * peak,
                "M {mach} strip {k}: {} {}",
                sa.cnc,
                sb.cnc
            );
        }
        // Compressibility raises the lift.
        assert!(a.cl > run(1.0, 0.0, 0.05).totals.loads.cl);
        // Neutral point in the wing's own x.
        let (x_mach, x_stretched) = (xnp(1.0, mach), xnp(1.0 / beta, 0.0));
        assert!(
            (x_mach - beta * x_stretched).abs() <= 1e-10 * x_mach.abs(),
            "M {mach}: Xnp {x_mach} against {}",
            beta * x_stretched
        );
    }
}

#[test]
fn dihedral_breaks_the_identity_at_second_order() {
    let gap = |z: f64, mach: f64, alpha: f64| {
        let beta = (1.0f64 - mach * mach).sqrt();
        let a = run_z(1.0, z, mach, alpha).totals.loads.cl;
        let s = run_z(1.0 / beta, z, 0.0, alpha).totals.loads.cl;
        (a / s - 1.0, a)
    };
    for z in [0.15, 0.3] {
        let ((low, _), (high, cl)) = (gap(z, 0.3, 0.05), gap(z, 0.7, 0.05));
        assert!(
            low > 1e-5 && high > low && high < 5e-3,
            "z {z}: {low} {high}"
        );
        // Second order: the relative gap is proportional to the load.
        let (half, cl_half) = gap(z, 0.7, 0.025);
        let r = (high / cl) / (half / cl_half);
        assert!((r - 1.0).abs() < 0.05, "z {z}: {high} {half} ({r})");
    }
}
