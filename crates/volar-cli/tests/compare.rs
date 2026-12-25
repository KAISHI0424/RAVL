//! T2960: `volar compare FIRST SECOND [--case N] [--strips]` prints the
//! differences of two `volar solve --json` files.
//!
//! - vanilla against itself: every number of the file's cases, both columns
//!   equal, no change;
//! - vanilla against a version with another wing: every line is read back and
//!   checked against the two JSON files' numbers and their subtraction, and
//!   every number of the state, totals, controls, surfaces and strips has
//!   its line;
//! - a renamed surface and another strip count are named, with no numbers
//!   compared across them;
//! - which run cases go together: by number, one case of each file whatever
//!   its number, `--case`;
//! - numbers that only one file has, NaN written as text, and two surfaces
//!   of the same name (made by hand);
//! - files that can't be compared: the exact message, exit 1.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::{Value, json};
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

/// What `volar compare ARGS` prints; it must exit 0 with nothing on stderr.
fn compared(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, &[&["compare"], args].concat());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {err}");
    assert_eq!(err, "", "{args:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// A folder with vanilla, its airfoil and run cases.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-compare-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["vanilla.avl", "vanilla.run", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    dir
}

/// Writes `name`.avl, vanilla with `edits` (each found once), and its run cases.
fn version(dir: &Path, name: &str, edits: &[(&str, &str)]) {
    let mut text = std::fs::read_to_string(dir.join("vanilla.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    for (old, new) in edits {
        assert_eq!(text.matches(old).count(), 1, "{old:?}");
        text = text.replace(old, new);
    }
    std::fs::write(dir.join(format!("{name}.avl")), text).unwrap();
    std::fs::copy(dir.join("vanilla.run"), dir.join(format!("{name}.run"))).unwrap();
}

/// Solves `cases` of `name`.avl into `name`.json, and reads it.
fn solved(dir: &Path, name: &str, cases: &str) -> Value {
    let (avl, json) = (format!("{name}.avl"), format!("{name}.json"));
    let out = volar(
        dir,
        &[
            "solve", &avl, "--json", "--case", cases, "--output", &json, "-q",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&std::fs::read(dir.join(json)).unwrap()).unwrap()
}

const TIP: &str = "0.2     5.0    1.0     0.6     0.0   0          0";

/// The change that a line shows (0 when blank) is `a - b` to 5 decimals.
#[track_caller]
fn check(line: &str, shown: [&str; 2], change: Option<&str>, a: f64, b: f64) {
    for (s, x) in shown.iter().zip([a, b]) {
        assert!((s.parse::<f64>().unwrap() - x).abs() <= 5.1e-6, "{line}");
        assert_ne!(*s, "-0.00000", "{line}");
    }
    if let Some(c) = change {
        assert!(c.starts_with(['+', '-']), "{line}");
        assert_ne!(c.trim_start_matches(['+', '-']), "0.00000", "{line}");
    }
    let c = change.map_or(0.0, |c| c.parse().unwrap());
    assert!((c - (a - b)).abs() <= 5.1e-6, "{line}: {}", a - b);
}

/// Reads `text`, the comparison of case `a` with `b`, back against them;
/// the number of lines of numbers.
fn read_back(text: &str, a: &Value, b: &Value) -> usize {
    let mut table = String::new();
    let mut lines = 0;
    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with("first: ") || line.starts_with("second: ") || line.is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            table = line.split("  ").next().unwrap().trim().to_string();
            continue;
        }
        let cells: Vec<&str> = line.split_whitespace().collect();
        let surface = |c: &Value| {
            let all = c["surfaces"].as_array().unwrap();
            all.iter().find(|s| s["name"] == table.as_str()).cloned()
        };
        let number = |v: &Value| v.as_f64().unwrap_or_else(|| panic!("{line}: {v}"));
        if cells[0] == "strip" {
            assert_eq!(
                line,
                "  strip       Yle        cl    change      c_cl    change        cd    change     cm_c4    change"
            );
            names.clear();
            continue;
        }
        lines += 1;
        if let Ok(n) = cells[0].parse::<usize>() {
            // A strip: the columns by their places, for a blank change.
            let (p, q) = (surface(a).unwrap(), surface(b).unwrap());
            let (p, q) = (&p["strips"][n - 1], &q["strips"][n - 1]);
            let at = |i: usize| line.get(i..(i + 10).min(line.len())).unwrap_or("").trim();
            assert!((at(7).parse::<f64>().unwrap() - number(&p["Yle"])).abs() <= 5.1e-6);
            for (k, key) in ["cl", "c_cl", "cd", "cm_c4"].iter().enumerate() {
                let (u, v) = (number(&p[*key]), number(&q[*key]));
                let change = Some(at(27 + 20 * k)).filter(|c| !c.is_empty());
                let first = at(17 + 20 * k);
                check(line, [first, &format!("{v}")], change, u, v);
            }
            continue;
        }
        let name = cells[0];
        let of = |c: &Value| match table.as_str() {
            "State" => number(&c["state"][name]),
            "Totals" => number(&c["totals"][name]),
            "Controls (deg)" => {
                let all = c["controls"].as_array().unwrap();
                let one = all.iter().find(|x| x["name"] == name).unwrap();
                number(&one["deflection"])
            }
            _ => number(&surface(c).unwrap_or_else(|| panic!("table {table}"))[name]),
        };
        check(
            line,
            [cells[1], cells[2]],
            cells.get(3).copied(),
            of(a),
            of(b),
        );
    }
    lines
}

/// The lines of numbers that a comparison of `a` with a case of the same
/// surfaces has.
fn expected_lines(a: &Value, strips: bool) -> usize {
    let len = |k: &str| a[k].as_object().unwrap().len();
    let surfaces = a["surfaces"].as_array().unwrap();
    let of_strips: usize = surfaces
        .iter()
        .map(|s| s["strips"].as_array().unwrap().len())
        .sum();
    len("state")
        + len("totals")
        + a["controls"].as_array().unwrap().len()
        + 8 * surfaces.len()
        + if strips { of_strips } else { 0 }
}

#[test]
fn a_file_with_itself_has_no_change() {
    let dir = folder("itself");
    let v = solved(&dir, "vanilla", "all");
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() > 1);
    let text = compared(&dir, &["vanilla.json", "vanilla.json", "--strips"]);
    let parts: Vec<String> = text
        .split("\nfirst: ")
        .map(|p| format!("first: {}", p.trim_start_matches("first: ")))
        .collect();
    assert_eq!(parts.len(), cases.len());
    for (part, c) in parts.iter().zip(cases) {
        assert_eq!(read_back(part, c, c), expected_lines(c, true));
        assert!(!part.contains('+'), "{part}");
        let heading = format!(
            "Plane Vanilla, run case {}: {}",
            c["case"],
            c["title"].as_str().unwrap()
        );
        assert!(
            part.starts_with(&format!("first:  {heading}\nsecond: {heading}\n\nState ")),
            "{part}"
        );
    }
}

#[test]
fn every_number_of_two_versions_is_compared() {
    let dir = folder("versions");
    version(&dir, "v2", &[(TIP, &TIP.replace("0.6 ", "0.75"))]);
    let a = solved(&dir, "v2", "all");
    let b = solved(&dir, "vanilla", "all");
    for n in 1..=a["cases"].as_array().unwrap().len() {
        let (x, y) = (&a["cases"][n - 1], &b["cases"][n - 1]);
        let case = n.to_string();
        for strips in [false, true] {
            let mut args = vec!["v2.json", "vanilla.json", "--case", &case];
            if strips {
                args.push("--strips");
            }
            let text = compared(&dir, &args);
            assert_eq!(read_back(&text, x, y), expected_lines(x, strips), "{text}");
            // The wing's area grew, so there is a change to see.
            assert!(text.contains('+'), "{text}");
            assert!(!text.contains("Only in"), "{text}");
        }
        // The other way round, the same changes with the other sign.
        let back = compared(&dir, &["vanilla.json", "v2.json", "--case", &case]);
        assert_eq!(read_back(&back, y, x), expected_lines(y, false));
    }
}

#[test]
fn surfaces_and_strips_of_one_file_only_are_named() {
    let dir = folder("surfaces");
    version(
        &dir,
        "v2",
        &[
            ("SURFACE\nV-stab\n", "SURFACE\nFin\n"),
            ("6           1.0      6 ", "6           1.0      8 "),
        ],
    );
    let a = solved(&dir, "v2", "1")["cases"][0].clone();
    let b = solved(&dir, "vanilla", "1")["cases"][0].clone();
    let text = compared(&dir, &["v2.json", "vanilla.json", "--strips"]);
    assert!(
        text.ends_with("\nOnly in the first: Fin\n\nOnly in the second: V-stab\n"),
        "{text}"
    );
    let note = "  strips not compared: 8 in the first, 6 in the second\n";
    // H-stab and its mirror image; the wing's strips are still compared.
    assert_eq!(text.matches(note).count(), 2, "{text}");
    let numbers: String = text
        .lines()
        .take_while(|l| !l.starts_with("Only in"))
        .filter(|l| !l.contains("strips not compared"))
        .map(|l| format!("{l}\n"))
        .collect();
    let fixed = a["state"].as_object().unwrap().len() + a["totals"].as_object().unwrap().len();
    let wing = a["surfaces"][0]["strips"].as_array().unwrap().len();
    assert_eq!(read_back(&numbers, &a, &b), fixed + 4 + 4 * 8 + 2 * wing);
}

#[test]
fn cases_go_together_by_number() {
    let dir = folder("cases");
    let all = solved(&dir, "vanilla", "all");
    let write = |name: &str, cases: &[usize]| {
        let cases: Vec<Value> = cases.iter().map(|&n| all["cases"][n - 1].clone()).collect();
        let text = json!({ "cases": cases }).to_string();
        std::fs::write(dir.join(name), text).unwrap();
    };
    write("a.json", &[1, 3, 2]);
    write("b.json", &[2, 4, 3]);
    write("one.json", &[1]);
    write("four.json", &[4]);
    let numbers = |args: &[&str]| -> Vec<(String, String)> {
        let text = compared(&dir, args);
        let of = |start: &str| -> Vec<String> {
            text.lines()
                .filter_map(|l| l.strip_prefix(start))
                .map(|l| l.split("run case ").nth(1).unwrap()[..1].to_string())
                .collect()
        };
        of("first: ").into_iter().zip(of("second: ")).collect()
    };
    let same = |n: &[&str]| -> Vec<(String, String)> {
        n.iter().map(|n| (n.to_string(), n.to_string())).collect()
    };
    assert_eq!(numbers(&["a.json", "b.json"]), same(&["3", "2"]));
    assert_eq!(numbers(&["b.json", "a.json"]), same(&["2", "3"]));
    assert_eq!(numbers(&["a.json", "b.json", "--case", "2"]), same(&["2"]));
    assert_eq!(numbers(&["a.json", "one.json"]), same(&["1"]));
    // One case each: compared, whatever the numbers.
    assert_eq!(
        numbers(&["one.json", "four.json"]),
        [("1".to_string(), "4".to_string())]
    );
    refused(
        &dir,
        &["a.json", "four.json"],
        "the two files have no run case of the same number",
    );
    refused(
        &dir,
        &["a.json", "b.json", "--case", "4"],
        "the first file has no run case 4",
    );
    refused(
        &dir,
        &["a.json", "b.json", "--case", "1"],
        "the second file has no run case 1",
    );
    // With --case the numbers must be equal, for one case each too.
    refused(
        &dir,
        &["one.json", "four.json", "--case", "1"],
        "the second file has no run case 1",
    );
}

#[track_caller]
fn refused(dir: &Path, args: &[&str], message: &str) {
    let out = volar(dir, &[&["compare"], args].concat());
    assert_eq!(out.status.code(), Some(1), "{args:?}");
    assert!(out.stdout.is_empty(), "{args:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("volar compare: {message}\n")
    );
}

/// The whole text of two small cases made by hand.
#[test]
fn numbers_of_one_file_only_stand_alone() {
    let dir = folder("alone");
    let strip = |cl: f64| json!({ "Yle": 0.5, "cl": cl, "c_cl": 1.0, "cd": 0.0, "cm_c4": -0.1 });
    let surface = |name: &str, area: f64, strips: Value| {
        json!({ "name": name, "area": area, "CL": 0.5, "CD": 0.0, "CY": 0.0, "Cl": 0.0, "Cm": 0.0,
                "Cn": 0.0, "CL_surface": 0.5, "strips": strips })
    };
    let a = json!({ "cases": [{
        "case": 1, "configuration": "A", "title": "cruise",
        "state": { "alpha": 1.0, "Mach": -0.000001 },
        "totals": { "CL": 0.123456, "e": "NaN" },
        "controls": [{ "name": "flap", "deflection": 5.0 }],
        "designs": [{ "name": "twist", "deflection": 1.0 }],
        "surfaces": [surface("Tail", 1.0, json!([strip(0.25)])), surface("Tail", 2.0, json!([]))],
    }]});
    let b = json!({ "cases": [{
        "case": 7, "configuration": "B", "title": "climb",
        "state": { "alpha": 2.5, "beta": 1.0, "Mach": 0.0 },
        "totals": { "CL": 0.123459, "e": 0.9 },
        "controls": [{ "name": "rudder", "deflection": -2.0 }],
        "designs": [],
        "surfaces": [surface("Tail", 1.5, json!([strip(0.5)])), surface("Tail", 1.75, json!([]))],
    }]});
    std::fs::write(dir.join("a.json"), a.to_string()).unwrap();
    std::fs::write(dir.join("b.json"), b.to_string()).unwrap();
    let head = |title: &str| format!("{title:<18}       first      second      change\n");
    let same = "  CL                   0.50000     0.50000
  CD                   0.00000     0.00000
  CY                   0.00000     0.00000
  Cl                   0.00000     0.00000
  Cm                   0.00000     0.00000
  Cn                   0.00000     0.00000
  CL_surface           0.50000     0.50000
";
    let want = [
        "first:  A, run case 1: cruise\nsecond: B, run case 7: climb\n\n",
        &head("State"),
        "  Mach                 0.00000     0.00000\n",
        "  alpha                1.00000     2.50000    -1.50000\n",
        "  beta                       -     1.00000\n\n",
        &head("Totals"),
        "  CL                   0.12346     0.12346\n",
        "  e                        NaN     0.90000\n\n",
        &head("Controls (deg)"),
        "  flap                 5.00000           -\n",
        "  rudder                     -    -2.00000\n\n",
        &head("Design variables"),
        "  twist                1.00000           -\n\n",
        &head("Tail"),
        "  area                 1.00000     1.50000    -0.50000\n",
        same,
        "\n",
        &head("Tail"),
        "  area                 2.00000     1.75000    +0.25000\n",
        same,
    ]
    .concat();
    assert_eq!(compared(&dir, &["a.json", "b.json"]), want);
    let strips = compared(&dir, &["a.json", "b.json", "--strips"]);
    assert!(
        strips.contains(
            "      1   0.50000   0.25000  -0.25000   1.00000             0.00000            -0.10000\n"
        ),
        "{strips}"
    );
}

#[test]
fn files_that_are_no_solve_are_refused() {
    let dir = folder("refused");
    solved(&dir, "vanilla", "1");
    let not = |name: &str| format!("{name} is not a `volar solve --json` file");
    std::fs::write(dir.join("empty.json"), "{\"cases\": []}").unwrap();
    std::fs::write(dir.join("list.json"), "[1, 2]").unwrap();
    std::fs::write(dir.join("other.json"), "{\"cases\": [{\"case\": 1}]}").unwrap();
    // Another command's cases.
    let hinge = volar(&dir, &["hinge", "vanilla.avl", "--json", "-q"]);
    assert!(hinge.status.success());
    std::fs::write(dir.join("hinge.json"), hinge.stdout).unwrap();
    for name in ["list.json", "other.json", "hinge.json"] {
        refused(&dir, &[name, "vanilla.json"], &not(name));
        refused(&dir, &["vanilla.json", name], &not(name));
    }
    refused(
        &dir,
        &["empty.json", "vanilla.json"],
        "empty.json holds no solved run case",
    );
    let out = volar(&dir, &["compare", "vanilla.avl", "vanilla.json"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("volar compare: vanilla.avl is not a JSON file: "),
        "{err}"
    );
    let out = volar(&dir, &["compare", "vanilla.json", "missing.json"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.starts_with("volar compare: can't read missing.json: "),
        "{err}"
    );
    for args in [
        &["vanilla.json"][..],
        &["vanilla.json", "vanilla.json", "--case", "0"],
    ] {
        let out = volar(&dir, &[&["compare"], args].concat());
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
}
