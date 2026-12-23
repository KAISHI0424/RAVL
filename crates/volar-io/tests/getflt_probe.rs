//! T134: VOLAR's GETFLT against AVL's on every line of the probe input
//! (`tools/probes/data/getflt_lines.txt`, probe `getflt`).

use volar_io::userio::{GetfltError, getflt};
use volar_testdata::{probe_rows, workspace_root};

/// The array fill the probe uses: a field left unchanged reads back as this.
const UNCHANGED: f64 = 7777.0;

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
    let rows = probe_rows("getflt").unwrap();
    assert_eq!(rows.len(), 2 * lines.len());
    let mut by_status = [0usize; 3];
    for row in &rows {
        let (iline, ninp, status) = (row[0] as usize, row[1] as usize, row[2] as usize);
        let line = &lines[iline - 1];
        let mut a = [UNCHANGED; 130];
        let got = getflt(line, &mut a, ninp);
        by_status[status] += 1;
        let what = format!("line {iline} {line:?} with N = {ninp}");
        match status {
            0 => {
                let n = row[3] as usize;
                assert_eq!(got, Ok(n), "{what}");
                assert_eq!(row.len(), 4 + n, "{what}");
                for (k, (&mine, &avl)) in a[..n].iter().zip(&row[4..]).enumerate() {
                    assert!(
                        mine.to_bits() == avl.to_bits() || (mine.is_nan() && avl.is_nan()),
                        "{what}: value {} is {mine:e}, AVL {avl:e}",
                        k + 1
                    );
                }
                // Nothing past the fields read is touched.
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
    // The probe covers all three outcomes well.
    assert!(by_status.iter().all(|&c| c >= 10), "{by_status:?}");
}
