//! T181: names on `.run` lines are matched as AVL's own `RUNGET` matches
//! them. Probe `runget` runs AVL's RUNGET (with PARSET) on every sample
//! `.run` file and on scenario files (`tools/probes/data/runget_files.txt`);
//! RAVL's line classes, name tables and list-directed value reads give the
//! same run-case tables (ICON, CONVAL, PARVAL, titles, NRUN) and the same
//! messages, in order.

use ravl_io::run::lines::{RunLine, RunLines, out_of_range_message};
use ravl_io::run::names::RunNames;
use ravl_io::run::tables::{ICTOT, IPTOT, IVTOT, Slot};
use ravl_io::userio::read_reals;
use ravl_testdata::{AVL_VERSION, workspace_root};

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

/// One touched run case: IR, title hex, ICON, CONVAL and PARVAL (bits).
type Case = (usize, String, Vec<usize>, Vec<u64>, Vec<u64>);

/// One file the probe read.
#[derive(Debug, Default)]
struct Probe {
    name: String,
    messages: Vec<String>,
    nrun: usize,
    /// The touched cases.
    cases: Vec<Case>,
}

fn probe_files() -> Vec<Probe> {
    let text = read("tests/data/probes/runget.txt");
    let mut out: Vec<Probe> = Vec::new();
    let mut in_messages = false;
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if let Some(name) = line.strip_prefix("TRY ") {
            out.push(Probe {
                name: name.to_string(),
                ..Default::default()
            });
            in_messages = true;
            continue;
        }
        let p = out.last_mut().unwrap();
        if in_messages && !line.starts_with("FILE ") {
            p.messages.push(line.to_string());
            continue;
        }
        in_messages = false;
        let num = |s: &str| s.trim().parse::<f64>().unwrap().to_bits();
        match f[0] {
            "FILE" => {
                assert_eq!(f[1], "0", "{}: AVL read error", p.name);
                p.nrun = f[2].parse().unwrap();
            }
            "CASE" => p.cases.push((
                f[1].parse().unwrap(),
                f.get(2).unwrap_or(&"").to_string(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            )),
            "ICON" => p.cases.last_mut().unwrap().2.push(f[3].parse().unwrap()),
            "CONVAL" => p.cases.last_mut().unwrap().3.push(num(f[3])),
            "PARVAL" => p.cases.last_mut().unwrap().4.push(num(f[3])),
            _ => panic!("{line}"),
        }
    }
    out
}

/// The probe's input sections: name, control names, lines (None for a
/// sample file).
fn sections() -> Vec<(String, Vec<String>, Option<Vec<String>>)> {
    let text = read("tools/probes/data/runget_files.txt");
    let mut out: Vec<(String, Vec<String>, Option<Vec<String>>)> = Vec::new();
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("=== ") {
            let (name, controls) = head
                .split_once(" | ")
                .unwrap_or((head.trim_end_matches(" |"), ""));
            let controls = controls.split_whitespace().map(str::to_string).collect();
            let lines = (!name.starts_with('@')).then(Vec::new);
            out.push((name.trim().to_string(), controls, lines));
        } else {
            // The probe writes each line with TRIM (trailing blanks dropped).
            let l = line.trim_end_matches(' ').to_string();
            out.last_mut().unwrap().2.as_mut().unwrap().push(l);
        }
    }
    out
}

/// RAVL's reading of one file: messages and the touched cases, in the
/// probe's form.
fn ravl(lines: &[String], controls: &[String]) -> Probe {
    let names = RunNames::new(&controls.iter().map(|c| c.as_bytes()).collect::<Vec<_>>());
    let nv = IVTOT + controls.len();
    let nc = ICTOT + controls.len();
    let mut titles: Vec<Option<Vec<u8>>> = vec![None; 26];
    let mut icon = vec![vec![0usize; nv]; 26];
    let mut conval = vec![vec![0.0f64; nc]; 26];
    let mut parval = vec![vec![0.0f64; IPTOT]; 26];
    let mut messages = Vec::new();
    let mut nrun = 0;
    let mut state = RunLines::new();
    let value = |text: &str| read_reals(text, 1).unwrap()[0].value;
    for line in lines {
        let ir = state.current() as usize;
        match state.next_line(line) {
            RunLine::Case { index, title } => {
                nrun = nrun.max(index);
                titles[index] = Some(title.into_bytes());
            }
            RunLine::OutOfRange { index } => messages.push(out_of_range_message(index)),
            RunLine::Constraint {
                variable,
                constraint,
                value: v,
            } => match names.constraint_line(&variable, &constraint) {
                Ok((var, con)) => {
                    let iv = match var {
                        Slot::Fixed(v) => v.index(),
                        Slot::Control(n) => IVTOT + n,
                    };
                    let ic = match con {
                        Slot::Fixed(c) => c.index(),
                        Slot::Control(n) => ICTOT + n,
                    };
                    let x = value(&v);
                    icon[ir][iv - 1] = ic;
                    if let Some(x) = x {
                        conval[ir][ic - 1] = x;
                    }
                }
                Err(w) => messages.push(w),
            },
            RunLine::Parameter { name, value: v } => match names.parameter(&name) {
                Ok(p) => {
                    if let Some(x) = value(&v) {
                        parval[ir][p.index() - 1] = x;
                    }
                }
                Err(w) => messages.push(w),
            },
            RunLine::Ignored | RunLine::Other => {}
            other => panic!("not in these files: {other:?}"),
        }
    }
    let mut cases = Vec::new();
    for ir in 1..=25 {
        let touched = titles[ir].is_some()
            || icon[ir].iter().any(|&c| c != 0)
            || conval[ir].iter().any(|&x| x != 0.0)
            || parval[ir].iter().any(|&x| x != 0.0);
        if touched {
            let hex: String = titles[ir]
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect();
            cases.push((
                ir,
                hex,
                icon[ir].clone(),
                conval[ir].iter().map(|x| x.to_bits()).collect(),
                parval[ir].iter().map(|x| x.to_bits()).collect(),
            ));
        }
    }
    Probe {
        name: String::new(),
        messages,
        nrun,
        cases,
    }
}

#[test]
fn names_match_avl_on_every_file() {
    let probes = probe_files();
    let sections = sections();
    assert_eq!(probes.len(), sections.len());
    let runs = workspace_root().join(format!("reference/avl-{AVL_VERSION}/runs"));
    let mut warnings = 0;
    for (p, (name, controls, lines)) in probes.iter().zip(&sections) {
        assert_eq!(&p.name, name);
        let lines = lines.clone().unwrap_or_else(|| {
            let bytes = std::fs::read(runs.join(&name[1..])).unwrap();
            let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
            text.lines().map(str::to_string).collect()
        });
        let r = ravl(&lines, controls);
        assert_eq!(r.messages, p.messages, "{name}");
        assert_eq!(r.nrun, p.nrun, "{name}");
        assert_eq!(r.cases.len(), p.cases.len(), "{name}");
        for (a, b) in r.cases.iter().zip(&p.cases) {
            assert_eq!(a.0, b.0, "{name}: case");
            assert_eq!(a.1, b.1, "{name}: case {} title", a.0);
            assert_eq!(a.2, b.2, "{name}: case {} ICON", a.0);
            assert_eq!(a.3, b.3, "{name}: case {} CONVAL", a.0);
            assert_eq!(a.4, b.4, "{name}: case {} PARVAL", a.0);
        }
        warnings += p.messages.len();
    }
    assert_eq!(
        probes.iter().filter(|p| p.name.starts_with('@')).count(),
        16
    );
    assert!(warnings >= 20, "{warnings}");
}

/// The probe's copies of PARSET, PARNSET and RUNGET are checked verbatim by
/// `probe_copies.rs`; here, that all three are there.
#[test]
fn probe_copies_runget_parset_parnset() {
    let probe = read("tools/probes/src/runget.f");
    for name in [
        "SUBROUTINE PARSET",
        "SUBROUTINE PARNSET",
        "SUBROUTINE RUNGET(LU,FNAME,ERROR)",
    ] {
        assert!(
            probe.contains(&format!("C---- BEGIN copied from avl.f\n      {name}\n")),
            "{name}"
        );
    }
}
