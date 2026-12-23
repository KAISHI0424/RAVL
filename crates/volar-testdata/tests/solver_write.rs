//! T838: `write_solver` prints a parsed solver dump back byte for byte, on
//! every dump in `reference/outputs` (comments and AVL's messages in place),
//! so the parser is shown to keep every value. A changed value, a dropped
//! message or a moved one changes the text.

use volar_testdata::{SOLVER_CASES, outputs_dir, parse_solver, write_solver};

fn dumps() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(outputs_dir()).unwrap() {
        let path = e.unwrap().path().join("solver.txt");
        if path.is_file() {
            let bytes = std::fs::read(&path).unwrap();
            // Windows checks text files out with CRLF line ends.
            let text = String::from_utf8(bytes).unwrap().replace("\r\n", "\n");
            out.push((path.display().to_string(), text));
        }
    }
    out.sort();
    out
}

#[test]
fn every_dump_round_trips_byte_for_byte() {
    let all = dumps();
    assert_eq!(all.len(), 50);
    for (path, text) in &all {
        let d = parse_solver(text).unwrap_or_else(|e| panic!("{path}: {e:?}"));
        let back = write_solver(&d);
        if back != *text {
            let line = back
                .lines()
                .zip(text.lines())
                .position(|(a, b)| a != b)
                .unwrap_or(back.lines().count().min(text.lines().count()));
            panic!(
                "{path}: line {}: wrote {:?}, file has {:?}",
                line + 1,
                back.lines().nth(line),
                text.lines().nth(line)
            );
        }
    }
}

#[test]
fn a_changed_value_or_message_changes_the_text() {
    for case in SOLVER_CASES {
        let path = outputs_dir().join(case).join("solver.txt");
        let text = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let d = parse_solver(&text).unwrap();
        // One ulp in one GAM entry.
        let mut e = d.clone();
        e.gam[0][0] = f64::from_bits(e.gam[0][0].to_bits() ^ 1);
        assert!(write_solver(&e) != text, "{case}: gam");
        // A message moved by one row.
        let mut m = d.clone();
        let k = m.other_lines.iter().position(|(at, _)| *at > 0).unwrap();
        m.other_lines[k].0 += 1;
        assert!(write_solver(&m) != text, "{case}: message");
        // A dropped message.
        let mut x = d.clone();
        x.other_lines.remove(0);
        assert!(write_solver(&x) != text, "{case}: dropped");
        // Every message is among the other lines, in order.
        let msgs: Vec<&String> = d
            .other_lines
            .iter()
            .map(|(_, l)| l)
            .filter(|l| !l.starts_with('#'))
            .collect();
        assert_eq!(msgs, d.messages.iter().collect::<Vec<_>>(), "{case}");
    }
}
