//! T254: the summary AVL prints after `LOAD`, on every sample and scenario
//! file. `tests/data/load-summary.txt` holds what the reference AVL 3.52
//! printed for each `.avl` file (from ` Mach =` to the line before
//! `Initializing run cases...`). For every file VOLAR loads
//! (`load_avl_bytes`), `LoadSummary::avl_text` must equal it line for line.

use std::collections::BTreeMap;
use std::path::PathBuf;

use volar_geom::input::{LoadSummary, load_avl_bytes};
use volar_testdata::workspace_root;

/// File (as `runs/x.avl` or `<folder>/x.avl`) -> AVL's lines, if it got there.
fn avl_summaries() -> BTreeMap<String, Option<String>> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/load-summary.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in text.lines().skip(1) {
        if let Some(name) = line.strip_prefix("== ") {
            assert!(out.insert(name.to_string(), None).is_none(), "{name}");
            current = Some(name.to_string());
        } else {
            let k = current.as_ref().expect("a '== ' line first");
            let v = out.get_mut(k).unwrap().get_or_insert_with(String::new);
            v.push_str(line);
            v.push('\n');
        }
    }
    out
}

fn path_of(name: &str) -> PathBuf {
    match name.strip_prefix("runs/") {
        Some(rest) => workspace_root().join("reference/avl-3.52/runs").join(rest),
        None => workspace_root().join("tests/data/avl-quirks").join(name),
    }
}

/// Files where AVL keeps a body whose `BFILE` it could not read, with the
/// points left over from an earlier file; VOLAR drops it (see
/// `crates/volar-io/tests/bfile.rs`), so its body count is one lower.
const STALE: &[&str] = &[
    "bfile/b03_missing_after_afile.avl",
    "bfile/b09_read_error_after_afile.avl",
    "bfile/b19_missing_after_good_body.avl",
];

/// AVL's summary with `n` fewer bodies.
fn fewer_bodies(want: &str, n: usize) -> String {
    want.lines()
        .map(|l| match l.strip_suffix(" Bodies") {
            Some(k) => format!("{:>5} Bodies\n", k.trim().parse::<usize>().unwrap() - n),
            None => format!("{l}\n"),
        })
        .collect()
}

#[test]
fn every_load_summary_matches_avl() {
    let all = avl_summaries();
    let (mut equal, mut volar_only, mut avl_only, mut neither) = (0, Vec::new(), Vec::new(), 0);
    let mut bad = Vec::new();
    let mut stale = 0;
    for (name, avl) in &all {
        let path = path_of(name);
        let dir = path.parent().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        match (load_avl_bytes(&bytes, dir), avl) {
            (Ok(f), Some(want)) => {
                let got = LoadSummary::of(&f).unwrap().avl_text();
                let want = if STALE.contains(&name.as_str()) {
                    stale += 1;
                    fewer_bodies(want, 1)
                } else {
                    want.clone()
                };
                if got == want {
                    equal += 1;
                } else {
                    bad.push(format!("{name}:\n{got}--- AVL:\n{want}"));
                }
            }
            (Ok(_), None) => volar_only.push(name.clone()),
            (Err(_), Some(_)) => avl_only.push(name.clone()),
            (Err(_), None) => neither += 1,
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    // Every sample and loaded scenario file, the stale-body files included.
    assert_eq!((equal, stale), (442, STALE.len()));
    // AVL stops on more than 300 points in an airfoil or body file (READBL;
    // 300 already for AIRFOIL); VOLAR warns and reads them all.
    assert_eq!(volar_only.len(), 10, "{volar_only:?}");
    assert!(
        volar_only.iter().all(|n| n.starts_with("point-limits/p_")),
        "{volar_only:?}"
    );
    // A negative section Nspan before the last section: AVL writes its strips
    // outside its arrays, and VOLAR refuses the file (T219).
    assert_eq!(
        avl_only,
        [
            "nspan-negative/g02_first_m5.avl",
            "nspan-negative/g04_middle_m5.avl",
            "nspan-negative/g06_last_interval_m5.avl"
        ]
    );
    // Files both refuse; all 654 files are covered.
    assert_eq!(neither, 199);
    assert_eq!(all.len(), 654);
    assert!(all.keys().filter(|k| k.starts_with("runs/")).count() == 55);
}

/// The summary text for some hand-made counts, as AVL's FORMATs print them:
/// `****` past 9999, both symmetry kinds, a negative Mach.
#[test]
fn summary_text_layout() {
    let s = LoadSummary {
        mach: -0.25,
        bodies: 0,
        surfaces: 101,
        strips: 9999,
        vortices: 10000,
        controls: 30,
        designs: 20,
        iysym: -1,
        izsym: 1,
        zsym: -0.05,
    };
    assert_eq!(
        s.avl_text(),
        " Mach =   -0.2500\n\n    0 Bodies\n  101 Solid surfaces\n 9999 Strips\n **** Vortices\n\n   \
         30 Control variables\n   20 Design parameters\n\n Y Symmetry: Free surface at Ysym =    \
         0.0000\n\n Z Symmetry: Ground plane at Zsym =   -0.0500\n"
    );
    let s = LoadSummary {
        iysym: 1,
        izsym: -1,
        zsym: 0.2,
        ..s
    };
    assert!(s.avl_text().ends_with(
        "\n Y Symmetry: Wall plane   at Ysym =    0.0000\n\n Z Symmetry: Free surface at Zsym =    0.2000\n"
    ));
    let s = LoadSummary {
        iysym: 0,
        izsym: 0,
        ..s
    };
    assert!(s.avl_text().ends_with(" Design parameters\n"));
}
