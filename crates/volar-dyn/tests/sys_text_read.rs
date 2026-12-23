//! T1187: MODE's `S` and `SC` text read back (`read_sys_text`): every
//! block of the 9 reference `sys-text.txt` files gives AVL's A and B (from
//! `sys.txt`, AVL's own values) within half a unit of each printed digit,
//! and `sys_text` of what was read prints the block byte for byte. Edge
//! cases: no controls, Fortran's three-digit exponent without `E`, and
//! the refusals with their line.

use volar_dyn::listing::{SysTextError, read_sys_text, sys_text};
use volar_dyn::sysmat::NSYS;
use volar_io::case::load;
use volar_testdata::{SYS_CASES, outputs_dir, runs_dir, sys_dump};

/// The blocks of a sys-text.txt file, in order.
fn blocks(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split_inclusive('\n') {
        if line.starts_with("# ") {
            out.push(String::new());
        } else {
            out.last_mut().unwrap().push_str(line);
        }
    }
    out
}

/// Half a unit of the last digit of a printed number (`0.6136E-01`,
/// `-32.18`, `-0.000`).
fn half_unit(x: &str) -> f64 {
    let (m, e) = match x.split_once('E') {
        Some((m, e)) => (m, e.parse::<i32>().unwrap()),
        None => (x, 0),
    };
    let digits = m.split_once('.').map_or(0, |(_, f)| f.len()) as i32;
    0.5 * 10f64.powi(e - digits)
}

#[test]
fn every_reference_block_reads_back() {
    let mut count = 0;
    let mut worst = 0.0f64;
    for name in SYS_CASES {
        let text = std::fs::read_to_string(outputs_dir().join(name).join("sys-text.txt"))
            .unwrap()
            .replace("\r\n", "\n");
        let case = load(&runs_dir().join(format!("{name}.avl"))).unwrap();
        let controls = case.avl.control_name_bytes();
        let dumps = sys_dump(name).unwrap();
        let found = blocks(&text);
        assert_eq!(found.len(), 2 * dumps.len(), "{name}");
        for (block, sys) in found
            .iter()
            .zip(dumps.iter().flat_map(|d| [&d.sysmat, &d.appmat]))
        {
            let r = read_sys_text(block).unwrap_or_else(|e| panic!("{name}: {e}"));
            let names: Vec<String> = controls
                .iter()
                .map(|c| {
                    String::from_utf8_lossy(&c[..c.len().min(12)])
                        .trim_end()
                        .to_string()
                })
                .collect();
            assert_eq!(r.controls, names, "{name}");
            let printed: Vec<Vec<&str>> = block
                .lines()
                .skip(2)
                .map(|l| l.split_whitespace().collect())
                .collect();
            assert_eq!(printed.len(), NSYS, "{name}");
            for (i, row) in printed.iter().enumerate() {
                assert_eq!(row.len(), NSYS + controls.len(), "{name}");
                for (j, token) in row.iter().take(NSYS).enumerate() {
                    let tol = half_unit(token);
                    let gap = (r.a[i][j] - sys.a[i][j]).abs();
                    assert!(
                        gap <= 1.0001 * tol,
                        "{name} A[{i}][{j}]: {} vs {}",
                        r.a[i][j],
                        sys.a[i][j]
                    );
                    worst = worst.max(gap / tol);
                }
                for c in 0..controls.len() {
                    let tol = half_unit(row[NSYS + c]);
                    let gap = (r.b[i][c] - sys.b[i][c]).abs();
                    assert!(gap <= 1.0001 * tol, "{name} B[{i}][{c}]");
                }
            }
            let bytes: Vec<&[u8]> = r.controls.iter().map(|c| c.as_bytes()).collect();
            assert_eq!(&sys_text(&r.a, &r.b, &bytes), block, "{name}");
            count += 1;
        }
    }
    assert_eq!(count, 78);
    // The bound is reached: some value sits half a unit from its print.
    assert!(worst > 0.9, "{worst}");
}

fn sample() -> String {
    let mut a = [[0.0; NSYS]; NSYS];
    for (i, row) in a.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (i as f64 - 5.5) * 10f64.powi(j as i32 - 6) + 0.25;
        }
    }
    let b: Vec<Vec<f64>> = (0..NSYS).map(|i| vec![i as f64 * 0.5 - 3.0]).collect();
    sys_text(&a, &b, &[b"flap".as_slice()])
}

#[test]
fn no_controls_and_long_exponents() {
    let mut a = [[0.0; NSYS]; NSYS];
    a[0][0] = 1.5;
    a[3][2] = -2.0;
    let text = sys_text(&a, &[], &[]);
    let r = read_sys_text(&text).unwrap();
    assert!(r.controls.is_empty());
    assert_eq!(r.a, a);
    assert!(r.b.iter().all(Vec::is_empty));
    // Leading blank lines skipped, text after the rows left alone.
    let r2 = read_sys_text(&format!(
        "\n\n{text}\n Enter output filename (or <Return>): "
    ))
    .unwrap();
    assert_eq!(r2, r);
    // A three-digit exponent prints without its E (G12.4 of -2.5e120).
    let mut tiny = [[0.0; NSYS]; NSYS];
    tiny[1][1] = 1e-100;
    tiny[2][2] = -2.5e120;
    let t = sys_text(&tiny, &[], &[]);
    assert!(
        t.contains(" 0.1000E-99 ") && t.contains(" -0.2500+121 "),
        "{t}"
    );
    let r = read_sys_text(&t).unwrap();
    assert!((r.a[1][1] / 1e-100 - 1.0).abs() < 1e-12, "{}", r.a[1][1]);
    assert!((r.a[2][2] / -2.5e120 - 1.0).abs() < 1e-12, "{}", r.a[2][2]);
    // Signs: u, w, p, r, x, z rows and columns flip on print and back.
    let text = sample();
    let r = read_sys_text(&text).unwrap();
    assert_eq!(r.controls, ["flap"]);
    assert_eq!(sys_text(&r.a, &r.b, &[b"flap".as_slice()]), text);
}

fn refused(text: &str) -> SysTextError {
    read_sys_text(text).unwrap_err()
}

#[test]
fn refusals_name_the_line() {
    let text = sample();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        refused("\n \n").to_string(),
        "line 3: no header line of state names"
    );
    assert_eq!(
        refused("\n u w q\n").to_string(),
        "line 2: not the header line of MODE's system text (u w q the v p r phi x y z psi |)"
    );
    // Rows missing: the text stops after row 5.
    let short = lines[..7].join("\n");
    assert_eq!(
        refused(&short).to_string(),
        "line 8: row 6 of 12 is missing"
    );
    // A row one field short.
    let mut cut: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let n = cut[4].len() - 12;
    cut[4].truncate(n);
    assert_eq!(
        refused(&cut.join("\n")).to_string(),
        "line 5: row 3 has 148 characters, not 160 (12 states and 1 controls)"
    );
    // A field that is not a number.
    let mut bad: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    bad[3].replace_range(13..25, "    x.yz    ");
    assert_eq!(
        refused(&bad.join("\n")).to_string(),
        "line 4: \"x.yz\" is not a number"
    );
    // Control names must follow " |  ".
    let mut head: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    head[1] = head[1].replacen(" |  flap", " |flap", 1);
    assert_eq!(
        refused(&head.join("\n")).to_string(),
        "line 2: control names must follow \" |  \""
    );
}
