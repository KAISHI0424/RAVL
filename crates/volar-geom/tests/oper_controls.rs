//! T273: the variable/constraint table AVL prints when `OPER` starts after
//! `LOAD`, with its `D1 ... Dn` control list. `tests/data/oper-controls.txt`
//! holds what the reference AVL 3.52 printed for every sample and scenario
//! file (`tools/gen_oper_controls.sh`); for every file VOLAR loads,
//! `variable_table` must equal it byte for byte (names as AVL stores them:
//! 16-byte cuts, repeats folded, slots past NDMAX overwritten, UTF-8 cut
//! inside a character).

use std::collections::BTreeMap;
use std::path::PathBuf;

use volar_geom::input::{NDMAX, control_counts, declared_controls, load_avl_bytes, variable_table};
use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;

/// File -> AVL's table bytes, if AVL got there. Read as bytes: names in
/// some scenario files are cut inside a UTF-8 character.
fn avl_tables() -> BTreeMap<String, Option<Vec<u8>>> {
    let raw = std::fs::read(workspace_root().join("tests/data/oper-controls.txt")).unwrap();
    let mut out: BTreeMap<String, Option<Vec<u8>>> = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in raw.split(|&b| b == b'\n').skip(1) {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix(b"== ") {
            let name = String::from_utf8(name.to_vec()).unwrap();
            assert!(out.insert(name.clone(), None).is_none(), "{name}");
            current = Some(name);
        } else {
            let k = current.as_ref().expect("a '== ' line first");
            let v = out.get_mut(k).unwrap().get_or_insert_with(Vec::new);
            v.extend_from_slice(line);
            v.push(b'\n');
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

#[test]
fn variable_table_equals_avl_on_every_file() {
    let tables = avl_tables();
    let (mut equal, mut volar_only, mut avl_only, mut neither) = (0, Vec::new(), Vec::new(), 0);
    let (mut with_controls, mut max_controls, mut non_utf8) = (0, 0, 0);
    let mut bad = Vec::new();
    for (name, want) in &tables {
        let path = path_of(name);
        let bytes = std::fs::read(&path).unwrap();
        match (load_avl_bytes(&bytes, path.parent().unwrap()), want) {
            (Ok(file), Some(want)) => {
                let got = variable_table(&file);
                if got != *want {
                    bad.push(format!(
                        "{name}:\n{}--- AVL:\n{}",
                        String::from_utf8_lossy(&got),
                        String::from_utf8_lossy(want)
                    ));
                    continue;
                }
                let n = declared_controls(&file).len();
                // One slot per control variable AVL counts (NCONTROL).
                assert_eq!(
                    n,
                    control_counts(&file).last().copied().unwrap_or(0),
                    "{name}"
                );
                assert_eq!(
                    got.split(|&b| b == b'\n').count(),
                    2 + 5 + n + 1 + 1,
                    "{name}"
                );
                if n > 0 {
                    with_controls += 1;
                }
                max_controls = max_controls.max(n);
                if std::str::from_utf8(want).is_err() {
                    non_utf8 += 1;
                }
                equal += 1;
            }
            (Ok(_), None) => volar_only.push(name.clone()),
            (Err(_), Some(_)) => avl_only.push(name.clone()),
            (Err(_), None) => neither += 1,
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    // Every sample and every scenario file both load.
    assert_eq!(equal, 442);
    assert_eq!(with_controls, WITH_CONTROLS);
    assert_eq!(max_controls, 30);
    assert_eq!(non_utf8, NON_UTF8);
    // AVL stops on more than 300 points in an airfoil or body file (READBL);
    // VOLAR warns and reads them all (see load_summary.rs).
    assert_eq!(volar_only.len(), 10, "{volar_only:?}");
    assert!(
        volar_only.iter().all(|n| n.starts_with("point-limits/p_")),
        "{volar_only:?}"
    );
    // A negative section Nspan before the last section: VOLAR refuses (T219).
    assert_eq!(
        avl_only,
        [
            "nspan-negative/g02_first_m5.avl",
            "nspan-negative/g04_middle_m5.avl",
            "nspan-negative/g06_last_interval_m5.avl"
        ]
    );
    assert_eq!(neither, 199);
    assert_eq!(tables.len(), 654);
    assert_eq!(tables.keys().filter(|k| k.starts_with("runs/")).count(), 55);
}

const WITH_CONTROLS: usize = 114;
const NON_UTF8: usize = 7;

/// Names of the declared controls, as text.
fn declared(src: &str) -> Vec<String> {
    let file = parse_avl(src).unwrap();
    declared_controls(&file)
        .iter()
        .map(|c| String::from_utf8(c.name_bytes.clone()).unwrap())
        .collect()
}

/// Past NDMAX, each new name overwrites the last slot (`MIN(NCONTROL,
/// NDMAX)`); AVL then stops in MAKESURF, so no file that loads gets here,
/// but the slots must agree with `control_numbers`, which AVL's INPUT
/// fills the same way. The ndmax scenario files whose 31st and 32nd names
/// AVL counted (log `ndmax.txt`: 31 and 32).
#[test]
fn slots_past_ndmax_keep_the_last_new_name() {
    let dir = workspace_root().join("tests/data/avl-quirks/ndmax");
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
    let first29: Vec<String> = (1..=29).map(|i| format!("c{i:02}")).collect();
    for (file, last) in [
        ("v04_repeat_31st.avl", "c31"),
        ("v03_controls_32_same_surface.avl", "c32"),
        ("v02_controls_31.avl", "c31"),
    ] {
        let got = declared(&read(file));
        assert_eq!(got.len(), NDMAX, "{file}");
        assert_eq!(got[..29], first29[..], "{file}");
        assert_eq!(got[29], last, "{file}");
    }
    let got = declared(&read("v01_controls_30.avl"));
    assert_eq!(got.len(), 30);
    assert_eq!(got[29], "c30");
}

/// A hand-made file: a repeated name keeps its first slot (`D1`), a
/// 16-byte name never matches (two slots), keys past `D9` lose one blank,
/// and the key shows 8 bytes while the constraint shows 12.
#[test]
fn table_layout_by_hand() {
    let mut src = String::from("Hand\n0\n0 0 0\n1 1 1\n0 0 0\n");
    let names = [
        "elevator",
        "elevator",
        "abcdefghijklmnop",
        "abcdefghijklmnop",
        "a",
        "b",
        "c",
        "d",
        "e",
        "f",
        "g",
    ];
    for (i, n) in names.iter().enumerate() {
        src.push_str(&format!(
            "SURFACE\nS{i}\n4 1.0\nSECTION\n0 0 0 1 0\nCONTROL\n{n} 1 0.5 0 0 0 1\n\
             SECTION\n0 1 0 1 0\n"
        ));
    }
    let file = parse_avl(&src).unwrap();
    let table = String::from_utf8(variable_table(&file)).unwrap();
    let d: Vec<&str> = table.lines().filter(|l| l.starts_with("  D")).collect();
    assert_eq!(
        d,
        [
            "  D1  elevator  ->  elevator    =   0.000         ",
            "  D2  abcdefgh  ->  abcdefghijkl=   0.000         ",
            "  D3  abcdefgh  ->  abcdefghijkl=   0.000         ",
            "  D4  a         ->  a           =   0.000         ",
            "  D5  b         ->  b           =   0.000         ",
            "  D6  c         ->  c           =   0.000         ",
            "  D7  d         ->  d           =   0.000         ",
            "  D8  e         ->  e           =   0.000         ",
            "  D9  f         ->  f           =   0.000         ",
            "  D10 g         ->  g           =   0.000         ",
        ]
    );
    assert_eq!(table.lines().count(), 2 + 5 + 10 + 1);
    assert!(table.ends_with("  ------------      ------------------------\n"));
    // Without controls: only the five flight variables.
    let none = parse_avl(
        "Hand\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1.0\nSECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\n",
    )
    .unwrap();
    assert!(declared_controls(&none).is_empty());
    assert_eq!(
        String::from_utf8(variable_table(&none)).unwrap(),
        "  variable          constraint              \n  ------------      ------------------------\n  \
         A lpha        ->  alpha       =   0.000         \n  B eta         ->  beta        =   0.000         \n  \
         R oll  rate   ->  pb/2V       =   0.000         \n  P itch rate   ->  qc/2V       =   0.000         \n  \
         Y aw   rate   ->  rb/2V       =   0.000         \n  ------------      ------------------------\n"
    );
}
