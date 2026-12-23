//! T926: `askc_split` against AVL's `ASKC` on every line of the probe
//! input (`tools/probes/data/askc_lines.txt`, probe `askc`): leading
//! blanks, both cases, digits and `+-.,` right after letters, tabs, and
//! lines past 80 and 128 characters. The argument is compared as AVL's
//! 80-character variable holds it, trailing blanks dropped.

use volar_io::userio::askc_split;
use volar_testdata::{probe_text, workspace_root};

#[test]
fn matches_avl_on_every_probe_line() {
    let path = workspace_root().join("tools/probes/data/askc_lines.txt");
    let input = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let lines: Vec<&str> = input.lines().collect();
    assert!(lines.len() >= 300, "{} lines", lines.len());
    let probe = probe_text("askc").unwrap();
    let results: Vec<&str> = probe
        .lines()
        .filter_map(|l| l.strip_prefix("#   c>  "))
        .collect();
    assert_eq!(results.len(), lines.len());
    let mut with_args = 0;
    for (line, row) in lines.iter().zip(&results) {
        let row = row.strip_prefix('[').unwrap().strip_suffix(']').unwrap();
        let (com, args) = row.split_once("]|[").unwrap();
        assert_eq!(com.len(), 4);
        assert_eq!(args.len(), 80);
        let (mine_com, mine_args) = askc_split(line);
        assert_eq!(mine_com, com, "{line:?}");
        assert_eq!(mine_args, args.trim_end_matches(' '), "{line:?}");
        if !mine_args.is_empty() {
            with_args += 1;
        }
    }
    assert!(with_args >= 150, "{with_args}");
}
