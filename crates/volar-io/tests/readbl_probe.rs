//! T165: VOLAR reads airfoil coordinate files exactly as AVL's READBL does, on
//! every file of the probe input (`tools/probes/data/coord_files.txt`, probe
//! `readbl`): the same points bit for bit, the same name, and an error where
//! AVL reports a READ error, stops, or stops with a runtime error.
//!
//! T288: names in UTF-8 are AVL's first 80 bytes. Where that cut falls
//! inside a character AVL prints its first bytes (the probe output is then
//! not UTF-8); VOLAR drops the character with a warning, so the name must
//! equal AVL's without those bytes.

use volar_io::coords::read_coordinates;
use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

#[derive(Debug, Default)]
struct Avl {
    started: bool,
    done: bool,
    read_error: bool,
    nbl: Option<i64>,
    name: String,
    /// The name ends with the partial bytes of a character AVL's cut fell
    /// inside.
    split: bool,
    points: Vec<[f64; 2]>,
}

#[test]
fn matches_avl_on_every_probe_file() {
    let mut files: Vec<Vec<String>> = Vec::new();
    for line in read("tools/probes/data/coord_files.txt").lines() {
        if line == "@@@@ FILE" {
            files.push(Vec::new());
        } else {
            files.last_mut().unwrap().push(line.to_string());
        }
    }
    assert!(files.len() >= 100, "{} files", files.len());

    let mut avl: Vec<Avl> = (0..files.len()).map(|_| Avl::default()).collect();
    let mut current = 0;
    // Rows are read as UTF-8, a partial character as U+FFFD.
    let output = std::fs::read(workspace_root().join("tests/data/probes/readbl.txt")).unwrap();
    let output = String::from_utf8_lossy(&output).replace("\r\n", "\n");
    for row in output.lines() {
        let cols: Vec<&str> = row.split_whitespace().collect();
        match cols.first().copied() {
            Some("S") => {
                current = cols[1].parse::<usize>().unwrap() - 1;
                avl[current].started = true;
            }
            Some("R") => {
                let a = &mut avl[current];
                assert_eq!(cols[1].parse::<usize>().unwrap(), current + 1);
                a.nbl = Some(cols[2].parse().unwrap());
                let open = row.find('[').unwrap();
                let name = &row[open + 1..row.len() - 1];
                a.split = name.ends_with('\u{fffd}');
                assert_eq!(name.matches('\u{fffd}').count(), usize::from(a.split));
                a.name = name.trim_end_matches('\u{fffd}').to_string();
            }
            Some("P") => {
                let a = &mut avl[current];
                assert_eq!(cols[2].parse::<usize>().unwrap(), a.points.len() + 1);
                a.points
                    .push([cols[3].parse().unwrap(), cols[4].parse().unwrap()]);
            }
            Some("D") => avl[current].done = true,
            _ if row.contains("File READ error") => avl[current].read_error = true,
            _ => {}
        }
    }

    let mut kinds = [0usize; 4];
    let (mut splits, mut utf8_names) = (0, 0);
    for (k, (file, a)) in files.iter().zip(&avl).enumerate() {
        assert!(a.started, "file {}", k + 1);
        let text = file.join("\n") + "\n";
        let got = read_coordinates(&text);
        let what = format!("file {} {:?}", k + 1, &file[..file.len().min(4)]);
        if !a.done {
            // AVL stopped (STOP or a runtime error).
            kinds[0] += 1;
            match &got {
                Err(_) => {}
                Ok(f) => assert!(
                    f.exceeds_avl_limit(),
                    "{what}: AVL stops, VOLAR gives {f:?}"
                ),
            }
        } else if a.read_error {
            kinds[1] += 1;
            let e = got.expect_err(&what);
            assert!(e.message.contains("File READ error"), "{what}: {e}");
            assert!(e.line >= 1 && e.line <= file.len(), "{what}: {e}");
        } else if a.nbl == Some(0) {
            kinds[2] += 1;
            let f = got.expect(&what);
            assert!(f.points.is_empty(), "{what}: AVL ignores the file");
        } else {
            kinds[3] += 1;
            assert_eq!(a.nbl, Some(1), "{what}");
            let f = got.unwrap_or_else(|e| panic!("{what}: {e}"));
            assert!(!f.exceeds_avl_limit(), "{what}");
            assert_eq!(f.name.clone().unwrap_or_default(), a.name, "{what}");
            // The only warning is the split character's (T288).
            assert_eq!(
                f.warnings.len(),
                usize::from(a.split),
                "{what}: {:?}",
                f.warnings
            );
            if a.split {
                assert!(
                    f.warnings[0]
                        .message
                        .starts_with("the name line is longer than 80 bytes; AVL cuts it inside")
                );
            }
            splits += usize::from(a.split);
            utf8_names += usize::from(!a.name.is_ascii());
            assert_eq!(f.points.len(), a.points.len(), "{what}");
            for (i, (p, q)) in f.points.iter().zip(&a.points).enumerate() {
                assert!(
                    p.iter()
                        .zip(q)
                        .all(|(u, v)| u.to_bits() == v.to_bits() || (u.is_nan() && v.is_nan())),
                    "{what}: point {} is {p:?}, AVL {q:?}",
                    i + 1
                );
            }
        }
    }
    // Every outcome is covered.
    assert!(kinds.iter().all(|&c| c >= 3), "{kinds:?}");
    // T288's names: split inside a 2-byte and a 4-byte character, after
    // blanks, and after numbers; and non-ASCII names AVL read whole or cut
    // between characters.
    assert_eq!((splits, utf8_names), (4, 6));
}
