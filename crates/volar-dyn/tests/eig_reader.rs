//! T850: AVL's eigenvalue data file reader (`EIGINP`) against the probe
//! `tools/probes/src/eiginp.f` (EIGINP copied verbatim) on the 9 sample
//! eig.txt files and 24 scenario files (`tools/probes/data/eig_files.txt`):
//! the stored eigenvalues bit for bit, the read error, and the files AVL
//! stops on. Each sample file read back equals the values `eig_file` wrote
//! (round trip).

use volar_dyn::eigen::{EigFileError, Eigenvalue, eig_file, read_eig_file};
use volar_testdata::{SYS_CASES, outputs_dir, parse_eig, runs_dir, workspace_root};

/// One file of the probe's output.
#[derive(Debug, Default)]
struct Probed {
    name: String,
    exit: i32,
    error: Option<bool>,
    eig: Vec<(usize, usize, f64, f64)>,
}

fn value(t: &str) -> f64 {
    match t {
        "NaN" => f64::NAN,
        "Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => t.parse().unwrap(),
    }
}

fn probed() -> Vec<Probed> {
    let text =
        std::fs::read_to_string(workspace_root().join("tests/data/probes/eiginp.txt")).unwrap();
    let mut out: Vec<Probed> = Vec::new();
    for line in text.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        match t.first().copied() {
            Some("TRY") => out.push(Probed {
                name: t[1].to_string(),
                ..Probed::default()
            }),
            Some("FILE") => out.last_mut().unwrap().error = Some(t[1] == "1"),
            Some("EXIT") => out.last_mut().unwrap().exit = t[1].parse().unwrap(),
            Some("EIG") => out.last_mut().unwrap().eig.push((
                t[1].parse().unwrap(),
                t[2].parse().unwrap(),
                value(t[3]),
                value(t[4]),
            )),
            _ => {}
        }
    }
    out
}

/// The scenario files as the probe's parent wrote them (each line with its
/// trailing blanks cut, as Fortran's TRIM does).
fn scenarios() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(workspace_root().join("tools/probes/data/eig_files.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("=== ") {
            out.push((name.to_string(), String::new()));
        } else {
            let body = &mut out.last_mut().unwrap().1;
            body.push_str(line.trim_end_matches(' '));
            body.push('\n');
        }
    }
    out
}

fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

#[test]
fn every_probe_file_reads_as_avl_reads_it() {
    let files = scenarios();
    let probe = probed();
    assert_eq!(files.len(), probe.len());
    let (mut crashes, mut errors, mut values) = (0, 0, 0);
    for ((name, body), p) in files.iter().zip(&probe) {
        assert_eq!(name, &p.name);
        let text = match name.strip_prefix('@') {
            Some(path) => std::fs::read_to_string(runs_dir().join(path))
                .unwrap()
                .replace("\r\n", "\n"),
            None => body.clone(),
        };
        match read_eig_file(&text) {
            Err(EigFileError::ShortHeader { lines }) => {
                assert!(lines < 3, "{name}");
                assert_ne!(p.exit, 0, "{name}: AVL read it");
                assert_eq!(p.error, None, "{name}");
                crashes += 1;
            }
            Ok(data) => {
                assert_eq!(p.exit, 0, "{name}: AVL stopped");
                assert_eq!(Some(data.read_error), p.error, "{name}: read error");
                errors += usize::from(data.read_error);
                let got: Vec<(usize, usize, f64, f64)> = data
                    .runs
                    .iter()
                    .enumerate()
                    .flat_map(|(ir, run)| {
                        run.iter()
                            .enumerate()
                            .map(move |(k, e)| (ir + 1, k + 1, e.re, e.im))
                    })
                    .collect();
                assert_eq!(got.len(), p.eig.len(), "{name}: {got:?}");
                for (g, w) in got.iter().zip(&p.eig) {
                    assert!(
                        g.0 == w.0 && g.1 == w.1 && same(g.2, w.2) && same(g.3, w.3),
                        "{name}: {g:?} vs AVL {w:?}"
                    );
                }
                values += got.len();
            }
        }
    }
    // 33 files: the 9 samples' (312 values) and the scenarios'.
    assert_eq!((probe.len(), crashes, errors), (33, 3, 5));
    assert_eq!(values, 351);
}

#[test]
fn sample_files_round_trip() {
    for name in SYS_CASES {
        let text = std::fs::read_to_string(outputs_dir().join(name).join("eig.txt"))
            .unwrap()
            .replace("\r\n", "\n");
        let data = read_eig_file(&text).unwrap();
        assert!(!data.read_error, "{name}");
        let rows = parse_eig(&text).unwrap();
        let runs: Vec<(usize, Vec<Eigenvalue>)> = data
            .runs
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.is_empty())
            .map(|(ir, r)| (ir + 1, r.clone()))
            .collect();
        assert_eq!(
            runs.iter().map(|r| r.1.len()).sum::<usize>(),
            rows.len(),
            "{name}"
        );
        // Written again with the file's own title line, it is the same file.
        let title = text.lines().next().unwrap().strip_prefix("# ").unwrap();
        assert_eq!(eig_file(title, &runs), text, "{name}");
    }
}
