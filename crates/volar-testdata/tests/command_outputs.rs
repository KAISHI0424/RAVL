//! T360: the reference outputs of AVL's other OPER commands (FN, FS, FSB,
//! FE, FB, HM, VM, CN, SM, SB, and FT and ST as text) for the first run
//! case of the six solver samples, from a second AVL session
//! (`tools/run_avl_commands.sh`).

use std::collections::BTreeSet;

use volar_testdata::{
    CASE2_CASES, CommandFormat, IMAGE_CASES, MRF_COMMANDS, SIDESLIP_CASES, SIDESLIP_MRF_COMMANDS,
    SOLVER_CASES, TEXT_COMMANDS, case2_output, command_output, outputs_dir, parse_mrf,
    reference_case, sideslip_output,
};

fn files_in(case: &str, folder: &str) -> BTreeSet<String> {
    std::fs::read_dir(outputs_dir().join(case).join(folder))
        .unwrap_or_else(|e| panic!("{case}/{folder}: {e}"))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// Each folder holds exactly the files the script writes, and none is
/// empty.
#[test]
fn every_solver_sample_has_every_command_output_and_nothing_else() {
    for case in SOLVER_CASES {
        let mut text: BTreeSet<String> =
            TEXT_COMMANDS.iter().map(|c| format!("{c}-1.txt")).collect();
        text.insert("keys.txt".into());
        text.insert("avl.log".into());
        let mut mrf: BTreeSet<String> = MRF_COMMANDS.iter().map(|c| format!("{c}-1.txt")).collect();
        // T390: the sideslipped state of two of them.
        if SIDESLIP_CASES.contains(&case) {
            text.extend(TEXT_COMMANDS.iter().map(|c| format!("{c}-s.txt")));
            text.insert("keys-s.txt".into());
            text.insert("avl-s.log".into());
            mrf.extend(SIDESLIP_MRF_COMMANDS.iter().map(|c| format!("{c}-s.txt")));
            for (format, commands) in [
                (CommandFormat::Text, &TEXT_COMMANDS[..]),
                (CommandFormat::Mrf, &SIDESLIP_MRF_COMMANDS[..]),
            ] {
                for c in commands {
                    let s = sideslip_output(case, format, c).unwrap();
                    assert!(s.lines().count() >= 3, "{case} {format:?} {c}-s");
                    assert!(!s.contains('\r'), "{case} {format:?} {c}-s");
                }
            }
        } else {
            assert!(sideslip_output(case, CommandFormat::Text, "ft").is_err());
        }
        // T727: run case 2 of bd and supra.
        if CASE2_CASES.contains(&case) {
            text.extend(TEXT_COMMANDS.iter().map(|c| format!("{c}-2.txt")));
            text.insert("keys-2.txt".into());
            text.insert("avl-2.log".into());
            mrf.extend(SIDESLIP_MRF_COMMANDS.iter().map(|c| format!("{c}-2.txt")));
            for (format, commands) in [
                (CommandFormat::Text, &TEXT_COMMANDS[..]),
                (CommandFormat::Mrf, &SIDESLIP_MRF_COMMANDS[..]),
            ] {
                for c in commands {
                    let s = case2_output(case, format, c).unwrap();
                    assert!(s.lines().count() >= 3, "{case} {format:?} {c}-2");
                    assert!(!s.contains('\r'), "{case} {format:?} {c}-2");
                }
            }
            // A different state from case 1.
            let ft = |f: fn(&str, CommandFormat, &str) -> Result<String, _>| {
                f(case, CommandFormat::Text, "ft").unwrap()
            };
            assert_ne!(ft(case2_output), ft(command_output), "{case}");
        } else {
            assert!(case2_output(case, CommandFormat::Text, "ft").is_err());
        }
        assert_eq!(files_in(case, "text"), text, "{case}/text");
        assert_eq!(files_in(case, "mrf"), mrf, "{case}/mrf");
        for (format, commands) in [
            (CommandFormat::Text, &TEXT_COMMANDS[..]),
            (CommandFormat::Mrf, &MRF_COMMANDS[..]),
        ] {
            for c in commands {
                let s = command_output(case, format, c).unwrap();
                assert!(s.lines().count() >= 3, "{case} {format:?} {c}");
                assert!(!s.contains('\r'), "{case} {format:?} {c}");
            }
        }
    }
    // T724: the Z-image sample has run case 1's files only.
    for case in IMAGE_CASES {
        let mut text: BTreeSet<String> =
            TEXT_COMMANDS.iter().map(|c| format!("{c}-1.txt")).collect();
        text.insert("keys.txt".into());
        text.insert("avl.log".into());
        let mrf: BTreeSet<String> = MRF_COMMANDS.iter().map(|c| format!("{c}-1.txt")).collect();
        assert_eq!(files_in(case, "text"), text, "{case}/text");
        assert_eq!(files_in(case, "mrf"), mrf, "{case}/mrf");
    }
    // Other samples outside the six have no such folders.
    assert!(!outputs_dir().join("ellip").join("text").exists());
    assert!(command_output("vanilla", CommandFormat::Mrf, "ft").is_err());
    assert!(command_output("vanilla", CommandFormat::Mrf, "fsb").is_err());
    assert!(command_output("ellip", CommandFormat::Text, "ft").is_err());
    assert!(sideslip_output("vanilla", CommandFormat::Mrf, "fsb").is_err());
    assert!(sideslip_output("vanilla", CommandFormat::Mrf, "ft").is_ok());
}

/// T390: the sideslipped session sets run case 1 directly (alpha, beta,
/// the three rates, every control, the rudder at 5 degrees), then saves
/// every command as text and in MRF, FT and ST included. Its state is in
/// each derivative listing's head.
#[test]
fn the_sideslipped_session_is_the_documented_one() {
    for (case, controls) in [
        ("vanilla", &["flap", "aileron", "elevator", "rudder"][..]),
        ("bd", &["elevator", "rudder"][..]),
    ] {
        let mut want = String::from("oper\n1\na a 4\nb b 4\nr r 0.05\np p 0\ny y 0.03\n");
        for (k, name) in controls.iter().enumerate() {
            let v = if *name == "rudder" { 5 } else { 0 };
            want += &format!("d{0} d{0} {v}\n", k + 1);
        }
        want += "x\n";
        for c in TEXT_COMMANDS {
            want += &format!("{c} text-{c}-s.txt\n");
        }
        want += "mrf\n";
        for c in SIDESLIP_MRF_COMMANDS {
            want += &format!("{c} mrf-{c}-s.txt\n");
        }
        want += "\nquit\n";
        let keys = std::fs::read_to_string(outputs_dir().join(case).join("text/keys-s.txt"))
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(keys, want, "{case}");
        for c in ["ft", "st", "sm", "sb"] {
            let m = parse_mrf(&sideslip_output(case, CommandFormat::Mrf, c).unwrap()).unwrap();
            let s = |k: &str| m.scalar(k).unwrap_or_else(|| panic!("{case} {c}: no {k}"));
            assert_eq!(
                [s("Alpha"), s("Beta"), s("p'b/2V"), s("qc/2V"), s("r'b/2V")],
                [4.0, 4.0, 0.05, 0.0, 0.03],
                "{case} {c}"
            );
            let names: Vec<&str> = m.controls.iter().map(|c| c.0.as_str()).collect();
            assert_eq!(names, controls, "{case} {c}");
            for (name, value) in &m.controls {
                let want = if name == "rudder" { 5.0 } else { 0.0 };
                assert_eq!(*value, want, "{case} {c} {name}");
            }
        }
    }
}

/// The session: run case 1, every command as text, then the MRF toggle
/// and the commands the main session lacks.
#[test]
fn the_keystrokes_are_the_documented_session() {
    let mut want = String::from("oper\n1\nx\n");
    for c in TEXT_COMMANDS {
        want += &format!("{c} text-{c}-1.txt\n");
    }
    want += "mrf\n";
    for c in MRF_COMMANDS {
        want += &format!("{c} mrf-{c}-1.txt\n");
    }
    want += "\nquit\n";
    for case in SOLVER_CASES {
        let keys = std::fs::read_to_string(outputs_dir().join(case).join("text/keys.txt"))
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(keys, want, "{case}");
    }
}

/// Every file is the output of its command: the MRF files by their kind
/// line, the text files by their heading.
#[test]
fn each_file_holds_the_output_of_its_command() {
    let kinds = [
        ("fn", "SURF"),
        ("fs", "STRP"),
        ("fe", "ELE"),
        ("fb", "BODY"),
        ("hm", "HINGE"),
        ("vm", "VM"),
        ("cn", "CNC"),
        ("sm", "DERMATM"),
        ("sb", "DERMATB"),
    ];
    assert_eq!(kinds.map(|k| k.0), MRF_COMMANDS);
    // A line of each text listing that no other command prints.
    let headings = [
        (
            "fn",
            " Surface Forces (referred to Sref,Cref,Bref about Xref,Yref,Zref)",
        ),
        ("fs", " Strip Forces referred to Strip Area, Chord"),
        (
            "fsb",
            " Body Axes Strip Forces referred to Strip Area, Chord, about strip c/4",
        ),
        ("fe", " Vortex Strengths (by surface, by strip)"),
        (
            "fb",
            " Body Forces (referred to Sref,Cref,Bref about Xref,Yref,Zref)",
        ),
        ("hm", " Control Hinge Moments"),
        ("vm", " Shear/q and Bending Moment/q vs Y"),
        ("st", " Stability-axis derivatives..."),
        ("sm", " Derivatives..."),
        ("sb", " Geometry-axis derivatives..."),
    ];
    let has = |text: &str, heading: &str| text.lines().any(|l| l.trim_end() == heading);
    for case in SOLVER_CASES {
        for (c, kind) in kinds {
            let s = command_output(case, CommandFormat::Mrf, c).unwrap();
            let mut lines = s.lines();
            assert_eq!(lines.next(), Some(kind), "{case} mrf {c}");
            assert_eq!(lines.next(), Some("VERSION 1.0"), "{case} mrf {c}");
        }
        let texts: Vec<(&str, String)> = TEXT_COMMANDS
            .iter()
            .map(|c| (*c, command_output(case, CommandFormat::Text, c).unwrap()))
            .collect();
        for (c, heading) in headings {
            for (other, text) in &texts {
                assert_eq!(
                    has(text, heading),
                    *other == c,
                    "{case}: {heading:?} in {other}"
                );
            }
        }
        // FT is the totals alone; the three derivative listings repeat them.
        for (c, text) in &texts {
            assert_eq!(
                has(text, " Vortex Lattice Output -- Total Forces"),
                ["ft", "st", "sm", "sb"].contains(c),
                "{case} {c}"
            );
        }
        // The spanloading file is a bare table: eight numbers a line.
        let cn = command_output(case, CommandFormat::Text, "cn").unwrap();
        for line in cn.lines().filter(|l| !l.trim().is_empty()) {
            let n = line
                .split_whitespace()
                .filter(|t| t.parse::<f64>().is_ok())
                .count();
            assert_eq!(n, line.split_whitespace().count(), "{case} cn: {line:?}");
        }
    }
}

/// The value after `name =` (blanks allowed before the `=`) in a text
/// listing, with the number of decimals printed. The name must start a
/// word, so `e` does not match `Plane`.
fn printed(text: &str, name: &str) -> (f64, usize) {
    for line in text.lines() {
        let mut from = 0;
        while let Some(k) = line[from..].find(name) {
            let start = from + k;
            from = start + name.len();
            let word_start = start == 0 || line[..start].ends_with([' ', '|']);
            let Some(rest) = line[from..].trim_start().strip_prefix('=') else {
                continue;
            };
            if !word_start {
                continue;
            }
            let token = rest.split_whitespace().next().unwrap();
            let decimals = token.split_once('.').map_or(0, |(_, d)| d.len());
            return (token.parse().unwrap(), decimals);
        }
    }
    panic!("no {name}");
}

/// The second session solved the same run case as the main one: its text
/// FT and ST listings are the main session's MRF values rounded to the
/// printed digits, and its MRF listings repeat the state bit for bit.
#[test]
fn the_second_session_is_at_the_main_sessions_solution() {
    let mut checked = 0;
    for case in SOLVER_CASES {
        let main = reference_case(case).unwrap();
        let (ft, st) = (&main.forces[0], &main.stability[0]);
        let text_ft = command_output(case, CommandFormat::Text, "ft").unwrap();
        for name in [
            "Alpha", "Beta", "Mach", "CLtot", "CDtot", "CYtot", "Cmtot", "CLff", "e",
        ] {
            let (got, decimals) = printed(&text_ft, name);
            let want = ft.scalar(name).unwrap_or_else(|| panic!("{case}: {name}"));
            let half_digit = 0.5000001 * 10f64.powi(-(decimals as i32));
            assert!(
                (got - want).abs() <= half_digit,
                "{case} {name}: printed {got}, MRF {want:e}"
            );
            checked += 1;
        }
        let text_st = command_output(case, CommandFormat::Text, "st").unwrap();
        for (name, mrf) in [("Neutral point  Xnp", "Neutral point Xnp"), ("CLa", "CLa")] {
            let (got, decimals) = printed(&text_st, name);
            let want = st.scalar(mrf).unwrap_or_else(|| panic!("{case}: {mrf}"));
            let half_digit = 0.5000001 * 10f64.powi(-(decimals as i32));
            assert!(
                (got - want).abs() <= half_digit,
                "{case} {name}: printed {got}, MRF {want:e}"
            );
            checked += 1;
        }
        for c in ["sm", "sb"] {
            let own = parse_mrf(&command_output(case, CommandFormat::Mrf, c).unwrap())
                .unwrap_or_else(|e| panic!("{case} mrf {c}: {e:?}"));
            for name in [
                "Sref",
                "Cref",
                "Bref",
                "Xref",
                "Yref",
                "Zref",
                "Alpha",
                "Beta",
                "Mach",
                "CLtot",
                "CDtot",
                "CYtot",
                "Cmtot",
                "CXtot",
                "CZtot",
                "# vortices",
            ] {
                let (a, b) = (own.scalar(name), st.scalar(name));
                assert!(a.is_some(), "{case} {c}: no {name}");
                assert_eq!(
                    a.map(f64::to_bits),
                    b.map(f64::to_bits),
                    "{case} {c} {name}: {a:?} vs {b:?}"
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 6 * (9 + 2 + 2 * 16));
}
