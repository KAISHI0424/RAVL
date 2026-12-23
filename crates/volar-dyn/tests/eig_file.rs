//! T844: AVL's eigenvalue file writer (`EIGOUT`, the MODE menu's `W`).
//! Writing the values of each of the 9 `eig.txt` files, in their order and
//! with the title of the sample's `.avl` file, gives the file byte for
//! byte.

use volar_dyn::eigen::{Eigenvalue, eig_file};
use volar_testdata::{SYS_CASES, outputs_dir, parse_eig, sample_path};

fn grouped(rows: &[volar_testdata::Eigenvalue]) -> Vec<(usize, Vec<Eigenvalue>)> {
    let mut out: Vec<(usize, Vec<Eigenvalue>)> = Vec::new();
    for r in rows {
        let e = Eigenvalue { re: r.re, im: r.im };
        match out.last_mut() {
            Some((run, v)) if *run == r.run_case => v.push(e),
            _ => out.push((r.run_case, vec![e])),
        }
    }
    out
}

#[test]
fn every_eig_file_is_written_byte_for_byte() {
    let mut lines = 0;
    for name in SYS_CASES {
        let want = std::fs::read_to_string(outputs_dir().join(name).join("eig.txt")).unwrap();
        let src = std::fs::read_to_string(sample_path(&format!("{name}.avl"))).unwrap();
        let title = volar_io::avl::parse_avl(&src).unwrap().header.title;
        let rows = parse_eig(&want).unwrap();
        let got = eig_file(&title, &grouped(&rows));
        for (k, (g, w)) in got.lines().zip(want.lines()).enumerate() {
            assert_eq!(g, w, "{name} line {}", k + 1);
        }
        assert_eq!(got, want, "{name}");
        lines += rows.len();
    }
    // The 312 eigenvalues of the 39 run cases.
    assert_eq!(lines, 312);
}

#[test]
fn header_only_and_title_cut_at_80_characters() {
    let long = "x".repeat(90);
    let text = eig_file(&long, &[]);
    let want = format!("# {}\n# \n#   Run case     Eigenvalue\n", "x".repeat(80));
    assert_eq!(text, want);
    let text = eig_file("", &[(3, vec![])]);
    assert_eq!(text.lines().count(), 3);
    assert_eq!(text.lines().next().unwrap().len(), 82);
}

/// Expected lines printed by gfortran 13 with EIGOUT's FORMAT 2300.
#[test]
fn number_formats_of_g18_8() {
    let text = eig_file(
        "t",
        &[
            (
                12,
                vec![
                    Eigenvalue { re: -0.0, im: 0.0 },
                    Eigenvalue {
                        re: 1.0e-12,
                        im: -123_456_789.0,
                    },
                ],
            ),
            (
                1_234_567,
                vec![Eigenvalue {
                    re: 0.1,
                    im: 99_999_999.4,
                }],
            ),
        ],
    );
    let body: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(
        body,
        [
            "      12    -0.0000000         0.0000000    ",
            "      12    0.10000000E-11   -0.12345679E+09",
            " 1234567    0.10000000         99999999.    ",
        ]
    );
}
