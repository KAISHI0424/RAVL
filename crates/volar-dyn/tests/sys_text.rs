//! T849: the state-space text of MODE's `S` and `SC` commands (`SYSSHO`).
//! `tools/sysdump/run.sh` keeps AVL's text of every command in
//! `reference/outputs/<case>/sys-text.txt`; VOLAR's text from the same
//! command's matrices in `sys.txt` (AVL's own values) equals it byte for
//! byte on all 39 run cases of the 9 samples, for both commands.

use volar_dyn::listing::sys_text;
use volar_dyn::sysmat::NSYS;
use volar_io::case::load;
use volar_testdata::{SYS_CASES, StateSystem, outputs_dir, runs_dir, sys_dump};

/// The blocks of a sys-text.txt file: (command, run case, text).
fn blocks(text: &str) -> Vec<(String, usize, String)> {
    let mut out: Vec<(String, usize, String)> = Vec::new();
    for line in text.split_inclusive('\n') {
        if let Some(head) = line.strip_prefix("# ") {
            let t: Vec<&str> = head.split_whitespace().collect();
            assert_eq!(t[1..3], ["run", "case"], "{line}");
            out.push((t[0].to_string(), t[3].parse().unwrap(), String::new()));
        } else {
            out.last_mut().unwrap().2.push_str(line);
        }
    }
    out
}

fn matrix(s: &StateSystem) -> [[f64; NSYS]; NSYS] {
    std::array::from_fn(|i| std::array::from_fn(|j| s.a[i][j]))
}

#[test]
fn every_s_and_sc_text_byte_for_byte() {
    let mut count = 0;
    for name in SYS_CASES {
        let text = std::fs::read_to_string(outputs_dir().join(name).join("sys-text.txt"))
            .unwrap()
            .replace("\r\n", "\n");
        let case = load(&runs_dir().join(format!("{name}.avl"))).unwrap();
        let controls = case.avl.control_name_bytes();
        let dumps = sys_dump(name).unwrap();
        let found = blocks(&text);
        assert_eq!(found.len(), 2 * dumps.len(), "{name}");
        for (pair, d) in found.chunks(2).zip(&dumps) {
            for ((cmd, run, want), sys) in pair.iter().zip([&d.sysmat, &d.appmat]) {
                assert_eq!(*run, d.run, "{name}");
                let got = sys_text(&matrix(sys), &sys.b, &controls);
                for (g, w) in got.lines().zip(want.lines()) {
                    assert_eq!(g, w, "{name} {cmd} run {run}");
                }
                assert_eq!(&got, want, "{name} {cmd} run {run}");
                count += 1;
            }
            assert_eq!([pair[0].0.as_str(), pair[1].0.as_str()], ["S", "SC"]);
        }
    }
    assert_eq!(count, 78);
}

#[test]
fn sign_changes_and_long_names() {
    let mut a = [[0.0; NSYS]; NSYS];
    a[0][0] = 2.0; // u row and column: sign twice, kept
    a[0][1] = 3.0; // u row, w column: twice
    a[0][2] = 5.0; // u row, q column: once
    let b = vec![vec![1.0]; NSYS];
    let text = sys_text(&a, &b, &[b"a_very_long_control_name".as_slice()]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "");
    assert!(lines[1].ends_with(" |  a_very_long_"), "{}", lines[1]);
    assert!(
        lines[2].starts_with("    2.000       3.000      -5.000    "),
        "{}",
        lines[2]
    );
    // B: the u row changes sign, the q row does not.
    assert!(lines[2].ends_with("   -1.000    "), "{}", lines[2]);
    assert!(lines[4].ends_with("    1.000    "), "{}", lines[4]);
    assert_eq!(lines.len(), 2 + NSYS);
}
