//! Strip symmetry and scaling checks (theory plan G4), as property tests on
//! random wings:
//!
//! - Mirror symmetry: a `YDUPLICATE` image ([`image_strips`]) is the exact
//!   mirror of its surface in the plane y = Ydup, and it equals the strips of
//!   the mirrored wing written out as its own surface (sections from the
//!   tip in, with a symmetric spacing so the node layout can't differ).
//! - Similarity: multiplying every length of a wing by k multiplies strip
//!   widths and chords by k and areas by k², and leaves each control point's
//!   fraction of its interval unchanged. This holds whether the lengths are
//!   scaled in the file or with the `SCALE` keyword.

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::spacing::spacer;
use volar_geom::span::section_arc_lengths;
use volar_geom::strips::{Strip, image_strips, surface_area, surface_strips};
use volar_io::avl::parse_avl;

/// A section: leading edge x, y, z, chord, incidence (degrees).
type Sec = [f64; 5];

fn wing_file(span: &str, extra: &str, secs: &[Sec]) -> String {
    let mut s =
        String::from("Symmetry test\n0.0\n0 0 0.0\n1.0 1.0 1.0\n0.0 0.0 0.0\nSURFACE\nWing\n");
    s += &format!("8 1.0 {span}\n{extra}\n");
    for [x, y, z, c, a] in secs {
        s += &format!("SECTION\n{x} {y} {z} {c} {a}\n");
    }
    s
}

/// The strips and `YDUPLICATE` of a one-surface file, or `None` when AVL
/// would stop because two sections land on the same spanwise node (too few
/// strips for the sections; the property tests skip those wings).
fn strips_and_ydup(span: &str, extra: &str, secs: &[Sec]) -> Option<(Vec<Strip>, Option<f64>)> {
    let src = wing_file(span, extra, secs);
    let file = parse_avl(&src).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    let s = &file.surfaces[0];
    surface_strips(s).ok().map(|st| (st, s.y_duplicate))
}

fn strips(span: &str, extra: &str, secs: &[Sec]) -> Option<Vec<Strip>> {
    strips_and_ydup(span, extra, secs).map(|p| p.0)
}

/// Random wing: 2 to 4 sections marching outboard (y increasing, possibly
/// with dihedral steps), positive chords, any sweep and incidence.
fn wing() -> impl Strategy<Value = Vec<Sec>> {
    prop::collection::vec(
        (
            -2.0f64..2.0,
            0.2f64..3.0,
            -1.0f64..1.0,
            0.05f64..3.0,
            -10.0f64..10.0,
        ),
        2..=4,
    )
    .prop_map(|steps| {
        let (mut y, mut z) = (0.0, 0.0);
        steps
            .iter()
            .enumerate()
            .map(|(i, &(x, dy, dz, c, a))| {
                if i > 0 {
                    y += dy;
                    z += dz;
                }
                [x, y, z, c, a]
            })
            .collect()
    })
}

/// Every documented spacing and some blends.
fn spacing() -> impl Strategy<Value = f64> {
    prop::sample::select(vec![0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 0.5, -1.5, 2.5])
}

fn close(a: f64, b: f64, tol: f64, scale: f64) -> bool {
    (a - b).abs() <= tol * scale
}

fn vclose(a: Vec3, b: Vec3, tol: f64, scale: f64) -> bool {
    close(a.x, b.x, tol, scale) && close(a.y, b.y, tol, scale) && close(a.z, b.z, tol, scale)
}

/// Largest length in the wing, for absolute tolerances.
fn size(secs: &[Sec]) -> f64 {
    secs.iter()
        .flat_map(|s| s[..4].iter().map(|v| v.abs()))
        .fold(1.0, f64::max)
}

/// True when an interior section lies (to 1e-9 of the span) halfway
/// between two strip edges of the surface's spacing. MAKESURF moves each
/// interior section to the nearest edge and, on a tie, keeps the first
/// (root-side) one, so a wing and its mirror written tip-first snap to
/// different edges there: the layouts differ by design, not by error.
fn section_on_a_tie(secs: &[Sec], n: usize, ss: f64) -> bool {
    let les: Vec<Vec3> = secs.iter().map(|s| Vec3::new(s[0], s[1], s[2])).collect();
    let yz = section_arc_lengths(&les);
    let span = yz[yz.len() - 1];
    let f = spacer(2 * n + 1, ss);
    let edges: Vec<f64> = (0..=n).map(|k| f[2 * k]).collect();
    yz[1..yz.len() - 1].iter().any(|&y| {
        let mut d: Vec<f64> = edges.iter().map(|e| (y / span - e).abs()).collect();
        d.sort_by(f64::total_cmp);
        d[1] - d[0] <= 1e-9
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// The image is the exact mirror: same chords, widths, incidences and
    /// fractions; every point reflected in y = Ydup; edges swapped so the
    /// image still runs from its first edge to its second in +y.
    #[test]
    fn image_is_the_exact_mirror(
        secs in wing(), n in 1usize..60, ss in spacing(), ydup in -5.0f64..5.0,
    ) {
        let extra = format!("YDUPLICATE\n{ydup}");
        let got = strips_and_ydup(&format!("{n} {ss}"), &extra, &secs);
        prop_assume!(got.is_some());
        let (st, yd) = got.unwrap();
        prop_assert_eq!(yd, Some(ydup));
        let im = image_strips(&st, ydup);
        prop_assert_eq!(im.len(), st.len());
        let mirror = |p: Vec3| Vec3::new(p.x, 2.0 * ydup - p.y, p.z);
        for (s, m) in st.iter().zip(&im) {
            prop_assert_eq!(m.le, mirror(s.le));
            prop_assert_eq!(m.le1, mirror(s.le2));
            prop_assert_eq!(m.le2, mirror(s.le1));
            prop_assert_eq!((m.chord1, m.chord2, m.chord), (s.chord2, s.chord1, s.chord));
            prop_assert_eq!((m.ainc1, m.ainc2, m.ainc), (s.ainc2, s.ainc1, s.ainc));
            prop_assert_eq!((m.width, m.frac, m.section), (s.width, s.frac, s.section));
            prop_assert_eq!(m.tan_le, -s.tan_le);
            // A mirror plane on y = Ydup: reflecting twice gives the point back.
            prop_assert!(vclose(mirror(m.le), s.le, 1e-15, size(&secs) + ydup.abs()));
        }
        prop_assert_eq!(surface_area(&im), surface_area(&st));
    }

    /// The image of a wing equals the mirrored wing built as its own surface
    /// (sections listed from the tip in, so y still increases), strip for
    /// strip in reverse order. Equal and cosine spacing are symmetric, so the
    /// two node layouts agree to round-off.
    #[test]
    fn image_equals_the_explicitly_mirrored_wing(
        secs in wing(), n in 1usize..60, ss in prop::sample::select(vec![0.0f64, 1.0, -1.0, 3.0]),
    ) {
        prop_assume!(!section_on_a_tie(&secs, n, ss));
        let got = strips(&format!("{n} {ss}"), "", &secs);
        prop_assume!(got.is_some());
        let st = got.unwrap();
        let im = image_strips(&st, 0.0);
        let flipped: Vec<Sec> = secs.iter().rev().map(|&[x, y, z, c, a]| [x, -y, z, c, a]).collect();
        let ex = strips(&format!("{n} {ss}"), "", &flipped).unwrap();
        prop_assert_eq!(ex.len(), im.len());
        // Equal spacing is symmetric to round-off. Cosine spacing is
        // symmetric in theory, but AVL's SPACER uses pi = 3.1415926535, so a
        // node and its mirror differ by up to about 1e-11 of the length
        // (theory findings F1); 1e-10 bounds that, 1e-12 would not.
        let tol = if ss.abs() == 1.0 { 1e-10 } else { 1e-12 };
        // The tolerance is on the spanwise node positions (span s); every
        // strip value is interpolated along the span, so a node shift ds
        // moves leading-edge x and the chord by ds times their slope along
        // the span, and the incidence (atan2 of chord-weighted sine and
        // cosine) by up to 2 (c_max / c_min) ds / (shortest interval).
        let l = size(&secs);
        let les: Vec<Vec3> = secs.iter().map(|s| Vec3::new(s[0], s[1], s[2])).collect();
        let yz = section_arc_lengths(&les);
        let span = yz[yz.len() - 1];
        let slope = secs
            .windows(2)
            .zip(yz.windows(2))
            .map(|(w, y)| ((w[1][0] - w[0][0]).abs() + (w[1][3] - w[0][3]).abs()) / (y[1] - y[0]))
            .fold(0.0, f64::max);
        let shortest = yz.windows(2).map(|w| w[1] - w[0]).fold(f64::INFINITY, f64::min);
        let c_max = secs.iter().map(|s| s[3]).fold(0.0, f64::max);
        let c_min = secs.iter().map(|s| s[3]).fold(f64::INFINITY, f64::min);
        let pos_scale = l + span * (1.0 + slope);
        let ainc_scale = 2.0 * (c_max / c_min) * span / shortest;
        for (e, m) in ex.iter().zip(im.iter().rev()) {
            prop_assert!(vclose(e.le1, m.le1, tol, pos_scale), "{:?} vs {:?}", e.le1, m.le1);
            prop_assert!(vclose(e.le2, m.le2, tol, pos_scale), "{:?} vs {:?}", e.le2, m.le2);
            prop_assert!(vclose(e.le, m.le, tol, pos_scale), "{:?} vs {:?}", e.le, m.le);
            prop_assert!(close(e.chord, m.chord, tol, pos_scale));
            prop_assert!(close(e.width, m.width, tol, l));
            prop_assert!(close(e.ainc, m.ainc, tol, ainc_scale), "ainc {} vs {}", e.ainc, m.ainc);
        }
        let (a_ex, _) = surface_area(&ex);
        let (a_im, _) = surface_area(&im);
        prop_assert!(close(a_ex, a_im, tol, a_im.max(l * l)));
    }

    /// Scaling every length by k (in the file, or with `SCALE k k k`)
    /// scales widths and chords by k and strip areas by k², and leaves each
    /// control point's interval fraction where it was.
    #[test]
    fn scaling_the_wing_scales_strips_by_k_and_areas_by_k_squared(
        secs in wing(), n in 1usize..60, ss in spacing(), k in 0.01f64..100.0,
    ) {
        let span = format!("{n} {ss}");
        let got = strips(&span, "", &secs);
        prop_assume!(got.is_some());
        let st = got.unwrap();
        let scaled: Vec<Sec> = secs.iter().map(|&[x, y, z, c, a]| [k * x, k * y, k * z, k * c, a]).collect();
        let by_file = strips(&span, "", &scaled).unwrap();
        let by_keyword = strips(&span, &format!("SCALE\n{k} {k} {k}"), &secs).unwrap();
        // Strip widths are differences of node positions along the whole
        // span, so their round-off is relative to the span, not to the
        // strip: sine spacing's end strips are about 1e-4 of the span wide.
        let span: f64 = st.iter().map(|s| s.width).sum();
        let c_max = secs.iter().map(|s| s[3]).fold(0.0, f64::max);
        for other in [&by_file, &by_keyword] {
            prop_assert_eq!(other.len(), st.len());
            for (s, o) in st.iter().zip(other.iter()) {
                prop_assert!(close(o.frac, s.frac, 1e-12, 1.0), "frac {} vs {}", o.frac, s.frac);
                prop_assert_eq!(o.section, s.section);
                prop_assert!(close(o.width, k * s.width, 1e-12, k * span), "width {} vs {}", o.width, k * s.width);
                prop_assert!(close(o.chord, k * s.chord, 1e-12, k * s.chord), "chord");
                let area = s.width * s.chord;
                prop_assert!(close(o.width * o.chord, k * k * area, 1e-12, k * k * span * c_max));
                prop_assert!(close(o.ainc, s.ainc, 1e-12, 1.0));
            }
            let (a0, c0) = surface_area(&st);
            let (a1, c1) = surface_area(other);
            prop_assert!(close(a1, k * k * a0, 1e-12, k * k * a0));
            prop_assert!(close(c1, k * c0, 1e-12, k * c0));
        }
    }
}

/// The case proptest found on CI (sections at 0, 0.2 and 0.4 with 7 equal
/// strips: the middle section lies exactly halfway between edges 3 and 4).
/// Round-off breaks the tie the same way along each surface's own
/// direction, so the wing puts 4 strips before its middle section and its
/// tip-first mirror also puts 4 before its own, which is 3 on the wing's
/// side: the image and the mirror then differ by design. The guard must
/// spot this case.
#[test]
fn snapping_tie_is_guarded() {
    let secs = [
        [0.0, 0.0, 0.0, 0.05, 0.0],
        [0.0, 0.2, 0.0, 2.9, 0.0],
        [0.0, 0.4, 0.0, 0.05, 0.0],
    ];
    assert!(section_on_a_tie(&secs, 7, 0.0));
    assert!(!section_on_a_tie(&secs, 8, 0.0));
    assert!(section_on_a_tie(&secs, 7, 1.0));
    assert!(!section_on_a_tie(&secs, 8, 1.0));
    let st = strips("7 0.0", "", &secs).unwrap();
    let flipped: Vec<Sec> = secs
        .iter()
        .rev()
        .map(|&[x, y, z, c, a]| [x, -y, z, c, a])
        .collect();
    let ex = strips("7 0.0", "", &flipped).unwrap();
    let count = |v: &[Strip], i: usize| v.iter().filter(|s| s.section == i).count();
    assert_eq!((count(&st, 0), count(&st, 1)), (4, 3));
    assert_eq!((count(&ex, 0), count(&ex, 1)), (4, 3));
    // The image keeps the wing's split: 4 strips next to the root.
    let im = image_strips(&st, 0.0);
    assert_eq!(count(&im, 0), 4);
}
