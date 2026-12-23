//! T2075: a part-span flap's induced drag.
//!
//! T2069's AR 8 wing in free air (span 2, 8 equally spaced chordwise
//! vortices, 32 −sine strips per side) with the flap (hinged at 0.7
//! chord) on the inner 50% or 70% of the span (a third section at the
//! flap's end), lifted by the flap at 2°, and by α at 2° for reference.
//! AVL's Trefftz span efficiency.
//!
//! Theory: Prandtl's lifting line (`analytic::lifting_line_load`, 1600
//! terms for the step) with the section angle stepping to zero at the
//! flap's end.
//!
//! Findings:
//! - The flap's end costs span efficiency, as the lifting line says:
//!   e 0.555 (inner 50%) and 0.799 (inner 70%) against the line's 0.540
//!   and 0.792, within 2.8% and 0.9%; with α (no step) AVL's 0.972 is
//!   3.7% above the line's 0.937.
//! - Over α's e (removing the plain wing's own gap): AVL 0.571 and 0.822,
//!   the line 0.576 and 0.845 (0.9% and 2.7% apart). The full-span flap
//!   of T2069 (e 0.956) shows the line's assumption of one load shape
//!   misses 1.7%; the part-span flaps' gaps are of that size.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::lifting_line_load;

const AR: f64 = 8.0;

/// AVL's Trefftz span efficiency with the flap on |η| < `end`, at flap
/// `d` and `alpha` (degrees).
fn avl_e(end: f64, d: f64, alpha: f64) -> f64 {
    let c = 2.0 / AR;
    let ctl = "CONTROL\nflap 1.0 0.7 0.0 0.0 0.0 1.0\n";
    let text = format!(
        "W\n0.0\n1 0 0.0\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 0.0 32 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\n{ctl}SECTION\n0.0 {end} 0.0 {c} 0.0\n{ctl}\
         SECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c,
        0.25 * c
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: alpha.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![d],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    solve(&f, &mesh, &op, &[]).unwrap().far_field.value.spanef
}

#[test]
fn part_span_flap_span_efficiency() {
    let (_, line_alpha) = lifting_line_load(|_| 1.0, AR, |_| 0.05, 1600);
    let avl_alpha = avl_e(0.5, 0.0, 2.0);
    println!("alpha: AVL e {avl_alpha:.4}, lifting line {line_alpha:.4}");
    assert!((avl_alpha - 0.9718).abs() < 5e-4 && (line_alpha - 0.9367).abs() < 5e-4);
    // (flap end, AVL e, line e, direct gap, gap over α's e)
    for (end, e_avl, e_line, gap, gap_rel) in [
        (0.5, 0.5548, 0.5397, 0.028, 0.009),
        (0.7, 0.7990, 0.7917, 0.009, 0.027),
    ] {
        let ea = avl_e(end, 2.0, 0.0);
        let (_, el) = lifting_line_load(
            |_| 1.0,
            AR,
            |eta: f64| if eta.abs() < end { 0.05 } else { 0.0 },
            1600,
        );
        let (g, gr) = (ea / el - 1.0, 1.0 - (ea / avl_alpha) / (el / line_alpha));
        println!(
            "flap to {end}: AVL e {ea:.4}, line {el:.4} (gap {g:.4}); over alpha's: {:.4} {:.4} (gap {gr:.4})",
            ea / avl_alpha,
            el / line_alpha
        );
        assert!(
            (ea - e_avl).abs() < 5e-4 && (el - e_line).abs() < 5e-4,
            "{end}: {ea} {el}"
        );
        assert!(
            (g - gap).abs() < 1.5e-3 && (gr - gap_rel).abs() < 1.5e-3,
            "{end}: {g} {gr}"
        );
    }
}
