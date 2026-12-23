//! T177: misplaced and ignored lines of `.avl` files, against the reference
//! AVL itself.
//!
//! Each file in `tests/data/avl-quirks/misplaced/` puts keywords where AVL
//! has nothing to apply them to: before any surface or body
//! (`m1_nothing_active`), in a surface before its first section
//! (`m2_surface_no_section`), and in a body (`m3_body_active`). Together
//! they reach every `** Misplaced line` branch of `ainput.f`. The `.log`
//! next to each file is AVL's screen output for it, made in that folder with
//!
//! ```text
//! for f in m*.avl; do printf "LOAD $f\nQUIT\n" | xvfb-run -a reference/build/avl-3.52/bin/avl > ${f%.avl}.log; done
//! ```
//!
//! (with the path to the AVL binary adjusted). AVL prints a misplaced line as
//! `** Misplaced line N ...`, the line, and the reason; it then reads the
//! keyword's data lines as keywords, which it reports as `* Line N ignored`.

use volar_io::avl::parse_avl;
use volar_testdata::workspace_root;

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/misplaced")
}

/// What AVL reports while reading a file, in order.
#[derive(Debug, PartialEq)]
enum Event {
    /// A line VOLAR warns about, with the exact warning text VOLAR must give.
    Warning(usize, String),
    Surface(String),
    Body(String),
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

fn avl_events(log: &str) -> Vec<Event> {
    let lines: Vec<&str> = log.lines().collect();
    let mut events = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i].trim();
        if let Some(rest) = l.strip_prefix("** Misplaced line") {
            let n = rest
                .trim()
                .strip_suffix("...")
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let text = lines[i + 1].strip_prefix(' ').unwrap();
            let reason = lines[i + 2].trim().strip_prefix("** ").unwrap();
            events.push(Event::Warning(
                n,
                format!("misplaced line '{text}': {}", lower_first(reason)),
            ));
            i += 3;
            continue;
        }
        if let Some(rest) = l.strip_prefix("* Line") {
            let (n, _) = rest.split_once(" ignored: ").unwrap();
            // The text keeps its own blanks: take it from the untrimmed line.
            let text = lines[i].split_once(" ignored: ").unwrap().1;
            events.push(Event::Warning(
                n.trim().parse().unwrap(),
                format!("line ignored: {text}"),
            ));
        } else if let Some(name) = l.strip_prefix("Building surface:") {
            events.push(Event::Surface(name.trim().to_string()));
        } else if let Some(name) = l.strip_prefix("Building body:") {
            events.push(Event::Body(name.trim().to_string()));
        }
        i += 1;
    }
    events
}

/// VOLAR's misplaced and ignored lines, and its surfaces and bodies.
fn volar_events(src: &str) -> (Vec<Event>, Vec<Event>) {
    let f = parse_avl(src).unwrap();
    let warnings = f
        .warnings
        .iter()
        .filter(|w| w.message.starts_with("misplaced") || w.message.starts_with("line ignored"))
        .map(|w| Event::Warning(w.line, w.message.clone()))
        .collect();
    let parts = f
        .surfaces
        .iter()
        .map(|s| Event::Surface(s.name.trim().to_string()))
        .chain(
            f.bodies
                .iter()
                .map(|b| Event::Body(b.name.trim().to_string())),
        )
        .collect();
    (warnings, parts)
}

#[test]
fn misplaced_and_ignored_lines_match_avl() {
    let mut cases = 0;
    let mut misplaced = 0;
    for name in [
        "m1_nothing_active",
        "m2_surface_no_section",
        "m3_body_active",
    ] {
        let src = std::fs::read_to_string(dir().join(format!("{name}.avl"))).unwrap();
        let log = std::fs::read_to_string(dir().join(format!("{name}.log")))
            .unwrap()
            .replace("\r\n", "\n");
        let avl = avl_events(&log);
        let (avl_warnings, mut avl_parts): (Vec<Event>, Vec<Event>) = avl
            .into_iter()
            .partition(|e| matches!(e, Event::Warning(..)));
        let (ours, mut our_parts) = volar_events(&src);
        assert_eq!(ours, avl_warnings, "{name}");
        // AVL builds surfaces and bodies in file order; VOLAR keeps the two lists.
        let key = |e: &Event| matches!(e, Event::Body(_));
        avl_parts.sort_by_key(key);
        our_parts.sort_by_key(key);
        assert_eq!(our_parts, avl_parts, "{name}");
        misplaced += avl_warnings
            .iter()
            .filter(|e| matches!(e, Event::Warning(_, m) if m.starts_with("misplaced")))
            .count();
        cases += 1;
    }
    assert_eq!(cases, 3);
    // 20 + 8 + 13 misplaced keywords: all 20 before any surface, the 8 that
    // need a section or a body in m2 (CDCL is fine there), and the 13 that need
    // a surface or section in m3 (SCALE, TRANSLATE, ANGLE and AINC are fine).
    assert_eq!(misplaced, 41);
}

#[test]
fn every_misplaced_reason_in_ainput_is_covered() {
    // The reasons AVL 3.52 can print (ainput.f), each reached by some file.
    let src = std::fs::read_to_string(workspace_root().join("reference/avl-3.52/src/ainput.f"))
        .unwrap()
        .replace("\r\n", "\n");
    let reasons: std::collections::BTreeSet<String> = src
        .lines()
        .filter_map(|l| l.trim().strip_prefix("WRITE(*,*)"))
        .filter_map(|l| l.trim().strip_prefix("'** No active"))
        .map(|r| format!("No active{}", r.trim_end_matches('\'')))
        .collect();
    assert_eq!(reasons.len(), 16, "{reasons:?}");
    let logs: String = [
        "m1_nothing_active",
        "m2_surface_no_section",
        "m3_body_active",
    ]
    .iter()
    .map(|n| std::fs::read_to_string(dir().join(format!("{n}.log"))).unwrap())
    .collect();
    for r in &reasons {
        assert!(logs.contains(&format!("** {r}")), "not covered: {r}");
    }
}
