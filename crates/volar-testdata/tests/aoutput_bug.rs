//! T749: AVL 3.52 ships `aoutput_bug.f` next to `aoutput.f`. The porting
//! map marks every routine of `aoutput_bug.f` `skip`, because AVL's build
//! never compiles it. This test keeps that true: the Makefile builds
//! `aoutput.f` only, both files hold the same routines in the same order,
//! and the routines whose statements differ (comments and blanks left
//! out) are exactly the pinned list, so a new upstream difference shows.

use volar_testdata::workspace_root;

/// The routines whose statements differ between the two files.
const DIFFERING: [&str; 1] = ["DERMATS"];

fn read(path: &str) -> String {
    let bytes =
        std::fs::read(workspace_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    // AVL's sources are Latin-1.
    bytes
        .iter()
        .map(|&b| char::from(b))
        .collect::<String>()
        .replace("\r\n", "\n")
}

/// A fixed-form file as (routine, statements): comment and blank lines
/// left out, continuation lines joined, blanks dropped and letters upper
/// case (Fortran ignores blanks and case outside strings; AVL's strings
/// here hold no runs of blanks that matter to this comparison).
fn routines(src: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut stmts: Vec<String> = Vec::new();
    for line in src.lines() {
        let first = line.chars().next();
        if matches!(first, Some('C' | 'c' | '*' | '!')) || line.trim().is_empty() {
            continue;
        }
        let code: String = line.chars().take(72).collect();
        let cont = code.len() > 5 && !matches!(code.as_bytes()[5], b' ' | b'0');
        let body: String = code
            .chars()
            .skip(if cont { 6 } else { 0 })
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_uppercase();
        match stmts.last_mut() {
            Some(last) if cont => last.push_str(&body),
            _ => stmts.push(body),
        }
    }
    let mut name: Option<String> = None;
    let mut cur: Vec<String> = Vec::new();
    for s in stmts {
        let head = ["SUBROUTINE", "FUNCTION", "LOGICALFUNCTION", "REALFUNCTION"]
            .iter()
            .find_map(|k| s.strip_prefix(k));
        if let Some(rest) = head {
            let n: String = rest
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            name = Some(n);
            cur.clear();
        }
        cur.push(s.clone());
        if (s == "END" || s.starts_with("END!"))
            && let Some(n) = name.take()
        {
            out.push((n, std::mem::take(&mut cur)));
        }
    }
    out
}

#[test]
fn aoutput_bug_is_not_built_and_differs_only_where_pinned() {
    let make = read("reference/avl-3.52/bin/Makefile.gfortranDP");
    assert!(make.contains("aoutput.o"));
    assert!(
        !make.contains("aoutput_bug"),
        "the build compiles aoutput_bug.f"
    );
    let good = routines(&read("reference/avl-3.52/src/aoutput.f"));
    let bug = routines(&read("reference/avl-3.52/src/aoutput_bug.f"));
    let names = |r: &[(String, Vec<String>)]| r.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    assert_eq!(
        names(&good),
        names(&bug),
        "the same routines in the same order"
    );
    assert!(good.len() > 10, "{:?}", names(&good));
    let differing: Vec<&str> = good
        .iter()
        .zip(&bug)
        .filter(|(g, b)| g.1 != b.1)
        .map(|(g, _)| g.0.as_str())
        .collect();
    assert_eq!(differing, DIFFERING);
}

/// The comparison sees a one-statement change, and ignores comments.
#[test]
fn the_comparison_sees_a_changed_statement() {
    let src = "      SUBROUTINE A(X)\nC a comment\n      X = 1.0\n      END\n";
    let changed = src.replace("X = 1.0", "X = 2.0");
    let commented = src.replace("C a comment", "C another");
    let continued = src.replace("      X = 1.0\n", "      X =\n     &  1.0\n");
    assert_eq!(routines(src).len(), 1);
    assert_ne!(routines(src), routines(&changed));
    assert_eq!(routines(src), routines(&commented));
    assert_eq!(routines(src), routines(&continued));
}
