//! T069: a section between two others. On every pair of neighbouring
//! sections of the AVL samples the ends are exact and the thickness is
//! linear in the span fraction; thick airfoil blends stay one thickness
//! apart and close (T124); NACA hand checks, flat sections, errors and
//! symmetry properties.

use proptest::prelude::*;
use volar_geom::blend::{BlendError, blend_sections};
use volar_geom::naca::naca4;
use volar_geom::outline::closed_outline;
use volar_geom::section::{SectionKind, SectionShape, section_shape};
use volar_io::avl::parse_avl_in;
use volar_testdata::workspace_root;

fn fields(s: &SectionShape) -> [&Vec<f64>; 7] {
    [
        &s.x,
        &s.slope,
        &s.thickness,
        &s.x_lower,
        &s.z_lower,
        &s.x_upper,
        &s.z_upper,
    ]
}

/// Neighbouring section pairs of every sample surface, with a label.
fn sample_pairs() -> Vec<(String, SectionShape, SectionShape)> {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let src = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        for s in &file.surfaces {
            let shapes: Vec<_> = s
                .sections
                .iter()
                .map(|sec| section_shape(sec, &dir).unwrap())
                .collect();
            for (k, w) in shapes.windows(2).enumerate() {
                let label = format!("{name} line {}", s.sections[k].line);
                out.push((label, w[0].clone(), w[1].clone()));
            }
        }
    }
    out
}

fn is_flat2(s: &SectionShape) -> bool {
    s.kind == SectionKind::Flat && s.stations() == 2
}

#[test]
fn every_sample_pair_blends_with_exact_ends_and_linear_thickness() {
    let (mut pairs, mut both_flat, mut thick_pairs) = (0, 0, 0);
    for (label, l, r) in sample_pairs() {
        let at = |f: f64| blend_sections(&l, &r, f).unwrap();
        let (b0, b1) = (at(0.0), at(1.0));
        if is_flat2(&l) && is_flat2(&r) {
            assert_eq!(b0, l, "{label}");
            assert_eq!(b1, r, "{label}");
            both_flat += 1;
        } else {
            // The shaped ends come back exactly; a flat end is the flat
            // plate at the other's stations.
            for (end, shape) in [(&b0, &l), (&b1, &r)] {
                if is_flat2(shape) {
                    assert!(
                        end.thickness.iter().chain(&end.slope).all(|&v| v == 0.0),
                        "{label}"
                    );
                    assert!(
                        end.z_upper.iter().chain(&end.z_lower).all(|&v| v == 0.0),
                        "{label}"
                    );
                } else {
                    for (a, b) in fields(end).into_iter().zip(fields(shape)) {
                        assert_eq!(a, b, "{label}");
                    }
                }
            }
        }
        let n = b0.stations();
        for f in [0.25, 0.5, 0.75] {
            let b = at(f);
            assert_eq!(b.x, b0.x, "{label}");
            for i in 0..n {
                let (t0, t1) = (b0.thickness[i], b1.thickness[i]);
                let lin = t0 + f * (t1 - t0);
                assert!(
                    (b.thickness[i] - lin).abs() <= 1e-16,
                    "{label} f {f} station {i}"
                );
            }
            if l.kind == SectionKind::Airfoil && r.kind == SectionKind::Airfoil {
                for i in 0..n {
                    let dz = b.z_upper[i] - b.z_lower[i];
                    assert_eq!(b.x_upper[i], b.x_lower[i], "{label}");
                    assert!(
                        (dz - b.thickness[i]).abs() <= 1e-15,
                        "{label} f {f} station {i}"
                    );
                }
                if closed_outline(&l).is_ok() && closed_outline(&r).is_ok() {
                    closed_outline(&b).unwrap();
                    if f == 0.5 {
                        thick_pairs += 1;
                    }
                }
            }
        }
        pairs += 1;
    }
    assert_eq!((pairs, both_flat, thick_pairs), EXPECTED);
}

/// (neighbouring pairs, pairs of two flat sections, thick airfoil pairs
/// whose blends close). Every sample pair lines up station by station.
const EXPECTED: (usize, usize, usize) = (399, 185, 145);

#[test]
fn halfway_between_naca_0012_and_0006_is_0009() {
    let (a, b, mid) = (
        naca4(12, [0.0, 1.0]),
        naca4(6, [0.0, 1.0]),
        naca4(9, [0.0, 1.0]),
    );
    let m = blend_sections(&a.into(), &b.into(), 0.5).unwrap();
    let mid: SectionShape = mid.into();
    assert_eq!(m.kind, SectionKind::Naca);
    for (got, want) in fields(&m).into_iter().zip(fields(&mid)) {
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() <= 1e-16, "{g} vs {w}");
        }
    }
}

#[test]
fn flat_next_to_a_shaped_section_is_the_flat_plate_on_its_chord() {
    let naca: SectionShape = naca4(2412, [0.0, 1.0]).into();
    let flat = SectionShape::flat();
    for (l, r, f) in [(&flat, &naca, 0.5), (&naca, &flat, 0.5)] {
        let m = blend_sections(l, r, f).unwrap();
        assert_eq!(m.kind, SectionKind::Naca);
        assert_eq!(m.x, naca.x);
        for i in 0..naca.stations() {
            assert_eq!(m.thickness[i], 0.5 * naca.thickness[i]);
            assert_eq!(m.slope[i], 0.5 * naca.slope[i]);
            let mid = 0.5 * (naca.x_upper[i] + naca.x_lower[i]);
            assert_eq!(m.x_upper[i], 0.5 * mid + 0.5 * naca.x_upper[i]);
            assert_eq!(m.z_upper[i], 0.5 * naca.z_upper[i]);
        }
    }
    // Two flat defaults stay the flat default.
    assert_eq!(blend_sections(&flat, &flat, 0.3).unwrap(), flat);
}

#[test]
fn mixed_naca_and_airfoil_is_an_airfoil() {
    let path = workspace_root().join("reference/avl-3.52/runs/sd7037.dat");
    let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let c = volar_io::coords::read_coordinates(&text).unwrap();
    let (x, y): (Vec<f64>, Vec<f64>) = c.points.iter().map(|p| (p[0], p[1])).unzip();
    let foil: SectionShape = volar_geom::airfoil::section_airfoil(&x, &y, [0.0, 1.0])
        .unwrap()
        .into();
    let naca: SectionShape = naca4(2412, [0.0, 1.0]).into();
    let m = blend_sections(&naca, &foil, 0.4).unwrap();
    assert_eq!(m.kind, SectionKind::Airfoil);
    closed_outline(&m).unwrap();
}

#[test]
fn bad_inputs_are_refused() {
    let a: SectionShape = naca4(12, [0.0, 1.0]).into();
    for f in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
        let e = blend_sections(&a, &a, f).unwrap_err();
        assert!(matches!(e, BlendError::BadFraction(v) if v.to_bits() == f.to_bits()));
    }
    assert_eq!(
        BlendError::BadFraction(1.5).to_string(),
        "span fraction 1.5 is outside 0 to 1"
    );
    let mut short = a.clone();
    for v in [
        &mut short.x,
        &mut short.slope,
        &mut short.thickness,
        &mut short.x_lower,
        &mut short.z_lower,
        &mut short.x_upper,
        &mut short.z_upper,
    ] {
        v.truncate(3);
    }
    let e = blend_sections(&short, &a, 0.5).unwrap_err();
    assert_eq!(e, BlendError::Stations { left: 3, right: 50 });
    assert_eq!(
        e.to_string(),
        "sections have different stations (3 and 50 stations)"
    );
    // Same count, moved stations.
    let mut moved = a.clone();
    moved.x[1] += 1e-3;
    assert_eq!(
        blend_sections(&a, &moved, 0.5),
        Err(BlendError::Stations {
            left: 50,
            right: 50
        })
    );
}

/// Blending is symmetric, stays between the ends, and is linear: the
/// change from f1 to f2 is (f2 - f1) times the change from 0 to 1.
/// Each bound counts the roundings of its check, as multiples of the
/// larger end `scale` (one rounding is at most 1.1e-16 of it):
/// - symmetry, 4e-16: each blend `(1 - f) u + f v` rounds about three
///   times, and the two blends of `p` and `q` round apart;
/// - range, 2e-16: one blend's own roundings past an end;
/// - linearity, 2e-15 (T1352, Kaishi's choice 2026-12-20; 8e-16 failed
///   once under musl): two blends (about six roundings), their
///   difference, and the right side's product and difference, each
///   rounding up to 1.1e-16 of a number as large as `scale`.
fn check_blend(d1: i32, d2: i32, a: f64, b: f64, f1: f64, f2: f64) {
    let l: SectionShape = naca4(d1, [a, b]).into();
    let r: SectionShape = naca4(d2, [a, b]).into();
    check_shapes(&l, &r, f1, f2);
}

/// [`check_blend`]'s three checks on the sections `l` and `r` (the same
/// stations) at the fractions `f1` and `f2`.
fn check_shapes(l: &SectionShape, r: &SectionShape, f1: f64, f2: f64) {
    let (l, r) = (l.clone(), r.clone());
    let p = blend_sections(&l, &r, f1).unwrap();
    let q = blend_sections(&r, &l, 1.0 - f1).unwrap();
    let s = blend_sections(&l, &r, f2).unwrap();
    for k in 1..7 {
        let (lf, rf) = (fields(&l)[k], fields(&r)[k]);
        for i in 0..l.stations() {
            let (u, v) = (lf[i], rf[i]);
            let scale = u.abs().max(v.abs()).max(1e-300);
            let (pv, qv, sv) = (fields(&p)[k][i], fields(&q)[k][i], fields(&s)[k][i]);
            assert!((pv - qv).abs() <= 4e-16 * scale, "field {k} station {i}");
            assert!(
                pv >= u.min(v) - 2e-16 * scale && pv <= u.max(v) + 2e-16 * scale,
                "field {k} station {i}"
            );
            let lin = ((sv - pv) - (f2 - f1) * (v - u)).abs();
            assert!(
                lin <= 2e-15 * scale,
                "field {k} station {i}: {lin:e} of {scale:e}"
            );
        }
    }
}

/// T1352: the case that missed the old 8e-16 linearity bound under musl
/// (CI, train #708).
#[test]
fn blend_musl_case_of_train_708() {
    check_blend(
        607,
        2400,
        0.168_647_175_192_580_68,
        0.982_418_084_624_130_2,
        0.024_076_945_648_438_985,
        0.994_628_824_819_956_4,
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// [`check_blend`] on random NACA 4-digit pairs and fractions.
    #[test]
    fn blending_is_linear_and_symmetric(
        d1 in 0i32..10000, d2 in 0i32..10000, a in 0.0f64..0.4, b in 0.6f64..1.0,
        f1 in 0.0f64..=1.0, f2 in 0.0f64..=1.0,
    ) {
        check_blend(d1, d2, a, b, f1, f2);
    }

    /// T1491: [`check_shapes`] on the samples' neighbouring sections that
    /// share their stations and are not flat plates (airfoil files, NACA
    /// sections), at random fractions.
    #[test]
    fn sample_airfoil_blends_are_linear_and_symmetric(
        k in 0usize..10_000, f1 in 0.0f64..=1.0, f2 in 0.0f64..=1.0,
    ) {
        let pairs = shaped_pairs();
        let (_, l, r) = &pairs[k % pairs.len()];
        check_shapes(l, r, f1, f2);
    }

    /// T1492: a flat plate (AVL's two-station default) blended with a
    /// shaped section is, bit for bit, the blend of the plate at the
    /// shaped side's stations (the fraction-0 or fraction-1 end) with
    /// it, from either side; that blend passes [`check_shapes`].
    #[test]
    fn flat_and_shaped_blend_as_the_plate_at_its_stations(
        d in 0i32..10000, a in 0.0f64..0.4, b in 0.6f64..1.0,
        f1 in 0.0f64..=1.0, f2 in 0.0f64..=1.0,
    ) {
        let shaped: SectionShape = naca4(d, [a, b]).into();
        let flat = flat_plate();
        let plate = blend_sections(flat, &shaped, 0.0).unwrap();
        prop_assert_eq!(&plate.x, &shaped.x);
        prop_assert!(
            [&plate.slope, &plate.thickness, &plate.z_lower, &plate.z_upper]
                .iter()
                .all(|f| f.iter().all(|&v| v == 0.0))
        );
        let one = blend_sections(flat, &shaped, f1).unwrap();
        prop_assert_eq!(&one, &blend_sections(&plate, &shaped, f1).unwrap());
        let other = blend_sections(&shaped, flat, f1).unwrap();
        prop_assert_eq!(&other, &blend_sections(&shaped, &plate, f1).unwrap());
        check_shapes(&plate, &shaped, f1, f2);
    }

    /// T1497: two of AVL's two-station plates blend to the plate at every
    /// fraction, bit for bit; a two-station plate with a plate at a
    /// shaped section's stations (the fraction-0 end of a blend) gives
    /// that wide plate from either side: its stations and zero fields
    /// exactly, its chordwise positions to two roundings.
    #[test]
    fn two_flat_plates_blend_to_a_plate(
        d in 0i32..10000, f in 0.0f64..=1.0,
    ) {
        let flat = flat_plate();
        prop_assert_eq!(&blend_sections(flat, flat, f).unwrap(), flat);
        let shaped: SectionShape = naca4(d, [0.0, 1.0]).into();
        let wide = blend_sections(flat, &shaped, 0.0).unwrap();
        for got in [
            blend_sections(flat, &wide, f).unwrap(),
            blend_sections(&wide, flat, f).unwrap(),
        ] {
            // x is copied; the zero fields stay zero; x_lower and x_upper
            // blend a number with itself, (1 - f) x + f x, two roundings
            // off x (at most 1 on [0, 1]).
            prop_assert_eq!(&got.x, &wide.x);
            for (g, w) in [
                (&got.slope, &wide.slope),
                (&got.thickness, &wide.thickness),
                (&got.z_lower, &wide.z_lower),
                (&got.z_upper, &wide.z_upper),
            ] {
                prop_assert_eq!(g, w);
            }
            for (g, w) in got.x_lower.iter().chain(&got.x_upper)
                .zip(wide.x_lower.iter().chain(&wide.x_upper))
            {
                prop_assert!((g - w).abs() <= 2.3e-16, "{g} vs {w}");
            }
        }
    }
}

/// [`sample_pairs`] whose two sections share their stations, neither a
/// flat plate (read once).
fn shaped_pairs() -> &'static [(String, SectionShape, SectionShape)] {
    static PAIRS: std::sync::OnceLock<Vec<(String, SectionShape, SectionShape)>> =
        std::sync::OnceLock::new();
    PAIRS.get_or_init(|| {
        let out: Vec<_> = sample_pairs()
            .into_iter()
            .filter(|(_, l, r)| {
                l.kind != SectionKind::Flat
                    && r.kind != SectionKind::Flat
                    && l.stations() == r.stations()
                    && l.x == r.x
            })
            .collect();
        assert!(out.len() > 20, "{} shaped pairs", out.len());
        let files = out
            .iter()
            .filter(|(_, l, r)| l.kind == SectionKind::Airfoil && r.kind == SectionKind::Airfoil)
            .count();
        assert!(files > 0, "no pair of airfoil-file sections");
        out
    })
}

/// A flat plate of the samples (two stations, read once).
fn flat_plate() -> &'static SectionShape {
    static FLAT: std::sync::OnceLock<SectionShape> = std::sync::OnceLock::new();
    FLAT.get_or_init(|| {
        sample_pairs()
            .into_iter()
            .find_map(|(_, l, _)| is_flat2(&l).then_some(l))
            .expect("a flat sample section")
    })
}
