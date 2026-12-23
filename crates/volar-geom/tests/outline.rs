//! T124: closed section outlines for lofting. On every thick section of the
//! AVL samples and on NACA sections of any designation, the outline is
//! closed, counter-clockwise, simple (no edge crosses another) and has no
//! repeated point; its area is the integral of the thickness; sharp and
//! blunt trailing edges are told apart; flat, crossed and pinched sections
//! are refused with the exact error.

use proptest::prelude::*;
use volar_geom::naca::naca4;
use volar_geom::outline::{Outline, OutlineError, THICKNESS_TOLERANCE, closed_outline};
use volar_geom::section::{SectionKind, SectionShape, section_shape};
use volar_io::avl::parse_avl_in;
use volar_testdata::workspace_root;

/// Every section shape of the AVL sample files, with a label.
fn sample_shapes() -> Vec<(String, SectionShape)> {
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
            for sec in &s.sections {
                let label = format!("{name} line {}", sec.line);
                out.push((label, section_shape(sec, &dir).unwrap()));
            }
        }
    }
    out
}

/// Whether segments `ab` and `cd` cross or touch (including collinear
/// overlap).
fn segments_meet(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let cross = |o: [f64; 2], p: [f64; 2], q: [f64; 2]| {
        (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
    };
    let on = |o: [f64; 2], p: [f64; 2], q: [f64; 2]| {
        q[0] >= o[0].min(p[0])
            && q[0] <= o[0].max(p[0])
            && q[1] >= o[1].min(p[1])
            && q[1] <= o[1].max(p[1])
    };
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    (d1 == 0.0 && on(c, d, a))
        || (d2 == 0.0 && on(c, d, b))
        || (d3 == 0.0 && on(a, b, c))
        || (d4 == 0.0 && on(a, b, d))
}

/// Closed (at least 3 points, the last not repeating the first), no
/// repeated point, counter-clockwise, and simple.
fn check_valid(o: &Outline, label: &str) -> Result<(), String> {
    let p = &o.points;
    let n = p.len();
    if n < 3 {
        return Err(format!("{label}: {n} points"));
    }
    for i in 0..n {
        for j in i + 1..n {
            if p[i] == p[j] {
                return Err(format!("{label}: points {i} and {j} repeat {:?}", p[i]));
            }
        }
    }
    if o.signed_area() <= 0.0 {
        return Err(format!("{label}: area {}", o.signed_area()));
    }
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue; // the two edges at point 0 share it
            }
            let (a, b) = (p[i], p[(i + 1) % n]);
            let (c, d) = (p[j], p[(j + 1) % n]);
            if segments_meet(a, b, c, d) {
                return Err(format!("{label}: edges {i} and {j} meet"));
            }
        }
    }
    Ok(())
}

#[test]
fn every_thick_sample_section_closes_counter_clockwise() {
    let (mut valid, mut flat, mut blunt) = (0, 0, 0);
    let mut sharp = Vec::new();
    let mut noisy = Vec::new();
    let mut errors = Vec::new();
    for (label, s) in sample_shapes() {
        match closed_outline(&s) {
            Ok(o) => {
                check_valid(&o, &label).unwrap();
                let n = s.stations();
                // Starts at the upper trailing edge, then the upper surface
                // to the leading edge, exactly AVL's points.
                for i in 0..n {
                    assert_eq!(
                        o.points[i],
                        [s.x_upper[n - 1 - i], s.z_upper[n - 1 - i]],
                        "{label}"
                    );
                }
                let sharp_le = s.x_upper[0] == s.x_lower[0] && s.z_upper[0] == s.z_lower[0];
                let expected = 2 * n - usize::from(sharp_le) - usize::from(!o.blunt_trailing_edge);
                assert_eq!(o.points.len(), expected, "{label}");
                if s.kind == SectionKind::Airfoil {
                    // Vertical offsets: the polygon's area is the trapezoid
                    // integral of the thickness over the stations' x.
                    let integral: f64 = (1..n)
                        .map(|i| {
                            0.5 * (s.thickness[i] + s.thickness[i - 1])
                                * (s.x_upper[i] - s.x_upper[i - 1])
                        })
                        .sum();
                    assert!((o.signed_area() - integral).abs() <= 1e-15, "{label}");
                }
                valid += 1;
                blunt += usize::from(o.blunt_trailing_edge);
                if !o.blunt_trailing_edge {
                    let gap = (s.z_upper[n - 1] - s.z_lower[n - 1]).abs();
                    assert!(gap < 1e-15, "{label}: {gap}");
                    sharp.push(label);
                }
            }
            Err(OutlineError::NoThickness) => {
                assert!(
                    s.thickness.iter().all(|&t| t.abs() <= THICKNESS_TOLERANCE),
                    "{label}"
                );
                if s.thickness.iter().any(|&t| t != 0.0) {
                    noisy.push(label);
                }
                flat += 1;
            }
            Err(e) => errors.push(format!("{label}: {e}")),
        }
    }
    assert_eq!(errors, Vec::<String>::new());
    assert_eq!((valid, flat, blunt), EXPECTED);
    assert_eq!(sharp, SHARP);
    // The camber-only airfoils of d81 and d81t: thickness noise only.
    let expected_noisy: Vec<String> = ["d81", "d81t"]
        .iter()
        .flat_map(|f| [208, 214, 220, 226].map(|l| format!("{f}.avl line {l}")))
        .collect();
    assert_eq!(noisy, expected_noisy);
}

/// (closed outlines, flat sections refused, blunt trailing edges) on the
/// 520 sample sections: every thick sample section (the 178 of T036) closes,
/// and all but [`SHARP`] end in a blunt trailing edge (AVL's NACA thickness
/// is the open one; the sample airfoil files are open too).
const EXPECTED: (usize, usize, usize) = (178, 342, 176);

/// The sample sections with a closed trailing edge: AVL's extraction leaves
/// 5e-17 between its two points, which is no gap (task T2576).
const SHARP: [&str; 2] = ["d81.avl line 40", "d81t.avl line 40"];

#[test]
fn naca_0012_hand_values() {
    let o = closed_outline(&naca4(12, [0.0, 1.0]).into()).unwrap();
    // AVL's NACA thickness keeps the published open trailing edge: half
    // thickness 5 t 0.0021 = 0.00126 chord on each side, joined by the
    // closing edge from lower to upper.
    assert!(o.blunt_trailing_edge);
    let n = o.points.len();
    assert_eq!(n, 2 * 50 - 1);
    let (te_up, te_low) = (o.points[0], o.points[n - 1]);
    assert_eq!(te_up[0], 1.0);
    assert_eq!(te_low[0], 1.0);
    assert!(
        (te_up[1] - 0.00126).abs() <= 1e-15 && te_low[1] == -te_up[1],
        "{te_up:?}"
    );
    // One leading-edge point at the origin, in the middle.
    assert_eq!(o.points[49], [0.0, 0.0]);
    // Symmetric: point i mirrors point n - 1 - i.
    for i in 0..n {
        assert_eq!(
            o.points[i],
            [o.points[n - 1 - i][0], -o.points[n - 1 - i][1]]
        );
    }
}

fn shape(thickness: Vec<f64>, z_upper: Vec<f64>, z_lower: Vec<f64>) -> SectionShape {
    let n = thickness.len();
    let x: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
    SectionShape {
        kind: SectionKind::Airfoil,
        slope: vec![0.0; n],
        thickness,
        x_lower: x.clone(),
        x_upper: x.clone(),
        x,
        z_lower,
        z_upper,
    }
}

#[test]
fn sharp_trailing_edge_is_one_point() {
    let s = shape(
        vec![0.0, 0.2, 0.0],
        vec![0.0, 0.1, 0.0],
        vec![0.0, -0.1, 0.0],
    );
    let o = closed_outline(&s).unwrap();
    assert!(!o.blunt_trailing_edge);
    assert_eq!(
        o.points,
        vec![[1.0, 0.0], [0.5, 0.1], [0.0, 0.0], [0.5, -0.1]]
    );
    assert_eq!(o.signed_area(), 0.1);
}

#[test]
fn blunt_edges_keep_both_points() {
    let s = shape(
        vec![0.1, 0.2, 0.1],
        vec![0.05, 0.1, 0.05],
        vec![-0.05, -0.1, -0.05],
    );
    let o = closed_outline(&s).unwrap();
    assert!(o.blunt_trailing_edge);
    assert_eq!(
        o.points,
        vec![
            [1.0, 0.05],
            [0.5, 0.1],
            [0.0, 0.05],
            [0.0, -0.05],
            [0.5, -0.1],
            [1.0, -0.05]
        ]
    );
    check_valid(&o, "blunt").unwrap();
}

#[test]
fn bad_sections_are_refused() {
    assert_eq!(
        closed_outline(&SectionShape::flat()),
        Err(OutlineError::NoThickness)
    );
    assert_eq!(
        closed_outline(&SectionShape::zero_camber()),
        Err(OutlineError::NoThickness)
    );
    // Noise within the tolerance is flat; beyond it, crossed.
    let noise = shape(
        vec![0.0, -1e-12, 1e-12],
        vec![0.0, -5e-13, 5e-13],
        vec![0.0, 5e-13, -5e-13],
    );
    assert_eq!(closed_outline(&noise), Err(OutlineError::NoThickness));
    let beyond = shape(
        vec![0.0, -1.01e-12, 0.1],
        vec![0.0, 0.0, 0.05],
        vec![0.0, 0.0, -0.05],
    );
    assert_eq!(
        closed_outline(&beyond),
        Err(OutlineError::NegativeThickness { station: 1 })
    );
    let crossed = shape(
        vec![0.0, -0.2, 0.0],
        vec![0.0, -0.1, 0.0],
        vec![0.0, 0.1, 0.0],
    );
    assert_eq!(
        closed_outline(&crossed),
        Err(OutlineError::NegativeThickness { station: 1 })
    );
    let pinched = shape(
        vec![0.0, 0.2, 0.0, 0.2, 0.0],
        vec![0.0, 0.1, 0.0, 0.1, 0.0],
        vec![0.0, -0.1, 0.0, -0.1, 0.0],
    );
    let e = closed_outline(&pinched).unwrap_err();
    assert_eq!(e, OutlineError::Pinched { station: 2 });
    assert_eq!(e.to_string(), "upper and lower surfaces touch at station 3");
    assert_eq!(
        OutlineError::NegativeThickness { station: 1 }.to_string(),
        "negative thickness at station 2"
    );
    assert_eq!(
        OutlineError::NoThickness.to_string(),
        "section has no thickness"
    );
}

/// The outline polygon built independently from the shape: upper surface
/// trailing edge to leading edge, then the lower surface, dropping the
/// lower points that repeat the upper leading or trailing edge.
fn raw_points(s: &SectionShape) -> Vec<[f64; 2]> {
    let n = s.stations();
    let mut p: Vec<[f64; 2]> = (0..n).rev().map(|i| [s.x_upper[i], s.z_upper[i]]).collect();
    for i in 0..n {
        let q = [s.x_lower[i], s.z_lower[i]];
        if !((i == 0 || i == n - 1) && q == [s.x_upper[i], s.z_upper[i]]) {
            p.push(q);
        }
    }
    p
}

#[test]
fn naca_sections_fold_only_with_camber_far_forward() {
    // AVL's camber height ahead of the maximum camber is not the published
    // one (see `volar_geom::naca`): with the maximum camber at 10 % or 20 %
    // chord the offset surfaces of a strongly cambered or very thick
    // section fold over. Every other 4-digit section closes.
    let mut refused = std::collections::BTreeMap::new();
    for des in 1..10000 {
        if des % 100 == 0 {
            continue;
        }
        let s: SectionShape = naca4(des, [0.0, 1.0]).into();
        match closed_outline(&s) {
            Ok(o) => check_valid(&o, &format!("NACA {des:04}")).unwrap(),
            Err(OutlineError::SelfIntersecting { first, second }) => {
                let p = raw_points(&s);
                let n = p.len();
                assert!(segments_meet(
                    p[first],
                    p[(first + 1) % n],
                    p[second],
                    p[(second + 1) % n]
                ));
                *refused.entry((des / 1000, des / 100 % 10)).or_insert(0) += 1;
            }
            Err(e) => panic!("NACA {des:04}: {e}"),
        }
    }
    let expected: std::collections::BTreeMap<(i32, i32), i32> = [
        ((2, 1), 15),
        ((3, 1), 90),
        ((4, 1), 99),
        ((5, 1), 99),
        ((5, 2), 7),
        ((6, 1), 99),
        ((6, 2), 23),
        ((7, 1), 99),
        ((7, 2), 60),
        ((8, 1), 99),
        ((8, 2), 92),
        ((9, 1), 99),
        ((9, 2), 99),
    ]
    .into_iter()
    .collect();
    assert_eq!(refused, expected);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// With the maximum camber at 30 % chord or further aft (or none), every
    /// NACA section, over any range of the chord, gives a valid outline.
    #[test]
    fn naca_outlines_are_valid(c in 0i32..10, p in 3i32..10, t in 1i32..100, a in 0.0f64..0.4, b in 0.6f64..1.0) {
        for des in [1000 * c + 100 * p + t, t] {
            let o = closed_outline(&naca4(des, [a, b]).into());
            prop_assert!(o.is_ok(), "NACA {des:04}: {o:?}");
            let r = check_valid(&o.unwrap(), &format!("NACA {des:04}"));
            prop_assert!(r.is_ok(), "{r:?}");
        }
    }

    /// Any refusal names two edges that really meet.
    #[test]
    fn refusals_name_real_crossings(des in 1i32..10000, a in 0.0f64..0.4, b in 0.6f64..1.0) {
        let s: SectionShape = naca4(des, [a, b]).into();
        match closed_outline(&s) {
            Ok(o) => prop_assert!(check_valid(&o, "ok").is_ok()),
            Err(OutlineError::SelfIntersecting { first, second }) => {
                let p = raw_points(&s);
                let n = p.len();
                prop_assert!(segments_meet(p[first], p[(first + 1) % n], p[second], p[(second + 1) % n]));
            }
            Err(OutlineError::NoThickness) => prop_assert_eq!(des % 100, 0),
            Err(e) => prop_assert!(false, "NACA {des:04}: {e}"),
        }
    }
}
