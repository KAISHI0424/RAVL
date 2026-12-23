//! T346: degenerate geometry in the solve. Three scenario files in
//! `tests/data/degenerate-solve`, run through AVL 3.52 itself by `run.sh`
//! (its strip and vortex counts and FT block at alpha 5 deg are kept in
//! `<name>.ft.txt`):
//!
//! - `zw`: a wing whose middle section interval has zero span but 2 strips.
//!   AVL builds 8 strips and prints NaN for every force. VOLAR builds the
//!   same strips (the zero-width ones get NaN geometry, from MAKESURF's
//!   0/0 span fraction) and refuses to factor the AIC, naming the first matrix entry
//!   of the first zero-width strip.
//! - `dup`: two identical surfaces in one COMPONENT, so every vortex sits on
//!   a copy of itself. AVL's matrix is singular: it prints `**********` for
//!   CL, CD and CDff. VOLAR reports a zero pivot in one of the copy's
//!   columns (64 on Linux; which one depends on the LU's rounding).
//! - `dup2`: the same two surfaces as separate components. AVL solves it
//!   (finite forces, CL 0.15715), because vortices of another component get
//!   the finite core; VOLAR solves it too, and the two copies carry the same
//!   circulations.
//!
//! The error texts are exact (the pivot column is pinned on Linux).

use volar_aero::{Aic, Lu, LuError, core_size, image_planes, normalwash_aic, unit_solutions};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/degenerate-solve")
}

fn load(name: &str) -> (Mesh, Aic) {
    let dir = dir();
    let bytes = std::fs::read(dir.join(format!("{name}.avl"))).unwrap();
    let file = load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let aic = normalwash_aic(
        &mesh,
        1.0,
        &image_planes(&file.header),
        &core_size(&file.header),
    );
    (mesh, aic)
}

/// AVL's recorded output for a scenario: the strip and vortex counts and
/// the FT lines, by their label (`CLtot`, ...).
struct AvlFt {
    strips: usize,
    vortices: usize,
    text: String,
}

impl AvlFt {
    fn read(name: &str) -> Self {
        let text = std::fs::read_to_string(dir().join(format!("{name}.ft.txt")))
            .unwrap()
            .replace("\r\n", "\n");
        let count = |what: &str| -> usize {
            text.lines()
                .find(|l| l.trim_end().ends_with(what) && !l.contains('#'))
                .unwrap_or_else(|| panic!("{name}: no {what} line"))
                .split_whitespace()
                .next()
                .unwrap()
                .parse()
                .unwrap()
        };
        Self {
            strips: count("Strips"),
            vortices: count("Vortices"),
            text,
        }
    }

    /// The value AVL printed after `label =` (an F10 field, as text); the
    /// label must start a word and be followed by blanks and `=`.
    fn value(&self, label: &str) -> String {
        let t = &self.text;
        for (at, _) in t.match_indices(label) {
            if at > 0 && t.as_bytes()[at - 1] != b' ' {
                continue;
            }
            let rest = &t[at + label.len()..];
            let after = rest.trim_start_matches(' ');
            if let Some(v) = after.strip_prefix('=') {
                return v[..10].trim().to_string();
            }
        }
        panic!("no {label}")
    }
}

#[test]
fn counts_equal_avls() {
    for name in ["zw", "dup", "dup2"] {
        let (mesh, aic) = load(name);
        let avl = AvlFt::read(name);
        assert_eq!(mesh.strips.len(), avl.strips, "{name}");
        assert_eq!(mesh.vortices.len(), avl.vortices, "{name}");
        assert_eq!(aic.n, avl.vortices, "{name}");
    }
}

#[test]
fn zero_width_strips_give_avl_nan_and_volar_an_error() {
    let avl = AvlFt::read("zw");
    for label in [
        "CXtot", "CYtot", "CZtot", "Cltot", "Cmtot", "Cntot", "CLtot", "CDtot", "CDind", "CLff",
        "CDff", "CYff", "e",
    ] {
        assert_eq!(avl.value(label), "NaN", "AVL's {label}");
    }

    let (mesh, aic) = load("zw");
    // Strips 4 and 5 (the 2 strips of the zero-span interval): AVL's
    // MAKESURF interpolates across the interval by its span fraction, 0/0,
    // so their whole geometry is NaN, as in AVL; every other strip is
    // finite and 1/3 wide.
    let zero: Vec<usize> = (0..mesh.strips.len())
        .filter(|&j| mesh.strips[j].width.is_nan())
        .collect();
    for (j, st) in mesh.strips.iter().enumerate() {
        let parts = [
            st.width,
            st.chord,
            st.le.x,
            st.le.y,
            st.le_left.y,
            st.le_right.y,
        ];
        if zero.contains(&j) {
            assert!(parts.iter().all(|x| x.is_nan()), "strip {}", j + 1);
        } else {
            assert!(parts.iter().all(|x| x.is_finite()), "strip {}", j + 1);
            assert!((st.width - 1.0 / 3.0).abs() < 1e-15, "strip {}", j + 1);
        }
    }
    assert_eq!(zero, [3, 4]);
    // Only the vortices of those strips have non-finite control points.
    for (i, v) in mesh.vortices.iter().enumerate() {
        let strip = mesh
            .strips
            .iter()
            .position(|s| (s.first_vortex..s.first_vortex + s.n_vortices).contains(&i))
            .unwrap();
        let finite = v.control_point.x.is_finite()
            && v.control_point.y.is_finite()
            && v.control_point.z.is_finite();
        assert_eq!(finite, !zero.contains(&strip), "vortex {}", i + 1);
    }
    let first_bad = mesh.strips[3].first_vortex;
    assert_eq!(first_bad, 12);
    assert!(aic.row(first_bad).iter().any(|x| !x.is_finite()));
    // The factorization scans column by column: column 1 (a finite vortex)
    // is finite down to the first zero-width strip's control point.
    assert!((0..first_bad).all(|i| aic.row(i)[0].is_finite()));
    assert!(!aic.row(first_bad)[0].is_finite());

    let err = Lu::from_rows(aic.n, &aic.matrix).unwrap_err();
    assert_eq!(
        err.to_string(),
        "matrix entry (13, 1) is not a finite number"
    );
    let err = unit_solutions(&mesh, &aic, [0.25, 0.0, 0.0], None).unwrap_err();
    assert_eq!(
        err.to_string(),
        "matrix entry (13, 1) is not a finite number"
    );
}

#[test]
fn coincident_vortices_in_one_component_are_singular() {
    let avl = AvlFt::read("dup");
    for label in ["CXtot", "CLtot", "CDtot", "CDind", "CDff"] {
        assert_eq!(avl.value(label), "**********", "AVL's {label}");
    }

    let (mesh, aic) = load("dup");
    // Every row of the copy equals its original's row bit for bit.
    let n = aic.n / 2;
    for i in 0..n {
        let (a, b) = (aic.row(i), aic.row(i + n));
        assert!(
            a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits()),
            "row {}",
            i + 1
        );
    }
    // Which pivot vanishes first depends on how the LU's elimination
    // rounds (faer's kernels differ between systems: column 64 on Linux,
    // 63 on Windows); it is always one of the copy's columns, and the
    // text names it.
    let n2 = aic.n;
    let column = match Lu::from_rows(n2, &aic.matrix).unwrap_err() {
        LuError::Singular { column } => column,
        e => panic!("not a zero pivot: {e}"),
    };
    assert!((n..n2).contains(&column), "column {}", column + 1);
    if volar_testdata::GLIBC_MATH {
        assert_eq!(column, 63);
    }
    let text = format!("matrix is singular: zero pivot in column {}", column + 1);
    let err = Lu::from_rows(n2, &aic.matrix).unwrap_err();
    assert_eq!(err.to_string(), text);
    let err = unit_solutions(&mesh, &aic, [0.25, 0.0, 0.0], None).unwrap_err();
    assert_eq!(err.to_string(), text);
}

#[test]
fn coincident_vortices_in_two_components_solve_like_avl() {
    let avl = AvlFt::read("dup2");
    assert_eq!(avl.value("CLtot"), "0.15715");
    assert_eq!(avl.value("CDind"), "0.0055506");

    let (mesh, aic) = load("dup2");
    let lu = Lu::from_rows(aic.n, &aic.matrix).unwrap();
    assert!(lu.warning().is_none(), "{:?}", lu.warning());
    let gam = unit_solutions(&mesh, &aic, [0.25, 0.0, 0.0], None).unwrap();
    let n = aic.n / 2;
    for (u, g) in gam.iter().enumerate() {
        assert!(g.iter().all(|x| x.is_finite()), "unit {u}");
        let scale = g.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        // Unit w (u = 2) lifts the wing: the solution is not trivially zero.
        if u == 2 {
            assert!(scale > 0.1, "{scale}");
        }
        // Swapping the two copies maps the system onto itself.
        for j in 0..n {
            assert!(
                (g[j] - g[j + n]).abs() <= 1e-12 * scale.max(1e-300),
                "unit {u}, vortex {}: {} vs {}",
                j + 1,
                g[j],
                g[j + n]
            );
        }
    }
}
