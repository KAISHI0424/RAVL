//! T312: `YDUPLICATE` images in `Mesh::from_avl`, as property tests. On
//! generated one-surface files (spans, sweeps, dihedrals, twists, chords,
//! `Ydup`, Nspan/Nchord and spacings, NACA camber and thickness, with or
//! without a `CONTROL`), the image surface that follows the surface mirrors
//! it about the plane y = `Ydup` strip by strip and vortex by vortex, the way
//! AVL's `SDUPL` (amake.f) copies it:
//! - points (leading edges, vortex legs, control points, hinge points,
//!   thickness nodes) mirror exactly (`-y + 2 Ydup`, AVL's `YOFF`), with
//!   each strip's and element's two edges swapped (`RLE1` <- `RLE2`, ...);
//! - chords, widths, incidences, polars, slopes and the viscous flag are
//!   copied, `TANLE` changes sign, the edge incidences swap;
//! - the hinge axis mirrors (y negated), the control gains become
//!   `-gain * SgnDup`;
//! - the source points stay zero and `TANTE` 0 (SDUPL sets neither);
//! - the normals and axes, which ENCALC computes again on the image, are
//!   the parent's mirrored (normals: y negated; spanwise axis: x and z
//!   negated, since the image runs the other way), to 1e-12, or to the
//!   rounding of the mirrored corners over the strip width when that is
//!   larger (`mirror_tol`), and the
//!   normals' control derivatives are `SgnDup` times the parent's mirrored.
//!
//! Mutating any line of `image_strips`, `image_vortices`, `image_controls`
//! (deflections and hinge axes) or `image_thickness_nodes` fails this test.
//! (`StripControl::gain` of an image is not in the mesh: ENCALC uses the
//! per-vortex deflections.)

use std::path::Path;

use proptest::prelude::*;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::{Mesh, Strip, VortexElement};

type V = volar_geom::vec::Vec3;

#[derive(Debug, Clone)]
struct Sec {
    x: f64,
    dy: f64,
    z: f64,
    chord: f64,
    ainc: f64,
    naca: u32,
}

#[derive(Debug, Clone)]
struct Control {
    gain: f64,
    xhinge: f64,
    axis: (f64, f64, f64),
    sgn_dup: f64,
}

#[derive(Debug, Clone)]
struct Case {
    n_chord: u32,
    c_space: f64,
    n_span: u32,
    s_space: f64,
    y_dup: f64,
    y0: f64,
    secs: Vec<Sec>,
    control: Option<Control>,
}

/// Values with few decimals, so that the file text holds them exactly.
fn dec(lo: i32, hi: i32, scale: f64) -> impl Strategy<Value = f64> {
    (lo..=hi).prop_map(move |i| f64::from(i) / scale)
}

fn sec() -> impl Strategy<Value = Sec> {
    (
        dec(-200, 200, 100.0),
        dec(1, 300, 100.0),
        dec(-100, 100, 100.0),
        dec(10, 300, 100.0),
        dec(-80, 80, 10.0),
        prop::sample::select(vec![0u32, 12, 2412, 4415, 6409, 9318]),
    )
        .prop_map(|(x, dy, z, chord, ainc, naca)| Sec {
            x,
            dy,
            z,
            chord,
            ainc,
            naca,
        })
}

fn control() -> impl Strategy<Value = Control> {
    (
        dec(-200, 200, 100.0),
        dec(50, 90, 100.0),
        (dec(-10, 10, 10.0), dec(-10, 10, 10.0), dec(-10, 10, 10.0)),
        prop::sample::select(vec![1.0, -1.0]),
    )
        .prop_map(|(gain, xhinge, axis, sgn_dup)| Control {
            gain,
            xhinge,
            axis,
            sgn_dup,
        })
}

fn case() -> impl Strategy<Value = Case> {
    (
        1u32..=8,
        dec(-30, 30, 10.0),
        4u32..=16,
        dec(-30, 30, 10.0),
        dec(-300, 300, 100.0),
        dec(-200, 200, 100.0),
        prop::collection::vec(sec(), 2..=4),
        prop::option::of(control()),
    )
        .prop_map(
            |(n_chord, c_space, n_span, s_space, y_dup, y0, secs, control)| Case {
                n_chord,
                c_space,
                n_span,
                s_space,
                y_dup,
                y0,
                secs,
                control,
            },
        )
}

/// The `.avl` text of `c`: one surface with its `YDUPLICATE`, sections at
/// increasing y from `y0`.
fn text(c: &Case) -> String {
    let mut t = String::from("Generated\n0.0\n0 0 0.0\n1.0 1.0 1.0\n0.0 0.0 0.0\nSURFACE\nWing\n");
    t += &format!(
        "{} {} {} {}\nYDUPLICATE\n{}\n",
        c.n_chord, c.c_space, c.n_span, c.s_space, c.y_dup
    );
    let mut y = c.y0;
    for s in &c.secs {
        t += &format!(
            "SECTION\n{} {} {} {} {}\nNACA\n{:04}\n",
            s.x, y, s.z, s.chord, s.ainc, s.naca
        );
        if let Some(k) = &c.control {
            t += &format!(
                "CONTROL\nflap {} {} {} {} {} {}\n",
                k.gain, k.xhinge, k.axis.0, k.axis.1, k.axis.2, k.sgn_dup
            );
        }
        y += s.dy;
    }
    t
}

fn mirror(p: V, y_dup: f64) -> V {
    V::new(p.x, -p.y + 2.0 * y_dup, p.z)
}

fn mirror_dir(d: V) -> V {
    V::new(d.x, -d.y, d.z)
}

/// `a` and `b` agree to `tol` of their size (at least 1).
fn close(a: V, b: V, tol: f64) -> bool {
    let size = a.length().max(b.length()).max(1.0);
    (a - b).length() <= tol * size
}

/// The tolerance on what ENCALC computes again on a mirrored strip (its
/// spanwise axis, Trefftz normal and the vortex normals built on them):
/// 1e-12, or 4 times
/// the rounding of the mirrored corners (`EPSILON (|2 Ydup| + |y|)`) over
/// the strip's width, whichever is larger.
fn mirror_tol(p: &Strip, y_dup: f64) -> f64 {
    let y = p.le_left.y.abs().max(p.le_right.y.abs());
    let rounding = f64::EPSILON * (2.0 * y_dup.abs() + y) / p.width;
    (4.0 * rounding).max(1e-12)
}

fn check_strip(p: &Strip, i: &Strip, y: f64) -> Result<(), TestCaseError> {
    prop_assert_eq!(i.le, mirror(p.le, y));
    prop_assert_eq!(i.le_left, mirror(p.le_right, y));
    prop_assert_eq!(i.le_right, mirror(p.le_left, y));
    prop_assert_eq!(
        (i.chord, i.chord_left, i.chord_right),
        (p.chord, p.chord_right, p.chord_left)
    );
    prop_assert_eq!(i.width, p.width);
    prop_assert_eq!(i.tan_le, -p.tan_le);
    prop_assert_eq!(i.tan_te, 0.0);
    prop_assert_eq!(i.incidence, p.incidence);
    prop_assert_eq!(
        i.incidence_edges,
        [p.incidence_edges[1], p.incidence_edges[0]]
    );
    prop_assert_eq!(i.polar, p.polar);
    prop_assert_eq!(i.viscous, p.viscous);
    prop_assert_eq!(i.n_vortices, p.n_vortices);
    prop_assert_eq!(i.hinges.len(), p.hinges.len());
    for (hi, hp) in i.hinges.iter().zip(&p.hinges) {
        prop_assert_eq!(hi.axis, mirror_dir(hp.axis));
        prop_assert_eq!(hi.point, mirror(hp.point, y));
        prop_assert_eq!(hi.duplicate_sign, hp.duplicate_sign);
    }
    // ENCALC's axes on the image: the spanwise axis runs the other way.
    // ENCALC builds it (and the normals) from the image's own corners, which carry the
    // rounding of `-y + 2 Ydup` (half an ulp of |y| + |2 Ydup|) at each
    // end; divided by the strip's length that is the axis's own rounding
    // (Kaishi, 2026-12-06: 1e-12 or 4 times that bound, whichever is
    // larger; 3,000 random cases stay under 0.8 times the bound).
    let s = p.spanwise;
    prop_assert!(close(i.spanwise, V::new(-s.x, s.y, -s.z), mirror_tol(p, y)));
    // The Trefftz-plane normal (ENSY, ENSZ) comes from the same corners,
    // so it carries the same rounding.
    let tol = mirror_tol(p, y);
    prop_assert!((i.trefftz_normal_y + p.trefftz_normal_y).abs() <= tol);
    prop_assert!((i.trefftz_normal_z - p.trefftz_normal_z).abs() <= tol);
    prop_assert!(close(
        i.reference_point,
        mirror(p.reference_point, y),
        1e-12
    ));
    Ok(())
}

fn check_vortex(
    p: &VortexElement,
    i: &VortexElement,
    y: f64,
    sgn: &[f64],
    tol: f64,
) -> Result<(), TestCaseError> {
    prop_assert_eq!(i.left, mirror(p.right, y));
    prop_assert_eq!(i.right, mirror(p.left, y));
    prop_assert_eq!(i.center, mirror(p.center, y));
    prop_assert_eq!(i.control_point, mirror(p.control_point, y));
    prop_assert_eq!(i.source_point, V::ZERO);
    prop_assert_eq!((i.dx, i.strip_chord), (p.dx, p.strip_chord));
    prop_assert_eq!(
        (i.slope_control, i.slope_vortex),
        (p.slope_control, p.slope_vortex)
    );
    prop_assert_eq!(
        (i.component, i.enforce_flow_tangency, i.sees_freestream),
        (p.component, p.enforce_flow_tangency, p.sees_freestream)
    );
    let gains: Vec<f64> = p
        .control_gain
        .iter()
        .zip(sgn)
        .map(|(g, s)| -g * s)
        .collect();
    prop_assert_eq!(&i.control_gain, &gains);
    // Thickness nodes: the two edges swap and mirror.
    let [p1, p2] = &p.aft_nodes;
    let [i1, i2] = &i.aft_nodes;
    for (a, b) in [(i1, p2), (i2, p1)] {
        prop_assert_eq!(a.xy, [b.xy[0], -b.xy[1] + 2.0 * y]);
        prop_assert_eq!((a.z_lower, a.z_upper), (b.z_lower, b.z_upper));
    }
    // ENCALC's normals on the mirrored geometry.
    // `tol`: the strip's `mirror_tol` (the normals are built on its axes).
    prop_assert!(close(i.normal_control, mirror_dir(p.normal_control), tol));
    prop_assert!(close(i.normal_vortex, mirror_dir(p.normal_vortex), tol));
    // Their derivatives per control: the hinge axis and the normal both
    // mirror (their cross product picks up a minus) and the gain becomes
    // -gain * SgnDup, so the image's derivative is SgnDup times the
    // parent's mirrored.
    prop_assert_eq!(i.normal_control_d.len(), sgn.len());
    prop_assert_eq!(i.normal_vortex_d.len(), sgn.len());
    for (n, s) in sgn.iter().enumerate() {
        for (a, b) in [
            (i.normal_control_d[n], p.normal_control_d[n]),
            (i.normal_vortex_d[n], p.normal_vortex_d[n]),
        ] {
            prop_assert!(close(a, mirror_dir(b) * *s, tol), "{a} {b} {s}");
        }
    }
    Ok(())
}

fn check(c: &Case) -> Result<(), TestCaseError> {
    let t = text(c);
    let file = load_avl_bytes(t.as_bytes(), Path::new("."));
    // Too few strips for the sections: AVL stops (T219's test covers it).
    if let Err(e) = &file {
        prop_assume!(!e.message.contains("Cannot adjust spanwise spacing"));
    }
    let file =
        file.map_err(|e| TestCaseError::fail(format!("{t}\nline {}: {}", e.line, e.message)))?;
    let mesh = Mesh::from_avl(&file, Path::new("."), false)
        .map_err(|e| TestCaseError::fail(format!("{t}\n{e}")))?;
    mesh.validate()
        .map_err(|e| TestCaseError::fail(format!("{e:?}")))?;
    prop_assert_eq!(mesh.surfaces.len(), 2);
    let (s, im) = (&mesh.surfaces[0], &mesh.surfaces[1]);
    prop_assert!(!s.reflected && im.reflected);
    prop_assert_eq!(&im.name, "Wing (YDUP)");
    prop_assert_eq!((im.n_span, im.n_chord), (s.n_span, s.n_chord));
    prop_assert_eq!(im.first_strip, s.n_span);
    prop_assert_eq!(im.first_vortex, s.n_span * s.n_chord);
    prop_assert_eq!(
        (im.area, im.mean_chord, im.component),
        (s.area, s.mean_chord, s.component)
    );
    prop_assert_eq!(mesh.strips.len(), 2 * s.n_span);
    let sgn: Vec<f64> = c.control.iter().map(|k| k.sgn_dup).collect();
    let n = s.n_span;
    for k in 0..n {
        let (p, i) = (&mesh.strips[k], &mesh.strips[n + k]);
        prop_assert_eq!((p.surface, i.surface), (0, 1));
        check_strip(p, i, c.y_dup)?;
        for v in 0..p.n_vortices {
            check_vortex(
                &mesh.vortices[p.first_vortex + v],
                &mesh.vortices[i.first_vortex + v],
                c.y_dup,
                &sgn,
                mirror_tol(p, c.y_dup),
            )?;
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn images_mirror_their_surface(c in case()) {
        check(&c)?;
    }
}

/// One hand case per kind of input, so that a failure names it.
#[test]
fn hand_cases() {
    let sec = |x, dy, z, chord, ainc, naca| Sec {
        x,
        dy,
        z,
        chord,
        ainc,
        naca,
    };
    let base = Case {
        n_chord: 4,
        c_space: 1.0,
        n_span: 6,
        s_space: -2.0,
        y_dup: 0.0,
        y0: 0.0,
        secs: vec![
            sec(0.0, 2.0, 0.0, 1.0, 2.0, 2412),
            sec(0.5, 1.0, 0.3, 0.5, -1.0, 12),
        ],
        control: Some(Control {
            gain: 1.0,
            xhinge: 0.7,
            axis: (0.0, 1.0, 0.0),
            sgn_dup: -1.0,
        }),
    };
    // On the plane y = 0, off it, a surface crossing the plane, no control.
    for (y_dup, y0, control) in [
        (0.0, 0.0, true),
        (1.25, 2.0, true),
        (-0.75, -1.0, true),
        (0.5, 0.0, false),
    ] {
        let c = Case {
            y_dup,
            y0,
            control: if control { base.control.clone() } else { None },
            ..base.clone()
        };
        check(&c).unwrap_or_else(|e| panic!("Ydup {y_dup}, y0 {y0}: {e}"));
    }
}

/// The case proptest found (on macOS CI, 2026-12-06): narrow, steep
/// strips (dy 0.01 over 14 strips, dz 0.11) with the plane at Ydup 2.41.
/// The image's spanwise axis is 1.01e-12 off the mirrored parent's, the
/// rounding of `-y + 2 Ydup` over a short strip; `mirror_tol` allows it.
#[test]
fn narrow_steep_strips_off_the_plane() {
    let sec = |z| Sec {
        x: 0.0,
        dy: 0.01,
        z,
        chord: 0.1,
        ainc: 0.0,
        naca: 0,
    };
    let c = Case {
        n_chord: 1,
        c_space: 0.0,
        n_span: 14,
        s_space: 1.9,
        y_dup: 2.41,
        y0: 0.35,
        secs: vec![sec(-0.36), sec(-0.25)],
        control: None,
    };
    check(&c).unwrap();
    // The axis really is off by more than 1e-12 here, so the case keeps
    // testing the rounding bound.
    let f = load_avl_bytes(text(&c).as_bytes(), Path::new(".")).unwrap();
    let m = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let n = m.strips.len() / 2;
    let worst = (0..n)
        .map(|k| {
            let (p, i) = (&m.strips[k], &m.strips[n + k]);
            let s = p.spanwise;
            (i.spanwise - V::new(-s.x, s.y, -s.z)).length()
        })
        .fold(0.0, f64::max);
    assert!(worst > 1e-12, "{worst:e}");
}
