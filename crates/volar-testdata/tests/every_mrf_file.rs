//! T731: every MRF file of the reference outputs parses with
//! `volar_testdata::parse_mrf`: the main sessions' FT and ST files of every
//! sample and the command sessions' `mrf/*.txt` files (the sideslipped `-s`
//! ones too). The stability files' per-variable rows hold one value per
//! control or design variable; each listing file's rows follow its format,
//! with as many surfaces, strips, vortices, bodies or controls as its counts
//! say. A copy with its last row cut off fails.

use std::collections::BTreeMap;

use volar_testdata::{LISTING_KINDS, MrfFile, MrfRow, outputs_dir, parse_mrf};

/// Rows walked in order, each checked for its label and number of values.
struct Rows<'a> {
    rows: &'a [MrfRow],
    lines: &'a [&'a str],
    at: usize,
}

impl<'a> Rows<'a> {
    fn next(&mut self, label: &str, n: usize) -> Result<&'a MrfRow, String> {
        let r = self
            .rows
            .get(self.at)
            .ok_or_else(|| format!("row {}: missing ({label:?})", self.at + 1))?;
        self.at += 1;
        if !r.label.starts_with(label) {
            return Err(format!(
                "line {}: label {:?}, not {label:?}",
                r.line, r.label
            ));
        }
        if r.values.len() != n {
            return Err(format!(
                "line {}: {} values, not {n}",
                r.line,
                r.values.len()
            ));
        }
        Ok(r)
    }

    fn count(&mut self, label: &str) -> Result<usize, String> {
        Ok(self.next(label, 1)?.values[0] as usize)
    }

    /// FE's strip head `(3(I4),2X,A)`: three fixed fields that run
    /// together past 999.
    fn strip_head(&mut self) -> Result<[usize; 3], String> {
        let r = self
            .rows
            .get(self.at)
            .ok_or_else(|| "a strip head is missing".to_string())?;
        self.at += 1;
        if r.label != "Strip #, # Chordwise, First Vortex" {
            return Err(format!("line {}: label {:?}", r.line, r.label));
        }
        let line = self.lines[r.line - 1];
        let field = |k: usize| -> Result<usize, String> {
            line[4 * k..4 * k + 4]
                .trim()
                .parse()
                .map_err(|e| format!("line {}: {e}", r.line))
        };
        Ok([field(0)?, field(1)?, field(2)?])
    }

    fn done(&self) -> Result<(), String> {
        match self.rows.get(self.at) {
            None => Ok(()),
            Some(r) => Err(format!("line {}: a row after the last one", r.line)),
        }
    }
}

/// Checks a listing file's rows against its format; returns its rows.
fn check_listing(f: &MrfFile, lines: &[&str]) -> Result<usize, String> {
    let mut r = Rows {
        rows: &f.rows,
        lines,
        at: 0,
    };
    let kind = f.kind.as_str();
    if kind == "HINGE" {
        r.next("Sref, Cref", 2)?;
    } else if kind != "CNC" && kind != "VM" {
        r.next("Sref, Cref, Bref", 3)?;
        r.next("Xref, Yref, Zref", 3)?;
    }
    match kind {
        "SURF" => {
            for n in 1..=r.count("# surfaces")? {
                let a = r.next("Surface Forces (referred to Sref,Cref,Bref", 10)?;
                let b = r.next("Surface Forces (referred to Ssurf", 6)?;
                if a.values[0] as usize != n || b.values[0] as usize != n {
                    return Err(format!("line {}: surface {n} out of order", a.line));
                }
            }
        }
        "STRP" | "ELE" => {
            let mut next_strip = 1;
            for n in 1..=r.count(if kind == "STRP" {
                "surfaces"
            } else {
                "# surfaces"
            })? {
                let head = r.next("Surface #, # Chordwise, # Spanwise, First strip", 4)?;
                let [surface, n_chord, n_span, first] = head.values[..] else {
                    unreachable!()
                };
                if surface as usize != n || first as usize != next_strip {
                    return Err(format!("line {}: surface {n} head", head.line));
                }
                r.next("Surface area", 2)?;
                r.next("CLsurf, Clsurf, CYsurf", 8)?;
                r.next("CL_srf CD_srf", 2)?;
                for j in 0..n_span as usize {
                    let strip = next_strip + j;
                    if kind == "STRP" {
                        let row = r.next("", 15)?;
                        if row.values[0] as usize != strip {
                            return Err(format!("line {}: strip {strip}", row.line));
                        }
                        continue;
                    }
                    let [k, nc, first_vortex] = r.strip_head()?;
                    if k != strip || nc != n_chord as usize {
                        return Err(format!("strip {strip}: head ({k}, {nc})"));
                    }
                    r.next("Xle, Ave. Chord", 8)?;
                    r.next("cl, cd, cdv", 9)?;
                    for i in 0..nc {
                        let v = r.next("I, X, Y, Z, DX, Slope, dCp", 7)?;
                        if v.values[0] as usize != first_vortex + i {
                            return Err(format!("line {}: vortex {}", v.line, first_vortex + i));
                        }
                    }
                }
                next_strip += n_span as usize;
            }
        }
        "BODY" => {
            for n in 1..=r.count("# bodies")? {
                let b = r.next("Body Forces", 10)?;
                if b.values[0] as usize != n {
                    return Err(format!("line {}: body {n}", b.line));
                }
            }
        }
        "HINGE" => {
            for _ in 0..r.count("# controls")? {
                let h = r.next("Control Hinge Moments", 1)?;
                if h.name.is_empty() {
                    return Err(format!("line {}: no control name", h.line));
                }
            }
        }
        "CNC" => {
            for _ in 0..r.count("# strips")? {
                r.next("", 8)?;
            }
        }
        "VM" => {
            r.next("Mach, alpha, CLtot, beta, Sref, Bref", 6)?;
            for n in 1..=r.count("# surfaces")? {
                let head = r.next("Surface #, # strips", 2)?;
                if head.values[0] as usize != n {
                    return Err(format!("line {}: surface {n}", head.line));
                }
                r.next("2Ymin/Bref, 2Ymax/Bref", 2)?;
                let curve = "2Y/Bref, Vz/(q*Sref), Mx/(q*Bref*Sref)";
                if !r.next(curve, 3)?.label.ends_with(": root") {
                    return Err(format!("surface {n}: no root"));
                }
                for _ in 0..head.values[1] as usize {
                    let s = r.next(curve, 3)?;
                    if s.label != curve {
                        return Err(format!("line {}: label {:?}", s.line, s.label));
                    }
                }
                if !r.next(curve, 3)?.label.ends_with(": tip") {
                    return Err(format!("surface {n}: no tip"));
                }
            }
        }
        _ => return Err(format!("not a listing kind: {kind}")),
    }
    r.done()?;
    Ok(f.rows.len())
}

/// The stability files' per-variable rows: one value per control (`d*`)
/// or design variable (`g*`). Returns the number of such rows.
fn check_vectors(f: &MrfFile) -> Result<usize, String> {
    let (nd, ng) = (f.control_names.len(), f.design_names.len());
    if f.scalar("# control vars").is_some_and(|n| n as usize != nd) {
        return Err("control names and count differ".into());
    }
    for (key, v) in &f.vectors {
        let want = if key.ends_with("d*") {
            nd
        } else if key.ends_with("g*") {
            ng
        } else {
            return Err(format!("{key}: neither d* nor g*"));
        };
        if v.len() != want {
            return Err(format!("{key}: {} values, not {want}", v.len()));
        }
    }
    Ok(f.vectors.len())
}

fn files() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for sample in std::fs::read_dir(outputs_dir()).unwrap() {
        let dir = sample.unwrap().path();
        if !dir.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&dir).unwrap() {
            let p = entry.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if name.starts_with("ft-") || name.starts_with("st-") {
                out.push(p);
            }
        }
        if let Ok(mrf) = std::fs::read_dir(dir.join("mrf")) {
            out.extend(mrf.map(|e| e.unwrap().path()));
        }
    }
    out.sort();
    out
}

fn read(path: &std::path::Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap()).replace("\r\n", "\n")
}

#[test]
fn every_reference_mrf_file_parses() {
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let (mut rows, mut vectors) = (0, 0);
    for path in files() {
        let text = read(&path);
        let at = path.display();
        let f = parse_mrf(&text).unwrap_or_else(|e| panic!("{at}: {e:?}"));
        *kinds.entry(f.kind.clone()).or_default() += 1;
        if LISTING_KINDS.contains(&f.kind.as_str()) {
            let lines: Vec<&str> = text.lines().collect();
            rows += check_listing(&f, &lines).unwrap_or_else(|e| panic!("{at}: {e}"));
        } else {
            assert!(f.rows.is_empty(), "{at}");
            assert!(f.scalar("CLtot").is_some(), "{at}: no CLtot");
            vectors += check_vectors(&f).unwrap_or_else(|e| panic!("{at}: {e}"));
        }
    }
    eprintln!("{kinds:?}, {rows} listing rows, {vectors} per-variable rows");
    let kinds: Vec<(&str, usize)> = kinds.iter().map(|(k, n)| (k.as_str(), *n)).collect();
    assert_eq!(kinds, KINDS);
    assert_eq!((rows, vectors), ROWS);
}

/// Files by kind.
const KINDS: [(&str, usize); 11] = [
    ("BODY", 11),
    ("CNC", 11),
    ("DERMATB", 11),
    ("DERMATM", 11),
    ("DERMATS", 93),
    ("ELE", 11),
    ("HINGE", 11),
    ("STRP", 11),
    ("SURF", 11),
    ("TOT", 93),
    ("VM", 11),
];
/// Listing rows, and per-variable rows of the stability files.
const ROWS: (usize, usize) = (10618, 947);

#[test]
fn a_listing_cut_short_fails() {
    let mut checked = 0;
    for path in files() {
        let text = read(&path);
        let f = parse_mrf(&text).unwrap();
        if !LISTING_KINDS.contains(&f.kind.as_str()) || f.rows.is_empty() {
            continue;
        }
        let lines: Vec<&str> = text.lines().collect();
        let last = f.rows.last().unwrap().line;
        let cut: Vec<&str> = lines[..last - 1].to_vec();
        let g = parse_mrf(&(cut.join("\n") + "\n")).unwrap();
        assert!(
            check_listing(&g, &cut).is_err(),
            "{}: the cut copy passes",
            path.display()
        );
        checked += 1;
    }
    assert!(checked > 50, "{checked}");
}
