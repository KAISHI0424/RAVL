//! T139: the SRDVELC probe data (`tests/data/probes/srdvelc.txt`, probe
//! `srdvelc`) is complete and physically sound, ready for the port (T073).
//!
//! Checks on AVL's own numbers, so a broken probe or a mistaken column
//! layout shows up now rather than as a confusing port failure later.

use volar_testdata::workspace_root;

/// `PI4INV` in AVL's SRDVELC (not exactly 1/(4 pi)).
const PI4INV: f64 = 0.079577472;

struct Row {
    p: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    beta: f64,
    rcore: f64,
    us: [f64; 3],
    ud: [[f64; 3]; 3],
}

fn rows() -> Vec<Row> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/probes/srdvelc.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!(v.len(), 23, "{l}");
            let t = |i: usize| [v[i], v[i + 1], v[i + 2]];
            Row {
                p: t(0),
                a: t(3),
                b: t(6),
                beta: v[9],
                rcore: v[10],
                us: t(11),
                ud: [t(14), t(17), t(20)],
            }
        })
        .collect()
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn finite(r: &Row) -> bool {
    r.us.iter()
        .chain(r.ud.iter().flatten())
        .all(|v| v.is_finite())
}

#[test]
fn enough_rows_of_every_kind() {
    let rows = rows();
    assert_eq!(rows.len(), 2 * 27 + 80);
    assert!(rows.iter().any(|r| r.beta == 1.0) && rows.iter().any(|r| r.beta == 0.6));
    for c in [0.0, 1.0e-4, 0.05, 0.5] {
        assert!(rows.iter().any(|r| r.rcore == c), "core {c}");
    }
}

#[test]
fn only_coreless_points_on_the_segment_line_or_empty_segments_divide_by_zero() {
    let rows = rows();
    let bad: Vec<&Row> = rows.iter().filter(|r| !finite(r)).collect();
    assert!(!bad.is_empty(), "the data should include AVL's 0/0 cases");
    for r in bad {
        // DEN = RCORE^2 |B - A|^2 + |(A - P) x (B - P)|^2 is zero there.
        let on_line = norm(cross(sub(r.p, r.a), sub(r.b, r.a))) == 0.0;
        assert!(
            on_line && (r.rcore == 0.0 || r.a == r.b),
            "p {:?} a {:?} b {:?}",
            r.p,
            r.a,
            r.b
        );
    }
}

#[test]
fn reversing_the_segment_changes_nothing() {
    // The random part comes in pairs: the segment, then the same reversed.
    let rows = rows();
    let random = &rows[54..];
    for pair in random.chunks(2) {
        let (r, s) = (&pair[0], &pair[1]);
        assert_eq!((r.p, r.a, r.b), (s.p, s.b, s.a));
        for k in 0..3 {
            assert!(
                (r.us[k] - s.us[k]).abs() <= 1e-14 * norm(r.us).max(1e-300),
                "{:?} {:?}",
                r.us,
                s.us
            );
            for j in 0..3 {
                let scale = r.ud.iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()));
                assert!((r.ud[k][j] - s.ud[k][j]).abs() <= 1e-14 * scale.max(1e-300));
            }
        }
    }
}

#[test]
fn mirroring_in_y_flips_the_y_parts() {
    let rows = rows();
    let s = [1.0, -1.0, 1.0];
    let mut checked = 0;
    for r in &rows {
        let m = rows.iter().find(|m| {
            m.beta == r.beta
                && m.rcore == r.rcore
                && m.p == [r.p[0], -r.p[1], r.p[2]]
                && m.a == [r.a[0], -r.a[1], r.a[2]]
                && m.b == [r.b[0], -r.b[1], r.b[2]]
                && r.p[1] > 0.0
        });
        let Some(m) = m else { continue };
        for k in 0..3 {
            assert!((m.us[k] - s[k] * r.us[k]).abs() <= 1e-14 * norm(r.us));
            for j in 0..3 {
                assert!(
                    (m.ud[k][j] - s[k] * s[j] * r.ud[k][j]).abs()
                        <= 1e-13 * r.ud[k][j].abs().max(1e-3)
                );
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 2, "the mirror pair at Mach 0 and 0.8");
}

#[test]
fn far_away_the_source_looks_like_a_point_source() {
    // |P - M| >> L: US = s * PI4INV * L * (P - M) / |P - M|^3 (beta = 1),
    // with s = +1 for every far-field row. At 1e6 lengths AVL's formula
    // is off by about 2e-3 in double precision (cancellation between terms
    // near |P|; the exact value of the same formula, in 60-digit decimal
    // arithmetic, agrees with the point source to 1e-12), so the check holds
    // to 1e-2 only; that still catches a wrong sign, scale or column. The
    // port must reproduce AVL's rounding, not the exact value.
    let rows = rows();
    let mut signs = Vec::new();
    for r in rows.iter().filter(|r| norm(r.p) > 1.0e5 && r.beta == 1.0) {
        let l = norm(sub(r.b, r.a));
        let mid = [
            (r.a[0] + r.b[0]) / 2.0,
            (r.a[1] + r.b[1]) / 2.0,
            (r.a[2] + r.b[2]) / 2.0,
        ];
        let d = sub(r.p, mid);
        let d3 = norm(d).powi(3);
        let sign = (r.us[0] * d[0] + r.us[1] * d[1] + r.us[2] * d[2]).signum();
        for k in 0..3 {
            let want = sign * PI4INV * l * d[k] / d3;
            assert!(
                (r.us[k] - want).abs() <= 1e-2 * PI4INV * l / norm(d).powi(2),
                "{k}: {} vs {want}",
                r.us[k]
            );
        }
        signs.push(sign);
    }
    assert_eq!(signs.len(), 2);
    // A unit source blows outward.
    assert!(signs.iter().all(|&s| s == 1.0), "{signs:?}");
}
