//! T230: coordinate files with more points than AVL's arrays hold. AVL's
//! `READBL` stops on an `AFILE` or `BFILE` file of more than 300 points
//! (`IBX`), and `INPUT` on an `AIRFOIL` of 300 or more; VOLAR reads them all
//! and warns, quoting AVL's message, on the file-name line (the keyword line
//! for `AIRFOIL`).
//!
//! The files in `tests/data/avl-quirks/point-limits/` were loaded with the
//! reference AVL; `point-limits.txt` records whether AVL loaded each one or
//! stopped, with its message.

use volar_io::avl::parse_avl_in;
use volar_testdata::workspace_root;

fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn warns_exactly_where_avl_stops() {
    let dir = workspace_root().join("tests/data/avl-quirks/point-limits");
    let log = std::fs::read_to_string(dir.with_file_name("point-limits.txt")).unwrap();
    let (mut stops, mut loads) = (0, 0);
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let line = line.trim_end_matches('\r');
        let (name, rest) = line.split_once(' ').unwrap();
        let src = std::fs::read_to_string(dir.join(format!("{name}.avl"))).unwrap();
        let f = parse_avl_in(&src, &dir).unwrap();
        let lines: Vec<&str> = src.lines().collect();
        let warned: Vec<_> = f
            .warnings
            .iter()
            .filter(|w| w.message.contains("points; AVL 3.52 stops on"))
            .collect();
        assert_eq!(f.warnings.len(), warned.len(), "{name}: {:?}", f.warnings);
        let n: usize = name.rsplit('_').next().unwrap().parse().unwrap();
        if let Some(msg) = rest.strip_prefix("stops ") {
            assert_eq!(warned.len(), 1, "{name}");
            let w = warned[0];
            if name.starts_with("p_airfoil") {
                assert_eq!(lines[w.line - 1], "AIRFOIL", "{name}");
                assert!(
                    msg.starts_with("*** AINPUT: Airfoil array overflow"),
                    "{name}"
                );
                // T235: AVL's message word for word, with its number.
                assert!(
                    squeeze(&w.message).contains(&format!("\"{msg}\"")),
                    "{name}: {w:?}"
                );
                assert_eq!(
                    w.message,
                    format!(
                        "AIRFOIL has {n} points; AVL 3.52 stops on 300 or more (\"*** AINPUT: \
                         Airfoil array overflow.  Increase IBX to{:>12}\"), VOLAR reads them all",
                        n + 1
                    )
                );
            } else {
                // The READBL message, word for word, on the file-name line.
                assert!(
                    squeeze(&w.message).contains(&format!("\"{msg}\"")),
                    "{name}: {w:?}"
                );
                let (kind, file) = if name.starts_with("p_afile") {
                    ("airfoil", format!("af{n}.dat"))
                } else {
                    ("body", format!("bd{n}.dat"))
                };
                assert_eq!(lines[w.line - 1], file, "{name}");
                assert_eq!(
                    w.message,
                    format!(
                        "{kind} file {file} has {n} points; AVL 3.52 stops on more than 300 \
                         (\"*** READBL: Too many airfoil points. Increase IBX to{n:>12}\"), \
                         VOLAR reads them all"
                    )
                );
            }
            stops += 1;
        } else {
            assert_eq!(rest, "loads", "{name}");
            assert!(warned.is_empty(), "{name}: {warned:?}");
            loads += 1;
        }
        // VOLAR reads every point either way.
        if name.starts_with("p_bfile") {
            let shapes = volar_io::avl::read_body_shapes(&f, &dir);
            match &shapes[0] {
                volar_io::avl::BodyShape::Shape(c) => assert_eq!(c.points.len(), n, "{name}"),
                other => panic!("{name}: {other:?}"),
            }
        }
    }
    assert_eq!((stops, loads), (10, 5));
}
