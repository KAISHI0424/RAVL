//! T181, T182: `.run` files are read as AVL's own `RUNGET` reads them.
//! Probe `runget` runs AVL's RUNGET (with PARSET) on every sample `.run`
//! file and on scenario files (`tools/probes/data/runget_files.txt`: names,
//! number forms, read errors, blank fields that crash AVL); VOLAR's
//! `read_run` gives the same run-case tables (ICON, CONVAL, PARVAL, titles,
//! NRUN), the same messages in order, and the same error or crash.

use volar_io::run::names::RunNames;
use volar_io::run::read::{RunGetError, RunTables, read_error_message, read_run};
use volar_testdata::{AVL_VERSION, workspace_root};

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
    /// `None` when AVL crashed (no FILE row); else whether RUNGET failed.
    error: Option<bool>,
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
                p.error = Some(f[1] == "1");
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

/// VOLAR's reading of one file, in the probe's form. `file_name` is the
/// name RUNGET prints in a read error.
fn volar(lines: &[String], controls: &[String], file_name: &str) -> Probe {
    let names = RunNames::new(&controls.iter().map(|c| c.as_bytes()).collect::<Vec<_>>());
    let mut t = RunTables::zeroed(controls.len());
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let report = read_run(&text, &names, &mut t);
    let mut messages = report.messages.clone();
    let error = match &report.error {
        None => Some(false),
        Some(RunGetError::ReadError { line, text }) => {
            let m = read_error_message(file_name, *line, text);
            messages.extend(m.split('\n').map(str::to_string));
            Some(true)
        }
        Some(RunGetError::AvlCrash { .. }) => None,
    };
    let mut cases = Vec::new();
    for k in 0..25 {
        let touched = t.titles[k].is_some()
            || t.icon[k].iter().any(|&c| c != 0)
            || t.conval[k].iter().any(|&x| x != 0.0)
            || t.parval[k].iter().any(|&x| x != 0.0);
        if touched {
            let hex: String = t.titles[k]
                .as_deref()
                .unwrap_or("")
                .bytes()
                .map(|b| format!("{b:02X}"))
                .collect();
            cases.push((
                k + 1,
                hex,
                t.icon[k].clone(),
                t.conval[k].iter().map(|x| x.to_bits()).collect(),
                t.parval[k].iter().map(|x| x.to_bits()).collect(),
            ));
        }
    }
    Probe {
        name: String::new(),
        messages,
        error,
        nrun: t.nrun,
        cases,
    }
}

#[test]
fn every_file_reads_as_in_avl() {
    let probes = probe_files();
    let sections = sections();
    assert_eq!(probes.len(), sections.len());
    let runs = workspace_root().join(format!("reference/avl-{AVL_VERSION}/runs"));
    let mut warnings = 0;
    let (mut errors, mut crashes) = (0, 0);
    for (p, (name, controls, lines)) in probes.iter().zip(&sections) {
        assert_eq!(&p.name, name);
        let lines = lines.clone().unwrap_or_else(|| {
            let bytes = std::fs::read(runs.join(&name[1..])).unwrap();
            let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
            text.lines().map(str::to_string).collect()
        });
        let file_name = name
            .strip_prefix('@')
            .unwrap_or("/tmp/ravl-runget-probe.run");
        let r = volar(&lines, controls, file_name);
        assert_eq!(r.messages, p.messages, "{name}");
        assert_eq!(r.error, p.error, "{name}");
        match p.error {
            None => crashes += 1,
            Some(true) => errors += 1,
            Some(false) => {}
        }
        if p.error.is_none() {
            // AVL crashed: nothing more to compare.
            continue;
        }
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
    assert_eq!((errors, crashes), (6, 3));
    // Every sample file reads without an error.
    assert!(
        probes
            .iter()
            .filter(|p| p.name.starts_with('@'))
            .all(|p| p.error == Some(false))
    );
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

/// T256: AVL keeps at most NRMAX = 25 run cases. A 26th (or any index
/// outside 1..25) prints AVL's NRMAX message and its lines are skipped up
/// to the next header; the file still reads without an error, so a file
/// whose only case is 26 leaves NRUN = 0. (The reference AVL, run on the
/// 26-case file, lists cases 1-25 after the same message.)
#[test]
fn run_case_limit_is_25() {
    let probes = probe_files();
    let get = |n: &str| probes.iter().find(|p| p.name == n).unwrap();
    let p25 = get("l01_25_cases");
    assert_eq!(
        (p25.error, p25.nrun, p25.cases.len()),
        (Some(false), 25, 25)
    );
    assert!(p25.messages.is_empty());
    let p26 = get("l02_26_cases");
    assert_eq!(
        (p26.error, p26.nrun, p26.cases.len()),
        (Some(false), 25, 25)
    );
    assert_eq!(
        p26.messages,
        [" RUNGET:  Run case array limit NRMAX exceeded:          26"]
    );
    // The 26th case's lines set nothing: case 25 keeps its own values.
    assert_eq!(p26.cases[24].4[10], 0.25f64.to_bits());
    let between = get("l03_26_between");
    assert_eq!(between.nrun, 25);
    assert_eq!(
        between.cases.iter().map(|c| c.0).collect::<Vec<_>>(),
        [1, 2, 25]
    );
    let only = get("l05_26_only");
    assert_eq!(
        (only.error, only.nrun, only.cases.len()),
        (Some(false), 0, 0)
    );
    let big = get("l04_big_and_negative");
    assert_eq!(big.messages.len(), 5);
    assert_eq!(big.nrun, 4);
}
