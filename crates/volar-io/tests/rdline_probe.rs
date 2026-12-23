//! T160: `significant_lines` returns exactly the lines, line numbers and text
//! (`LINE(1:NLINE)`) that AVL's `RDLINE` returns on every line of the probe
//! input (`tools/probes/data/rdline_lines.txt`, probe `rdline`).

use volar_io::lexer::significant_lines;
use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn matches_avl_on_every_probe_line() {
    let input = read("tools/probes/data/rdline_lines.txt");
    let n_lines = input.lines().count();
    assert!(n_lines >= 300, "{n_lines} lines");
    let probe = read("tests/data/probes/rdline.txt");
    let mut avl: Vec<(usize, String)> = Vec::new();
    let mut eof = None;
    for row in probe.lines().filter(|r| !r.starts_with('#')) {
        if let Some(n) = row.strip_prefix("EOF ") {
            eof = Some(n.parse::<usize>().unwrap());
            continue;
        }
        let (iline, rest) = row.split_once(' ').unwrap();
        let (nline, text) = rest.split_once(' ').unwrap();
        let text = text.strip_prefix('[').unwrap().strip_suffix(']').unwrap();
        assert_eq!(text.len(), nline.parse::<usize>().unwrap(), "{row:?}");
        avl.push((iline.parse().unwrap(), text.to_string()));
    }
    assert_eq!(eof, Some(n_lines), "AVL read every line");

    let raw: Vec<&str> = input.lines().collect();
    let rust: Vec<(usize, String)> = significant_lines(&input)
        .map(|l| {
            // The column points at the text inside the original line.
            assert!(
                raw[l.number - 1][l.column - 1..].starts_with(l.text),
                "{l:?}"
            );
            (l.number, l.text.to_string())
        })
        .collect();
    assert_eq!(rust.len(), avl.len());
    for (r, a) in rust.iter().zip(&avl) {
        assert_eq!(r, a, "line {}: {:?}", a.0, raw[a.0 - 1]);
    }
    // The input covers the cases that matter: skipped lines, tab-only lines,
    // inline comments with blanks before them and lines cut at 256 characters.
    assert!(avl.len() > 100 && n_lines - avl.len() > 50);
    assert!(avl.iter().any(|(_, t)| t == "\t"));
    assert!(avl.iter().any(|(_, t)| t.ends_with(' ')));
    assert!(avl.iter().any(|(_, t)| t.len() == 256));
}
