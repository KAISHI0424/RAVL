//! Checks on the vortex-kernel probe data (task T072): the files have the
//! documented layout, cover the edge cases they claim, and the Fortran values
//! agree with textbook results where one exists.

use volar_testdata::probe_rows;

/// AVL's 1/(4 pi), as written in `aic.f` (`DATA PI4INV / 0.079577472 /`).
const PI4INV: f64 = 0.079577472;

fn vorvelc() -> Vec<Vec<f64>> {
    probe_rows("vorvelc").unwrap()
}

#[test]
fn vorvelc_rows_have_fifteen_columns() {
    let rows = vorvelc();
    assert_eq!(rows.len(), 111);
    for r in &rows {
        assert_eq!(r.len(), 15, "{r:?}");
        assert!(r[3] == 0.0 || r[3] == 1.0, "LBOUND {r:?}");
        assert!(r[10] > 0.0 && r[10] <= 1.0, "BETA {r:?}");
        assert!(r[11] >= 0.0, "RCORE {r:?}");
    }
    // Mach 0 and Mach 0.8 (BETA = 0.6) both appear, with and without the bound leg.
    for (beta, lbound) in [(1.0, 1.0), (1.0, 0.0), (0.6, 1.0), (0.6, 0.0)] {
        assert!(
            rows.iter().any(|r| r[10] == beta && r[3] == lbound),
            "{beta} {lbound}"
        );
    }
}

#[test]
fn vorvelc_nan_only_on_a_trailing_leg_without_core() {
    let rows = vorvelc();
    let nan: Vec<usize> = (0..rows.len())
        .filter(|&i| rows[i][12..].iter().any(|v| v.is_nan()))
        .collect();
    assert_eq!(nan.len(), 2);
    for i in nan {
        let r = &rows[i];
        let on_leg_1 = r[1] == r[5] && r[2] == r[6];
        let on_leg_2 = r[1] == r[8] && r[2] == r[9];
        assert!(r[11] == 0.0 && (on_leg_1 || on_leg_2), "row {i}: {r:?}");
        // U comes from the bound leg only and stays finite.
        assert!(r[12].is_finite());
    }
}

#[test]
fn vorvelc_matches_the_classic_horseshoe_downwash() {
    // Unit horseshoe, bound leg from y = -1 to y = 1 at x = 0. At (1, 0, 0) the
    // bound leg gives (cos 45 + cos 45) / (4 pi d) and each trailing leg
    // (1 + cos 45) / (4 pi h), all downward.
    let rows = vorvelc();
    let r = &rows[0];
    assert_eq!(
        &r[..12],
        &[1.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0]
    );
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let w = -PI4INV * (2.0 * s + 2.0 * (1.0 + s));
    assert!((r[14] - w).abs() <= 1e-15, "{} {w}", r[14]);
    assert_eq!((r[12], r[13]), (0.0, 0.0));
    // Without the bound leg only the trailing legs remain.
    let r = &rows[5];
    assert_eq!(r[3], 0.0);
    assert!((r[14] + PI4INV * 2.0 * (1.0 + s)).abs() <= 1e-15);
}

#[test]
fn vorvelc_mirror_and_reversed_segments() {
    let rows = vorvelc();
    let find = |p: [f64; 3], a: [f64; 3]| {
        rows.iter()
            .find(|r| r[..3] == p && r[4..7] == a)
            .unwrap_or_else(|| panic!("{p:?} {a:?}"))
            .clone()
    };
    let base = find([0.5, 0.3, 0.2], [0.1, 0.2, 0.0]);
    let mirror = find([0.5, -0.3, 0.2], [0.2, -1.2, 0.1]);
    let reversed = find([0.5, 0.3, 0.2], [0.2, 1.2, 0.1]);
    // Mirroring in y (with the endpoints swapped to keep the circulation sense)
    // keeps u and w and flips v.
    assert!((mirror[12] - base[12]).abs() <= 1e-15);
    assert!((mirror[13] + base[13]).abs() <= 1e-15);
    assert!((mirror[14] - base[14]).abs() <= 1e-15);
    // Reversing the segment reverses the bound leg and swaps the trailing legs,
    // which flips every component.
    for k in 12..15 {
        assert!((reversed[k] + base[k]).abs() <= 1e-15, "{k}");
    }
}

#[test]
fn vvor_cases_are_complete() {
    let rows = probe_rows("vvor").unwrap();
    let cases: Vec<&Vec<f64>> = rows.iter().filter(|r| r[0] == 1.0).collect();
    assert_eq!(cases.len(), 33);
    for (k, c) in cases.iter().enumerate() {
        assert_eq!(c.len(), 12);
        let case = (k + 1) as f64;
        assert_eq!(c[1], case);
        let (nv, nc) = (c[2] as usize, c[3] as usize);
        let count = |tag: f64| rows.iter().filter(|r| r[0] == tag && r[1] == case).count();
        assert_eq!(count(2.0), nv, "case {case}");
        assert_eq!(count(3.0), nc, "case {case}");
        assert_eq!(count(4.0), nv * nc, "case {case}");
    }
    // Every image-plane combination, both Mach numbers and both LVTEST values.
    for iy in [-1.0, 0.0, 1.0] {
        for iz in [-1.0, 0.0, 1.0] {
            assert!(cases.iter().any(|c| c[4] == iy && c[6] == iz), "{iy} {iz}");
        }
    }
    for beta in [1.0, 0.6] {
        assert!(cases.iter().any(|c| c[10] == beta));
    }
    assert!(cases.iter().any(|c| c[11] == 1.0) && cases.iter().any(|c| c[11] == 0.0));
    // NC /= NV cases exist (no core enlargement) and every result is finite.
    assert!(cases.iter().any(|c| c[2] != c[3]));
    for r in rows.iter().filter(|r| r[0] == 4.0) {
        assert_eq!(r.len(), 7);
        assert!(r[4..].iter().all(|v| v.is_finite()), "{r:?}");
    }
}
