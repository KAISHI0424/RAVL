//! T237: blanks in `.avl` files as AVL treats them.
//!
//! The files in `tests/data/avl-quirks/avl-blanks/` put a tab, NBSP (0xA0),
//! 0x85, form feed or vertical tab before, inside or after one line of
//! `r00_ref.avl`, and were loaded with the reference AVL; `avl-blanks.txt`
//! records whether AVL loaded each one (with its surface and control names),
//! gave a read error (on which line), or stopped (with its message).

use volar_io::avl::parse_avl_bytes_in_checking;
use volar_io::text::latin1_bytes;
use volar_testdata::workspace_root;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn every_file_loads_or_fails_like_avl() {
    let dir = workspace_root().join("tests/data/avl-quirks/avl-blanks");
    let log = std::fs::read_to_string(dir.with_file_name("avl-blanks.txt")).unwrap();
    let mut seen = 0;
    let mut bad = Vec::new();
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let v: Vec<&str> = line.trim_end_matches('\r').split(' ').collect();
        let name = v[0];
        let bytes = std::fs::read(dir.join(format!("{name}.avl"))).unwrap();
        let got = parse_avl_bytes_in_checking(&bytes, &dir, |_| Ok(()));
        let ok = match (v[1], &got) {
            ("loads", Ok(f)) => {
                let surface = latin1_bytes(&f.surfaces[0].name).unwrap();
                let controls: Vec<Vec<u8>> = f
                    .control_names()
                    .iter()
                    .map(|c| latin1_bytes(c).unwrap())
                    .collect();
                let avl_controls: Vec<Vec<u8>> = v[5].split(',').map(unhex).collect();
                surface == unhex(v[3]) && controls == avl_controls
            }
            ("error", Err(e)) => e.line == v[2].parse::<usize>().unwrap(),
            // AVL: "*** Bad control data line"; VOLAR names the bad number.
            ("stops", Err(e)) => {
                e.line == 12
                    && e.message.starts_with("expected a number")
                    && String::from_utf8_lossy(&unhex(v[2])).starts_with("Bad control data line: ")
            }
            _ => false,
        };
        if !ok {
            bad.push(format!("{line}\n    VOLAR: {got:?}"));
        }
        seen += 1;
    }
    assert!(
        bad.is_empty(),
        "{} of {seen} differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
    assert_eq!(seen, 86);
    // 37 load (r00 included), 45 read errors, 4 control-line stops.
    let count = |k: &str| {
        log.lines()
            .filter(|l| l.split(' ').nth(1) == Some(k))
            .count()
    };
    assert_eq!(
        (count("loads"), count("error"), count("stops")),
        (37, 45, 4)
    );
}
