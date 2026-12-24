//! T714: the FSB probe (`tools/probes/fsb/run.sh`) prints AVL's OUTSTRPB
//! listing (strip forces in body axes; AVL writes no MRF file for it) with
//! every real number in ES23.15E3, from a copy of AVL whose only change is
//! OUTSTRPB's FORMAT statements. Its numbers, rounded as the real listing
//! prints them (G12.5 for the references, surface sums and strip forces,
//! F10.5 for the strip geometry, F12.6 for the surface area and chord),
//! must give AVL's `text/fsb-1.txt` byte for byte for the six solver
//! samples: so the probe is the full-precision source of that listing
//! (T715 checks VOLAR's writer and own forces against it).

use volar_io::fortran_fmt::{fortran_f, fortran_g};
use volar_testdata::{CASE2_CASES, SIDESLIP_CASES, SOLVER_CASES, workspace_root};

/// Lines of the six listings, number fields among them, strip lines.
const COUNTS: (usize, usize, usize) = (933, 6623, 421);
/// The same at the sideslipped state (vanilla and bd, T745).
const COUNTS_S: (usize, usize, usize) = (276, 1952, 124);
/// The same at run case 2 (bd and supra, T1595).
const COUNTS_2: (usize, usize, usize) = (351, 2673, 171);

fn read(path: &str) -> String {
    String::from_utf8(
        std::fs::read(workspace_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}")),
    )
    .unwrap()
    .replace("\r\n", "\n")
}

/// Is `f` (23 bytes) an ES23.15E3 field: sign or blank, d.ddd...dE±ddd?
fn is_es(f: &[u8]) -> bool {
    f.len() == 23
        && (f[0] == b' ' || f[0] == b'-')
        && f[1].is_ascii_digit()
        && f[2] == b'.'
        && f[3..18].iter().all(u8::is_ascii_digit)
        && f[18] == b'E'
        && (f[19] == b'+' || f[19] == b'-')
        && f[20..23].iter().all(u8::is_ascii_digit)
}

/// A probe line split into its literal text and its ES23.15E3 fields, in
/// order: `(literal before the field, value)` and the literal after the
/// last field.
fn fields(line: &str) -> (Vec<(&str, f64)>, &str) {
    let b = line.as_bytes();
    let (mut out, mut from, mut i) = (Vec::new(), 0, 0);
    while i + 23 <= b.len() {
        if is_es(&b[i..i + 23]) {
            let v: f64 = line[i..i + 23].trim().parse().unwrap();
            out.push((&line[from..i], v));
            i += 23;
            from = i;
        } else {
            i += 1;
        }
    }
    (out, &line[from..])
}

/// The real listing's line from the probe's: each field printed as
/// OUTSTRPB's own format does.
fn rounded(line: &str) -> (String, usize, bool) {
    let (parts, tail) = fields(line);
    let strip = parts.len() == 15;
    let area = line.contains("Surface area Ssurf =");
    assert!(
        matches!(parts.len(), 0 | 2 | 3 | 15),
        "{} fields: {line}",
        parts.len()
    );
    let mut out = String::new();
    for (k, (lit, v)) in parts.iter().enumerate() {
        out += lit;
        out += &if strip && k < 7 {
            fortran_f(*v, 10, 5)
        } else if area {
            fortran_f(*v, 12, 6)
        } else {
            fortran_g(*v, 12, 5)
        };
    }
    out += tail;
    (out, parts.len(), strip)
}

/// (lines, number fields, strip lines) of the samples at a state (`1`, `2`
/// or `s`), each probe line rounded to AVL's text.
fn rounds(cases: &[&str], tag: &str) -> (usize, usize, usize) {
    let (mut lines, mut numbers, mut strips) = (0, 0, 0);
    for name in cases {
        let probe = read(&format!("reference/outputs/{name}/probe/fsb-{tag}.txt"));
        let text = read(&format!("reference/outputs/{name}/text/fsb-{tag}.txt"));
        assert_eq!(probe.lines().count(), text.lines().count(), "{name}");
        for (i, (p, t)) in probe.lines().zip(text.lines()).enumerate() {
            let (r, n, strip) = rounded(p);
            assert_eq!(r, t, "{name} line {}", i + 1);
            numbers += n;
            strips += usize::from(strip);
        }
        lines += text.lines().count();
    }
    (lines, numbers, strips)
}

#[test]
fn the_probe_rounds_to_avls_fsb_listing() {
    assert_eq!(rounds(&SOLVER_CASES, "1"), COUNTS);
}

/// T745: the probe at the sideslipped state of T390.
#[test]
fn the_sideslipped_probe_rounds_to_avls_fsb_listing() {
    assert_eq!(rounds(&SIDESLIP_CASES, "s"), COUNTS_S);
}

/// T1595: the probe at run case 2.
#[test]
fn the_second_run_cases_probe_rounds_to_avls_fsb_listing() {
    assert_eq!(rounds(&CASE2_CASES, "2"), COUNTS_2);
}

/// The probe's references and strip counts are the sample's own: a
/// probe from another file or state would not pass this.
#[test]
fn the_probe_has_every_strip_once() {
    let first = SOLVER_CASES.iter().map(|name| (name, 1));
    for (name, case) in first.chain(CASE2_CASES.iter().map(|name| (name, 2))) {
        let probe = read(&format!("reference/outputs/{name}/probe/fsb-{case}.txt"));
        let mut next = 1;
        for line in probe.lines() {
            let (parts, _) = fields(line);
            if parts.len() == 15 {
                let j: usize = parts[0].0.trim().parse().unwrap();
                assert_eq!(j, next, "{name}: strip order");
                next += 1;
            }
        }
        assert!(next > 1, "{name}: no strips");
    }
}
