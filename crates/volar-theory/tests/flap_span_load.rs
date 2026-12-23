//! T2071: why a flap's span load is less elliptic than α's.
//!
//! T2069's AR 8 flapped wing (span 2, 8 equally spaced chordwise
//! vortices, 24 cosine-spaced strips per side, full-span flap hinged at
//! 0.7 chord) in free air, lifted by the flap (2° at α = 0) or by α (2°,
//! flap 0). Each strip's load `c cl` (`cnc`) over the wing's CL gives
//! the two span-load shapes, compared strip by strip.
//!
//! Theory: in Prandtl's lifting line a uniform section angle, from α or
//! from a flap of uniform effectiveness, gives one load shape. A flap's
//! load differs only if its effectiveness changes along the span.
//!
//! Findings:
//! - The flap's load is lighter inboard and heavier outboard: its shape
//!   over α's is 0.986 at the root, crosses 1 between η 0.63 and 0.68 and rises to
//!   1.148 at the tip strip, monotonically: AVL's effective flap
//!   effectiveness grows towards the tip, and the already tip-heavy load
//!   of the rectangular wing gets heavier. A likely cause is the tip
//!   vortices' downwash varying along the chord (a chordwise camber a
//!   lifting line does not see); this test does not separate it.
//! - Span efficiency 0.956 with the flap, 0.972 with α (T2069).
//! - A lifting line with a span-varying effectiveness was not built:
//!   the effectiveness would have to come from the VLM itself.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const AR: f64 = 8.0;

/// (CL, span efficiency, [(y, cnc)] of the right half's strips, y the
/// strip's leading-edge point, at its middle).
fn run(alpha: f64, d: f64) -> (f64, f64, Vec<(f64, f64)>) {
    let c = 2.0 / AR;
    let sec =
        |y: f64| format!("SECTION\n0.0 {y} 0.0 {c} 0.0\nCONTROL\nflap 1.0 0.7 0.0 0.0 0.0 1.0\n");
    let text = format!(
        "W\n0.0\n1 0 0.0\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 0.0 24 -2.0\n{}{}",
        2.0 * c,
        0.25 * c,
        sec(0.0),
        sec(1.0)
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
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let strips = mesh
        .strips
        .iter()
        .zip(&s.strips)
        .map(|(st, sf)| (st.le.y, sf.cnc))
        .collect();
    (s.totals.loads.cl, s.far_field.value.spanef, strips)
}

#[test]
fn flap_span_load_is_tip_heavy() {
    let (cf, ef, sf) = run(0.0, 2.0);
    let (ca, ea, sa) = run(2.0, 0.0);
    assert_eq!(sf.len(), 24);
    let ratio: Vec<f64> = sf
        .iter()
        .zip(&sa)
        .map(|(f, a)| (f.1 / cf) / (a.1 / ca))
        .collect();
    for ((y, _), r) in sf.iter().zip(&ratio) {
        println!("y {y:.4}: flap shape over alpha shape {r:.5}");
    }
    println!("span efficiency flap {ef:.4}, alpha {ea:.4}");
    assert!(ratio.windows(2).all(|w| w[1] > w[0]), "{ratio:?}");
    assert!((ratio[0] - 0.9856).abs() < 5e-4, "{}", ratio[0]);
    assert!((ratio[23] - 1.1477).abs() < 5e-4, "{}", ratio[23]);
    let cross = sf
        .iter()
        .zip(&ratio)
        .find(|(_, r)| **r > 1.0)
        .map(|(s, _)| s.0)
        .unwrap();
    assert!((cross - 0.6836).abs() < 1e-3, "{cross}");
    assert!(
        (ef - 0.9557).abs() < 5e-4 && (ea - 0.9720).abs() < 5e-4,
        "{ef} {ea}"
    );
}
