//! T352: the Prandtl-Glauert check. AVL's `VORVELC` works in coordinates
//! whose x is divided by `beta` = sqrt(1 - Mach^2), so the normalwash AIC of
//! a flat wing (control-point normals along z) at Mach M equals the Mach-0
//! AIC of the same wing stretched by 1/beta in x.
//!
//! Three Mach numbers give a `beta` that is exactly a power of two (1/32,
//! 1/128, 1/256): dividing by it is exact, so on Linux the two matrices agree
//! bit for bit (elsewhere to 1e-12 of the row's size, as in T078). Everyday
//! Mach numbers (0.3, 0.6, 0.8, 0.95) agree to 4e-13 / beta^2 of the row's
//! size. The wings
//! are real `.avl` files (swept, tapered, with symmetry planes and two
//! surfaces) written with every x (`Xle`, `Chord`) multiplied by 1/beta.
//! Negative checks: the unstretched wing at Mach 0 and a wing stretched by
//! the wrong factor both differ, so the test can fail.

use volar_aero::{Aic, core_size, image_planes, normalwash_aic, prandtl_glauert};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;

/// Mach numbers whose `prandtl_glauert` is exactly a power of two
/// (1/32, 1/128, 1/256). No Mach number below 0.999 does that: near
/// beta = 1/2, 1/4, ... no double M has sqrt(1 - M*M) round to the power
/// of two (checked by stepping M by ulps), so the bit-for-bit check needs
/// Mach numbers this close to 1.
const EXACT: [(f64, f64); 3] = [
    (0.999_511_599_482_467_3, 0.031_25),
    (0.999_969_481_956_199_5, 0.007_812_5),
    (0.999_992_370_576_364_7, 0.003_906_25),
];

/// Everyday Mach numbers: beta is not a power of two, so dividing x by
/// beta inside `VORVELC` and stretching the wing by 1/beta round
/// differently; the matrices agree to [`EVERYDAY_TOL`] / beta^2 of the
/// row's size (the round-off grows as the wing stretches: seen on Linux,
/// 6e-15 at Mach 0.3, 3e-14 at 0.6, 4.7e-13 at 0.8, 1.05e-12 at 0.95).
const EVERYDAY: [f64; 4] = [0.3, 0.6, 0.8, 0.95];
const EVERYDAY_TOL: f64 = 4e-13;

/// A flat two-surface configuration with every x multiplied by `sx`: a
/// swept, tapered three-section wing (mirrored by YDUPLICATE when there is
/// no y plane) and a flat tail above it.
/// `iysym`/`izsym` set the image planes; `mach` goes in the header.
fn avl_text(sx: f64, mach: f64, iysym: i32, izsym: i32) -> String {
    let x = |v: f64| format!("{:e}", v * sx);
    format!(
        "PG check wing\n{mach:e}\n{iysym} {izsym} -0.35\n4.0 0.8 5.0\n{x0} 0.0 0.1\n\
         SURFACE\nWing\n7 1.0 9 -2.0\n{ydup}\
         SECTION\n{xa} 0.0 0.0 {ca} 0.0\n\
         SECTION\n{xb} 1.2 0.0 {cb} 0.0\n\
         SECTION\n{xc} 2.5 0.0 {cc} 0.0\n\
         SURFACE\nTail\n4 0.0 5 1.0\n\
         SECTION\n{xd} 0.3 0.4 {cd} 0.0\n\
         SECTION\n{xe} 1.1 0.4 {ce} 0.0\n",
        // AVL refuses YDUPLICATE together with an iYsym plane.
        ydup = if iysym == 0 { "YDUPLICATE\n0.0\n" } else { "" },
        x0 = x(0.25),
        xa = x(0.0),
        ca = x(1.0),
        xb = x(0.375),
        cb = x(0.75),
        xc = x(0.875),
        cc = x(0.4375),
        xd = x(3.0),
        cd = x(0.5),
        xe = x(3.25),
        ce = x(0.3125),
    )
}

fn aic(sx: f64, mach: f64, iysym: i32, izsym: i32) -> (Aic, Mesh) {
    let text = avl_text(sx, mach, iysym, izsym);
    let dir = std::env::temp_dir();
    let file = load_avl_bytes(text.as_bytes(), &dir).unwrap_or_else(|e| panic!("{e}\n{text}"));
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let a = normalwash_aic(
        &mesh,
        beta,
        &image_planes(&file.header),
        &core_size(&file.header),
    );
    (a, mesh)
}

/// The largest difference between two matrices, measured per row against
/// that row's size; zero when every entry has the same bits.
fn worst(a: &Aic, b: &Aic) -> f64 {
    assert_eq!(a.n, b.n);
    assert_eq!(a.lvnc, b.lvnc);
    let mut worst: f64 = 0.0;
    for i in 0..a.n {
        let scale = a.row(i).iter().map(|x| x.abs()).sum::<f64>().max(1e-300);
        for (x, y) in a.row(i).iter().zip(b.row(i)) {
            if x.to_bits() != y.to_bits() {
                worst = worst.max(((x - y).abs() / scale).max(f64::MIN_POSITIVE));
            }
        }
    }
    worst
}

const PLANES: [(i32, i32); 4] = [(0, 0), (1, 0), (-1, 0), (0, 1)];
#[test]
fn the_mach_numbers_give_exact_powers_of_two() {
    for (m, beta) in EXACT {
        assert_eq!(prandtl_glauert(m).unwrap().to_bits(), beta.to_bits(), "{m}");
        assert_eq!(
            beta.to_bits() & ((1u64 << 52) - 1),
            0,
            "{beta} is a power of two"
        );
        // The value survives the trip through the .avl text.
        assert_eq!(
            format!("{m:e}").parse::<f64>().unwrap().to_bits(),
            m.to_bits()
        );
    }
}

#[test]
fn the_wing_is_flat_and_meshes() {
    let (a, mesh) = aic(1.0, 0.0, 0, 0);
    // 7 x 9 on the wing and its image, 4 x 5 on the tail.
    assert_eq!(a.n, 2 * 63 + 20);
    for v in &mesh.vortices {
        assert_eq!(v.normal_control.x, 0.0);
        assert_eq!(v.normal_control.y, 0.0);
        assert_eq!(v.normal_control.z, 1.0);
    }
}

#[test]
fn mach_aic_equals_stretched_mach_zero_aic() {
    let mut checked = 0;
    for (m, beta) in EXACT {
        for (iysym, izsym) in PLANES {
            let (at_mach, mesh_m) = aic(1.0, m, iysym, izsym);
            let (stretched, mesh_s) = aic(1.0 / beta, 0.0, iysym, izsym);
            // The stretched mesh is the same mesh with x scaled exactly.
            assert_eq!(mesh_m.vortices.len(), mesh_s.vortices.len());
            for (u, v) in mesh_m.vortices.iter().zip(&mesh_s.vortices) {
                assert_eq!(u.control_point.x / beta, v.control_point.x);
                assert_eq!(u.control_point.y, v.control_point.y);
                assert_eq!(u.left.x / beta, v.left.x);
                assert_eq!(u.right.x / beta, v.right.x);
            }
            let w = worst(&at_mach, &stretched);
            let what = format!("beta {beta} (Mach {m}), planes ({iysym}, {izsym})");
            if volar_testdata::GLIBC_MATH {
                assert_eq!(w, 0.0, "{what}: not bit for bit");
            } else {
                assert!(w <= 1e-12, "{what}: {w:e}");
            }
            let wing = if iysym == 0 { 2 * 63 } else { 63 };
            assert_eq!(at_mach.n, wing + 20, "{what}");
            checked += at_mach.n * at_mach.n;
        }
    }
    assert_eq!(checked, 3 * (2 * 146 * 146 + 2 * 83 * 83));
}

#[test]
fn everyday_mach_aic_equals_stretched_mach_zero_aic_to_round_off() {
    let mut worst_seen: f64 = 0.0;
    for m in EVERYDAY {
        let beta = prandtl_glauert(m).unwrap();
        for (iysym, izsym) in PLANES {
            let (at_mach, _) = aic(1.0, m, iysym, izsym);
            let (stretched, _) = aic(1.0 / beta, 0.0, iysym, izsym);
            let w = worst(&at_mach, &stretched);
            let tol = EVERYDAY_TOL / (beta * beta);
            assert!(
                w <= tol,
                "Mach {m}, planes ({iysym}, {izsym}): {w:e} > {tol:e}"
            );
            worst_seen = worst_seen.max(w);
        }
    }
    // Rounding does show up (the identity is not trivially bit for bit here).
    assert!(worst_seen > 0.0);
}

#[test]
fn the_check_can_fail() {
    for (m, beta) in EXACT
        .into_iter()
        .chain(EVERYDAY.map(|m| (m, prandtl_glauert(m).unwrap())))
    {
        let (at_mach, _) = aic(1.0, m, 1, 0);
        // Not stretched: compressibility changes the matrix.
        let (plain, _) = aic(1.0, 0.0, 1, 0);
        assert!(worst(&at_mach, &plain) > 1e-3, "beta {beta}");
        // Stretched by beta instead of 1/beta.
        let (squeezed, _) = aic(beta, 0.0, 1, 0);
        assert!(worst(&at_mach, &squeezed) > 1e-3, "beta {beta}");
    }
}
