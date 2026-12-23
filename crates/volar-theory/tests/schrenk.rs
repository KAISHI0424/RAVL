//! T438: Schrenk's approximation for the span load of untwisted, unswept
//! (straight quarter-chord line) tapered wings ([`schrenk_span_load`]:
//! the mean of the planform and the ellipse of equal area) and Prandtl's
//! lifting line ([`lifting_line_span_load`]) against the lattice's strip
//! loads `c cl / (CL c̄)` (FS's `CNC`), at taper 0.3, 0.5 and 1 and AR 4,
//! 8 and 12, between 20% and 80% of the semispan.
//!
//! Findings (8 chordwise vortices, 24 cosine strips per half wing):
//! - Schrenk is within 3.7% for the tapered wings (taper 0.3 and 0.5) at
//!   every aspect ratio, and 3.9% to 6.7% off for rectangular wings (the
//!   row's 6% fails for the rectangular AR 4 wing): it under-loads the
//!   inboard span and over-loads the tip region of a rectangular wing.
//! - The lifting line is closer than Schrenk on every wing (largest gap
//!   0.9% to 5.0%), but not at every station: near 60% semispan Schrenk
//!   happens to be closer on the taper-0.3 wings. The lifting line's gap
//!   is largest on rectangular low-AR wings, a lifting-surface effect
//!   (the lattice's load is 2% more centre-heavy even at AR 12).

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{lifting_line_span_load, schrenk_span_load};

/// Half wing (y symmetry) of span 2, aspect ratio `ar`, taper `taper`,
/// straight quarter-chord line on x = 0.
fn wing(ar: f64, taper: f64) -> String {
    let mean = 2.0 / ar;
    let root = 2.0 * mean / (1.0 + taper);
    let tip = taper * root;
    format!(
        "W\n0.0\n1 0 0.0\n{} {mean} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 24 1.0\n\
         SECTION\n{} 0.0 0.0 {root} 0.0\nSECTION\n{} 1.0 0.0 {tip} 0.0\n",
        2.0 * mean,
        -root / 4.0,
        -tip / 4.0
    )
}

/// Largest |lattice/estimate − 1| over 0.2 <= η <= 0.8, for Schrenk and
/// for the lifting line.
fn gaps(ar: f64, taper: f64) -> (f64, f64) {
    let f = parse_avl(&wing(ar, taper)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.05,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let norm = s.totals.loads.cl * 2.0 / ar;
    let chord = |eta: f64| 1.0 - (1.0 - taper) * eta;
    let (mut schrenk, mut ll) = (0.0f64, 0.0f64);
    let mut n = 0;
    for (st, fs) in mesh.strips.iter().zip(&s.strips) {
        let eta = st.le.y; // span 2
        if !(0.2..=0.8).contains(&eta) {
            continue;
        }
        n += 1;
        let load = fs.cnc / norm;
        schrenk = schrenk.max((load / schrenk_span_load(chord, eta) - 1.0).abs());
        ll = ll.max((load / lifting_line_span_load(chord, ar, |_| 1.0, 60, eta) - 1.0).abs());
    }
    assert!(n >= 10, "{n} strips in range");
    (schrenk, ll)
}

#[test]
fn span_loads_against_schrenk_and_lifting_line() {
    for ar in [4.0, 8.0, 12.0] {
        let (rect, rect_ll) = gaps(ar, 1.0);
        assert!(rect < 0.07, "AR {ar} rectangular: Schrenk {rect}");
        assert!(rect_ll < rect, "AR {ar} rectangular: {rect_ll} {rect}");
        for taper in [0.3, 0.5] {
            let (sch, ll) = gaps(ar, taper);
            assert!(sch < 0.04, "AR {ar} taper {taper}: Schrenk {sch}");
            assert!(sch < rect, "AR {ar} taper {taper}: {sch} {rect}");
            assert!(ll < sch, "AR {ar} taper {taper}: {ll} {sch}");
        }
        assert!(rect_ll < 0.055, "AR {ar}: {rect_ll}");
    }
}
