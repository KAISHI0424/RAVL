//! T197: `AFILE` read at its line, as AVL does, against the reference AVL.
//!
//! Each file in `tests/data/avl-quirks/afile/` (listed in `cases.txt`) is a
//! wing whose two sections have the same `AFILE` lines: a good cambered
//! file, a missing one, a name line only, an empty file, 1 to 3 points, a
//! bad number, a plain file, a domain line only, two end markers, and a
//! missing file before or after a good one. `afile.txt` records whether AVL
//! loaded it (with the run's CLtot at alpha 0), crashed or hung, and its
//! "Airfoil file not found" messages.
//!
//! [`parse_avl_in`] must refuse exactly the files AVL crashes or hangs on,
//! and on the others give one "airfoil file not found" warning, on the
//! file-name line, for each message AVL prints; the section then has no
//! airfoil (AVL's zero camber), unless a later `AFILE` replaces it. Where
//! both sections fall back, AVL's CL is 0, which is checked too.
//! [`parse_avl`], which doesn't read the files, loads every one of them
//! with `Airfoil::File` sections.

use std::collections::BTreeMap;

use volar_io::avl::{Airfoil, parse_avl, parse_avl_in};
use volar_testdata::workspace_root;

#[derive(Debug, Default)]
struct Run {
    outcome: String,
    cl: Option<f64>,
    not_found: Vec<String>,
}

fn runs() -> BTreeMap<String, Run> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/afile.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out: BTreeMap<String, Run> = BTreeMap::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.splitn(3, ' ').collect();
        let r = out.entry(f[0].to_string()).or_default();
        match f[1] {
            "loads" => {
                r.outcome = "loads".into();
                r.cl = Some(f[2].parse().unwrap());
            }
            "crashes" | "hangs" => r.outcome = f[1].into(),
            "says" => {
                if let Some(n) = f[2].strip_prefix("**   Airfoil file not found  : ") {
                    r.not_found.push(n.to_string());
                }
            }
            _ => panic!("{line}"),
        }
    }
    out
}

#[test]
fn afile_read_as_avl_reads_it() {
    let dir = workspace_root().join("tests/data/avl-quirks/afile");
    let cases: Vec<String> = std::fs::read_to_string(dir.join("cases.txt"))
        .unwrap()
        .replace("\r\n", "\n")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split_once(':').unwrap().0.to_string())
        .collect();
    let runs = runs();
    assert_eq!(cases.len(), 14);
    assert_eq!(runs.len(), cases.len());

    let (mut refused, mut fallbacks, mut used) = (0, 0, 0);
    for name in &cases {
        let run = &runs[name];
        let src = std::fs::read_to_string(dir.join(format!("{name}.avl")))
            .unwrap()
            .replace("\r\n", "\n");
        // Without reading files, every file loads with its AFILE names.
        let plain = parse_avl(&src).unwrap();
        assert!(
            plain.surfaces[0]
                .sections
                .iter()
                .all(|s| matches!(s.airfoil.as_ref().map(|a| &a.shape), Some(Airfoil::File(_)))),
            "{name}"
        );

        let result = parse_avl_in(&src, &dir);
        if run.outcome != "loads" {
            let e = result.expect_err(name);
            // The first AFILE's name line (line 12).
            assert_eq!(e.line, 12, "{name}: {e}");
            assert!(e.message.starts_with("airfoil file "), "{name}: {e}");
            let want = if run.outcome == "hangs" {
                "1 point; AVL 3.52 hangs on it"
            } else {
                "(AVL stops with a runtime error)"
            };
            assert!(e.message.ends_with(want), "{name}: {e}");
            refused += 1;
            continue;
        }
        let f = result.unwrap_or_else(|e| panic!("{name}: {e}"));
        let warned: Vec<&str> = f
            .warnings
            .iter()
            .filter(|w| w.message.starts_with("airfoil file not found: "))
            .map(|w| {
                let rest = &w.message["airfoil file not found: ".len()..];
                rest.split(' ').next().unwrap()
            })
            .collect();
        assert_eq!(warned, run.not_found, "{name}");
        assert_eq!(f.warnings.len(), warned.len(), "{name}: {:?}", f.warnings);
        // Each warning sits on an AFILE file-name line.
        let lines: Vec<&str> = src.lines().collect();
        for w in &f.warnings {
            assert_eq!(lines[w.line - 2], "AFILE", "{name}: {w:?}");
            assert!(
                w.message
                    .ends_with("AVL 3.52 uses its default zero-camber airfoil")
            );
        }
        fallbacks += warned.len();

        // The airfoil each section ends with.
        let mut zero_camber = 0;
        for (s, p) in f.surfaces[0]
            .sections
            .iter()
            .zip(&plain.surfaces[0].sections)
        {
            match &s.airfoil {
                None => zero_camber += 1,
                Some(a) => {
                    assert_eq!(Some(a), p.airfoil.as_ref(), "{name}");
                    used += 1;
                }
            }
        }
        if zero_camber == 2 {
            assert_eq!(run.cl, Some(0.0), "{name}");
        }
        // The last AFILE line decides.
        let last_missing = name.ends_with("_missing") || name == "a07_read_error";
        let fell_back = !run.not_found.is_empty() && !name.contains("then_good");
        assert_eq!(zero_camber == 2, fell_back, "{name}");
        assert!(!last_missing || zero_camber == 2, "{name}");
    }
    assert_eq!(refused, 3);
    assert_eq!(fallbacks, 2 * 6);
    // a01, a05, a06, a09, a10, a12: both sections keep their file.
    assert_eq!(used, 2 * 6);
}
