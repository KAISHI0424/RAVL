//! T2073: is the flap's tip-heavy span load converged?
//!
//! T2071's AR 8 flapped wing in free air (full-span flap hinged at 0.7
//! chord, −sine strips), lifted by the flap (2°) or by α (2°), with 4, 8
//! and 16 equal chordwise vortices on 24 strips per side (32 vortices,
//! and 48 strips, under theory-slow). Per mesh: the flap's span-load
//! shape over α's at the root and tip strips, and both span
//! efficiencies.
//!
//! Findings:
//! - The tip-heavy flap load is the VLM's converged behaviour, not a
//!   coarse-mesh effect: the tip ratio is 1.161, 1.148, 1.140 and 1.137
//!   at 4, 8, 16 and 32 chordwise vortices (0.3% between the two finest),
//!   the root ratio 0.985 to 0.986, and doubling the strips changes
//!   neither to 1e-4.
//! - The span efficiencies converge too: 0.9547, 0.9557, 0.9563, 0.9567
//!   with the flap against 0.9720 to 0.9721 with α, so the flap's extra
//!   induced drag settles at about 1.6%.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const AR: f64 = 8.0;

/// (CL, span efficiency, strip loads) with `nc` chordwise vortices and
/// `ns` strips per side.
fn run(nc: u32, ns: u32, alpha: f64, d: f64) -> (f64, f64, Vec<f64>) {
    let c = 2.0 / AR;
    let sec =
        |y: f64| format!("SECTION\n0.0 {y} 0.0 {c} 0.0\nCONTROL\nflap 1.0 0.7 0.0 0.0 0.0 1.0\n");
    let text = format!(
        "W\n0.0\n1 0 0.0\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n{nc} 0.0 {ns} -2.0\n{}{}",
        2.0 * c,
        0.25 * c,
        sec(0.0),
        sec(1.0)
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    assert_eq!(mesh.strips.len(), ns as usize);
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
    (
        s.totals.loads.cl,
        s.far_field.value.spanef,
        s.strips.iter().map(|x| x.cnc).collect(),
    )
}

/// (root ratio, tip ratio, e flap, e α).
fn mesh(nc: u32, ns: u32) -> [f64; 4] {
    let (cf, ef, sf) = run(nc, ns, 0.0, 2.0);
    let (ca, ea, sa) = run(nc, ns, 2.0, 0.0);
    let r = |i: usize| (sf[i] / cf) / (sa[i] / ca);
    let out = [r(0), r(sf.len() - 1), ef, ea];
    println!(
        "nc {nc} ns {ns}: root {:.4} tip {:.4} e flap {:.4} alpha {:.4}",
        out[0], out[1], out[2], out[3]
    );
    out
}

#[test]
fn flap_tip_load_converges_chordwise() {
    let want = [
        (4, 0.9847, 1.1607, 0.9547),
        (8, 0.9856, 1.1477, 0.9557),
        (16, 0.9860, 1.1403, 0.9563),
    ];
    let mut last = f64::INFINITY;
    for (nc, root, tip, e) in want {
        let m = mesh(nc, 24);
        assert!(
            (m[0] - root).abs() < 2e-4 && (m[1] - tip).abs() < 2e-4,
            "nc {nc}: {m:?}"
        );
        assert!(
            (m[2] - e).abs() < 2e-4 && (m[3] - 0.9720).abs() < 2e-4,
            "nc {nc}: {m:?}"
        );
        assert!(m[1] < last && m[1] > 1.13, "nc {nc}: {m:?}");
        last = m[1];
    }
}

#[cfg(feature = "theory-slow")]
#[test]
fn flap_tip_load_finest_meshes() {
    let m16 = mesh(16, 24);
    let m32 = mesh(32, 24);
    assert!(
        (m32[1] / m16[1] - 1.0).abs() < 5e-3 && (m32[1] - 1.1368).abs() < 2e-4,
        "{m32:?}"
    );
    assert!((m32[2] - 0.9567).abs() < 2e-4, "{m32:?}");
    let s48 = mesh(16, 48);
    assert!(
        (s48[0] - m16[0]).abs() < 1e-4 && (s48[1] - m16[1]).abs() < 1e-4,
        "{s48:?} {m16:?}"
    );
}
