//! T480: one chordwise vortex on cambered sections. The T461 tunnel (a
//! wing of chord 1 from AVL's `IYsym = 1` plane to a wall at y = 1, the
//! far wall's N image pairs as one more surface to y = 1 + 2N) with NACA
//! 2412 and 4412 camber lines and `Nchord 1`: one vortex at c/4, one
//! control point at 3c/4, whose normal AVL tilts by the camber slope there
//! (as `atan`, T430). The lumped-vortex element then gives
//! `cl ∝ sin(α − θ)`, `θ = atan z'(3/4)`, so the zero-lift angle is
//! `atan(sin α / (cos α − cl(α)/cl(0)))` from two angles, exactly θ.
//!
//! Findings (1 strip per unit span, α 0 and 0.05 rad):
//! - The zero-lift angle carries a small `1/N` drift from the local
//!   velocity in AVL's force (the trailing legs' downwash at the bound
//!   vortex): −0.0388875, −0.0388788, −0.0388741, −0.0388717 rad for 2412
//!   at N 4, 8, 16, 32. Richardson from 16 and 32 gives `atan z'(3/4)`
//!   within 4e-7 (2412) and 8e-7 (4412) relative (the row's 0.5%).
//! - The lumped vortex overstates the zero-lift angle of thin-airfoil
//!   theory by 7.2% (2412: −2.227° against −2.077°) and 7.1% (4412), and
//!   its quarter-chord moment is zero (thin-airfoil −0.053 and −0.106):
//!   one chordwise vortex sees camber only through the slope at 3c/4.
//! - The secant definition `−cl(0) α/(cl(α) − cl(0))` used by T461 is off
//!   by 0.2% here (the sine's curvature).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{naca4_camber_slope, thin_airfoil};

const ALPHA: f64 = 0.05;
const CSPACE: f64 = 1.0;
/// (NACA digits, m, p).
const SECTIONS: [(&str, f64, f64); 2] = [("2412", 0.02, 0.4), ("4412", 0.04, 0.4)];

/// Wing [0, 1] plus `n` far-wall image pairs.
fn tunnel(naca: &str, n: u32, nc: u32, ns: u32) -> String {
    let sec = |y: f64, m: u32| format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nNACA\n{naca}\n");
    let mut s = format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} {CSPACE}\nCOMPONENT\n1\n{}{}",
        sec(0.0, ns),
        sec(1.0, ns)
    );
    if n > 0 {
        let m = 2 * n * ns;
        s += &format!(
            "SURFACE\nImages\n{nc} {CSPACE}\nCOMPONENT\n1\n{}{}",
            sec(1.0, m),
            sec(1.0 + 2.0 * f64::from(n), m)
        );
    }
    s
}

/// `Test` surface (cl, cm about c/4) at `alpha`.
fn loads(naca: &str, n: u32, nc: u32, ns: u32, alpha: f64) -> (f64, f64) {
    let f = parse_avl(&tunnel(naca, n, nc, ns)).unwrap();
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
    (s.surfaces[0].cl, s.surfaces[0].cm.y)
}

fn zl(naca: &str, n: u32) -> f64 {
    let (c0, _) = loads(naca, n, 1, 1, 0.0);
    let (c1, _) = loads(naca, n, 1, 1, ALPHA);
    (ALPHA.sin() / (ALPHA.cos() - c1 / c0)).atan()
}
#[test]
fn one_vortex_zero_lift_angle_is_the_three_quarter_chord_slope() {
    for (naca, m, p) in SECTIONS {
        let theta = naca4_camber_slope(m, p, 0.75).atan();
        let (thin, cm_thin) = thin_airfoil(|x| naca4_camber_slope(m, p, x), 400);
        let v: Vec<f64> = [8u32, 16, 32].iter().map(|&n| zl(naca, n)).collect();
        let rich = 2.0 * v[2] - v[1];
        println!(
            "{naca}: atan z'(3/4) {theta:.8}, N 8/16/32 {v:.8?}, Richardson {rich:.8}, thin airfoil {thin:.6}"
        );
        // Drifting toward theta as 1/N.
        assert!(v[0] < v[1] && v[1] < v[2] && v[2] < theta, "{v:?}");
        assert!((rich / theta - 1.0).abs() < 2e-6, "{naca}: {rich} {theta}");
        // 7% beyond thin-airfoil theory, and no quarter-chord moment.
        let gap = theta / thin - 1.0;
        assert!(gap > 0.065 && gap < 0.075, "{naca}: {gap}");
        let (_, cm) = loads(naca, 16, 1, 1, 0.0);
        assert!(
            cm.abs() < 1e-12 && cm_thin < -0.05,
            "{naca}: {cm} {cm_thin}"
        );
    }
}
