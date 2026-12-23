//! T1856: docs/theory/input-files-and-units.md's aspect-ratio and span
//! efficiency block (`AR = b^2 / S`, `e = CL^2 / (pi AR CDi)`) and the
//! note under it, AVL's form e = (CLff^2 + CYff^2) / (pi AR CDff) with AR
//! = Bref^2/Sref (atpforc.f), hold for every AVL total-forces output of
//! the reference set to 1e-12 relative; the CL-only form misses where
//! there is sideslip. T1857: docs/theory/induced-drag.md's `CDi = CL² /
//! (π AR e)` with its note (the same identity solved for CDff) holds on
//! the same outputs.

use volar_testdata::{doc_blocks, outputs_dir};

/// The numbers of the line ending `| <label>` of an FT listing.
fn row(text: &str, label: &str) -> Vec<f64> {
    let line = text
        .lines()
        .find(|l| l.trim_end().ends_with(&format!("| {label}")))
        .unwrap_or_else(|| panic!("no `{label}` line"));
    line[..line.find('|').unwrap()]
        .split_whitespace()
        .map(|w| w.parse().unwrap())
        .collect()
}

#[test]
fn span_efficiency_formula_holds_for_every_ft_output() {
    let block = doc_blocks("docs/theory/input-files-and-units.md", "text")
        .into_iter()
        .find(|b| b.starts_with("AR = "))
        .expect("the aspect-ratio block");
    assert!(
        block.starts_with("AR = b^2 / S\ne  = CL^2 / (pi AR CDi)"),
        "{block}"
    );
    let page = std::fs::read_to_string(
        volar_testdata::workspace_root().join("docs/theory/input-files-and-units.md"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    assert!(
        page.contains("e = (CLff^2 + CYff^2) / (pi AR CDff), with AR = Bref^2 / Sref"),
        "the note on AVL's form"
    );
    let mut sideslip = 0;
    let mut checked = 0;
    let mut samples: Vec<_> = std::fs::read_dir(outputs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    samples.sort();
    for dir in samples {
        let mut fts: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("ft-"))
            .collect();
        fts.sort();
        for ft in fts {
            let text = std::fs::read_to_string(&ft).unwrap();
            let refs = row(&text, "Sref, Cref, Bref");
            let ff = row(&text, "Trefftz Plane: CLff, CDff, CYff, e");
            let (s, b) = (refs[0], refs[2]);
            let (cl, cdi, cy, e) = (ff[0], ff[1], ff[2], ff[3]);
            if cdi == 0.0 {
                continue;
            }
            let ar = b * b / s;
            let got = (cl * cl + cy * cy) / (std::f64::consts::PI * ar * cdi);
            let cl_only = cl * cl / (std::f64::consts::PI * ar * cdi);
            if (cl_only - e).abs() > 1e-6 * e.abs() {
                sideslip += 1;
            }
            assert!(
                (got - e).abs() <= 1e-12 * e.abs().max(1e-300),
                "{}: e {e} vs {got}",
                ft.display()
            );
            checked += 1;
        }
    }
    // Every FT output of the reference set with a nonzero CDff.
    assert_eq!(checked, 73);
    // Some outputs have sideslip, where only AVL's form holds.
    assert!(sideslip >= 1, "{sideslip}");
    eprintln!("{checked} outputs, {sideslip} with sideslip");
}

/// Sref, Bref, CLff, CDff, CYff and e of every FT output of the reference
/// set, in path order.
fn trefftz_rows() -> Vec<(String, [f64; 6])> {
    let mut samples: Vec<_> = std::fs::read_dir(outputs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    samples.sort();
    let mut out = Vec::new();
    for dir in samples {
        let mut fts: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("ft-"))
            .collect();
        fts.sort();
        for ft in fts {
            let text = std::fs::read_to_string(&ft).unwrap();
            let refs = row(&text, "Sref, Cref, Bref");
            let ff = row(&text, "Trefftz Plane: CLff, CDff, CYff, e");
            out.push((
                ft.display().to_string(),
                [refs[0], refs[2], ff[0], ff[1], ff[2], ff[3]],
            ));
        }
    }
    out
}

#[test]
fn induced_drag_formula_holds_for_every_ft_output() {
    let block = doc_blocks("docs/theory/induced-drag.md", "text")
        .into_iter()
        .find(|b| b.contains("CDi = CL² / (π AR e)"))
        .expect("the induced-drag block");
    assert!(block.contains("AR = b² / S"), "{block}");
    let page = std::fs::read_to_string(
        volar_testdata::workspace_root().join("docs/theory/induced-drag.md"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    assert!(page.contains("CDff = (CLff² + CYff²) / (π AR e), with AR = Bref² / Sref"));
    let mut checked = 0;
    for (path, [s, b, cl, cd, cy, e]) in trefftz_rows() {
        if e == 0.0 {
            // AVL sets e to 0 exactly when CDff is 0.
            assert_eq!(cd, 0.0, "{path}");
            continue;
        }
        let got = (cl * cl + cy * cy) / (std::f64::consts::PI * b * b / s * e);
        assert!(
            (got - cd).abs() <= 1e-12 * cd.abs(),
            "{path}: CDff {cd} vs {got}"
        );
        checked += 1;
    }
    assert_eq!(checked, 73);
}
