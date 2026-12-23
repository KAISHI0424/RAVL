//! T895: VOLAR's GETINT against AVL's on every line of the GETFLT probe input
//! (`tools/probes/data/getflt_lines.txt`, probe `getint`): blanks, commas,
//! signs, `!`, `/`, repeat counts, reals, words and integers past `i32`.

use volar_io::userio::{GetfltError, getflt, getint, getint_fields};
use volar_testdata::{probe_rows, workspace_root};

/// The array fill the probe uses: a field left unchanged reads back as this.
const UNCHANGED: i32 = 7777;

fn input_lines() -> Vec<String> {
    let path = workspace_root().join("tools/probes/data/getflt_lines.txt");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    text.lines().map(str::to_string).collect()
}

#[test]
fn matches_avl_on_every_probe_line() {
    let lines = input_lines();
    assert!(lines.len() >= 300, "{} lines", lines.len());
    let rows = probe_rows("getint").unwrap();
    assert_eq!(rows.len(), 2 * lines.len());
    let mut by_status = [0usize; 3];
    for row in &rows {
        let (iline, ninp, status) = (row[0] as usize, row[1] as usize, row[2] as usize);
        let line = &lines[iline - 1];
        let mut a = [UNCHANGED; 130];
        let got = getint(line, &mut a, ninp);
        by_status[status] += 1;
        let what = format!("line {iline} {line:?} with N = {ninp}");
        match status {
            0 => {
                let n = row[3] as usize;
                assert_eq!(got, Ok(n), "{what}");
                assert_eq!(row.len(), 4 + n, "{what}");
                for (k, (&mine, &avl)) in a[..n].iter().zip(&row[4..]).enumerate() {
                    assert_eq!(f64::from(mine), avl, "{what}: value {}", k + 1);
                }
                assert!(a[n..].iter().all(|&v| v == UNCHANGED), "{what}");
            }
            1 => assert!(
                matches!(got, Err(GetfltError::NotANumber { .. })),
                "{what}: AVL sets ERROR, VOLAR gives {got:?}"
            ),
            2 => assert!(
                matches!(got, Err(GetfltError::PastEnd { .. })),
                "{what}: AVL stops with a runtime error, VOLAR gives {got:?}"
            ),
            s => panic!("unknown status {s}"),
        }
    }
    // Every outcome occurs: most lines hold reals or words (ERROR), a few
    // run past the line's end.
    assert!(
        by_status[0] >= 100 && by_status[1] >= 100 && by_status[2] >= 2,
        "{by_status:?}"
    );
}

#[test]
fn integer_edge_cases() {
    let mut a = [0; 4];
    assert_eq!(getint("2147483647 -2147483648", &mut a, 0), Ok(2));
    assert_eq!(a[..2], [i32::MAX, i32::MIN]);
    for bad in ["2147483648", "1.5", "1e0", "1.", "abc", "3 x"] {
        assert!(
            matches!(getint(bad, &mut a, 0), Err(GetfltError::NotANumber { .. })),
            "{bad}"
        );
    }
    let f = getint_fields("+3,,-0 ! 9", 0).unwrap();
    let v: Vec<_> = f.iter().map(|f| f.value).collect();
    assert_eq!(v, [Some(3.0), None, Some(-0.0)]);
    // The same line read as reals: GETFLT counts the same fields.
    let mut r = [0.0; 4];
    assert_eq!(getflt("+3,,-0 ! 9", &mut r, 0), Ok(3));
}
