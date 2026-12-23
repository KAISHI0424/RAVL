//! T1862: the formula blocks of docs/theory/image-planes.md and
//! docs/theory/plate-interference.md.
//!
//! Image planes: on VOLAR's `vvor`, the image part of the velocity (with the
//! plane minus without it) equals the field of the horseshoe mirrored to
//! (x, y, 2 Zsym − z) with circulation −Γ for iZsym = +1 and +Γ for
//! iZsym = −1, at random points, to 1e-12 of the speed. Wieselsberger's
//! factor on the page is the one `volar_theory::plots` draws.
//!
//! Plate interference: with the page's point-vortex law, one plate of
//! n lumped-vortex panels gets cl = 2π and cm_c/4 = 0 for every n, and two
//! plates in tandem far apart follow (1 − cl_2/cl_1) s → 1.

use volar_aero::influence::{CoreSize, FieldPoint, Horseshoe, ImagePlanes, vvor};
use volar_geom::Vec3;
use volar_testdata::doc_blocks;
use volar_theory::analytic::plates_flat_2d;

fn field(planes: ImagePlanes, h: Horseshoe, p: Vec3) -> Vec3 {
    let core = CoreSize {
        chord_fraction: 0.0,
        width_fraction: 0.0,
    };
    vvor(
        1.0,
        &planes,
        &core,
        &[h],
        &[FieldPoint { r: p, component: 2 }],
        false,
    )[0]
}

#[test]
fn image_vortices_follow_the_page() {
    let blocks = doc_blocks("docs/theory/image-planes.md", "text");
    let rules = blocks
        .iter()
        .find(|b| b.starts_with("plane at z = Zsym"))
        .expect("the image block");
    assert!(rules.contains("image of a point (x, y, z) is (x, y, 2 Zsym − z)"));
    assert!(rules.contains("solid wall:          image circulation −Γ   (iZsym = +1)"));
    assert!(rules.contains("constant pressure:   image circulation +Γ   (iZsym = −1)"));
    let zsym = -0.7;
    let none = ImagePlanes {
        iysym: 0,
        ysym: 0.0,
        izsym: 0,
        zsym,
    };
    // Deterministic points and horseshoes (64-bit LCG).
    let mut s: u64 = 12345;
    let mut rnd = || {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (s >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    let mut checked = 0;
    for _ in 0..200 {
        let a = Vec3::new(rnd(), rnd() * 2.0, rnd() * 0.3);
        let b = Vec3::new(
            a.x + rnd() * 0.2,
            a.y + 0.3 + rnd().abs(),
            a.z + rnd() * 0.1,
        );
        let h = Horseshoe {
            a,
            b,
            component: 1,
            chord: 0.5,
        };
        let p = Vec3::new(rnd() * 2.0, rnd() * 2.0, rnd());
        let mirror = |v: Vec3| Vec3::new(v.x, v.y, 2.0 * zsym - v.z);
        let m = Horseshoe {
            a: mirror(a),
            b: mirror(b),
            ..h
        };
        let free = field(none, h, p);
        let mirrored = field(none, m, p);
        for (izsym, sign) in [(1, -1.0), (-1, 1.0)] {
            let with = field(ImagePlanes { izsym, ..none }, h, p);
            let image = with - free;
            let want = mirrored * sign;
            let d = image - want;
            let scale = free.length().max(mirrored.length());
            assert!(
                d.length() <= 1e-12 * scale,
                "iZsym {izsym}: image {image:?} vs {want:?}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 400);
    let wiesel = blocks
        .iter()
        .find(|b| b.contains("Wieselsberger") || b.contains("σ = "))
        .expect("the ground-effect block");
    assert!(
        wiesel.contains("σ = (1 − 1.32 h/b) / (1.05 + 7.4 h/b)"),
        "{wiesel}"
    );
}

#[test]
fn plates_follow_the_page() {
    let blocks = doc_blocks("docs/theory/plate-interference.md", "text");
    assert!(blocks.iter().any(|b| b.starts_with(
        "w = −Γ (x − x0) / (2π r²),   r² = (x − x0)² + (z − z0)²\n\
         cl = 2 ΣΓ / (V c),   cm_c/4 = −2 ΣΓ (x − c/4) / (V c²)   (per plate)"
    )));
    assert!(blocks.iter().any(|b| {
        b.contains("cl_1 ≈ 2π + cl_2/(2s),   cl_2 ≈ 2π − cl_1/(2s)   →   (1 − cl_2/cl_1) s → 1")
    }));
    let two_pi = 2.0 * std::f64::consts::PI;
    for n in 1..=24 {
        let [(cl, cm)] = plates_flat_2d(&[(0.0, 0.0)], None, n)[..] else {
            panic!("one plate");
        };
        assert!((cl - two_pi).abs() <= 1e-12 * two_pi, "n {n}: cl {cl}");
        assert!(cm.abs() <= 1e-12, "n {n}: cm {cm}");
    }
    let mut last = f64::INFINITY;
    for s in [10.0, 30.0, 100.0, 300.0] {
        let r = plates_flat_2d(&[(0.0, 0.0), (s, 0.0)], None, 8);
        let k = (1.0 - r[1].0 / r[0].0) * s;
        let err = (k - 1.0).abs();
        assert!(err < last, "s {s}: {k}");
        last = err;
    }
    assert!(last < 0.01, "{last}");
}
