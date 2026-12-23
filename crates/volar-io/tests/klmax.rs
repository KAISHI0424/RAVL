//! T211: the warning for a body over AVL's 101-node limit (`KLMAX` in
//! MAKEBODY), on the `Nbody Bspace` line, in line order with the others.

use proptest::prelude::*;
use volar_io::avl::{BODY_NODE_LIMIT, Warning, makebody_overflow_message, parse_avl};

const HEAD: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";

fn warnings(src: &str) -> Vec<Warning> {
    parse_avl(&format!("{HEAD}{src}")).unwrap().warnings
}

fn klmax(line: usize, n: i32) -> Warning {
    Warning::new(
        line,
        format!(
            "Nbody {n} is over AVL's limit of 101 nodes; AVL 3.52 prints \
             \"* MAKEBODY: Array overflow.  Increase KLMAX to{n:>12}\" and, like VOLAR, uses 101"
        ),
    )
}

#[test]
fn message_is_avls_list_directed_line() {
    assert_eq!(BODY_NODE_LIMIT, 101);
    assert_eq!(
        makebody_overflow_message(150),
        "* MAKEBODY: Array overflow.  Increase KLMAX to         150"
    );
    assert_eq!(
        makebody_overflow_message(2_147_483_647),
        "* MAKEBODY: Array overflow.  Increase KLMAX to  2147483647"
    );
}

#[test]
fn only_over_the_limit() {
    for n in [-5, 0, 1, 50, 100, 101] {
        assert_eq!(warnings(&format!("BODY\nB\n{n} 1\n")), vec![], "{n}");
    }
    for n in [102, 150, 1000, 2_147_483_647] {
        assert_eq!(
            warnings(&format!("BODY\nB\n{n} 1\n")),
            vec![klmax(8, n)],
            "{n}"
        );
    }
}

#[test]
fn once_per_body_images_included_in_line_order() {
    // The image body (YDUPLICATE) gets no second warning; a warning on a
    // later line inside the body block comes after it, one before it first.
    let src = "FOO\nBODY\nPod\n150 1\nYDUPLICATE\n1.0\nBAR\n\
               SURFACE\nW\n4 1\nSECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\n\
               BODY\nTail\n  300   0.5\nBODY\nOk\n101 1\n";
    let w = warnings(src);
    assert_eq!(
        w,
        vec![
            Warning::new(6, "line ignored: FOO"),
            klmax(9, 150),
            Warning::new(12, "line ignored: BAR"),
            klmax(22, 300),
        ]
    );
}

#[test]
fn a_dropped_body_gets_none() {
    let read = |name: &str| match name {
        "pod.dat" => Ok("Pod\n4 0\n2 0.3\n0 0\n2 -0.3\n4 0\n".to_string()),
        _ => Err("no such file".to_string()),
    };
    let src =
        format!("{HEAD}BODY\nGone\n150 1\nBFILE\nmissing.dat\nBODY\nKept\n160 1\nBFILE\npod.dat\n");
    let f = volar_io::avl::parse_avl_reading(&src, read).unwrap();
    assert_eq!(f.bodies.len(), 1);
    assert_eq!(f.warnings.len(), 2, "{:?}", f.warnings);
    assert_eq!(f.warnings[0].line, 10);
    assert_eq!(f.warnings[1], klmax(13, 160));
}

proptest! {
    /// One warning exactly for each body over the limit, on its Nbody line,
    /// and the warnings stay in line order. Since T250 the bodies' nodes
    /// (each cut to 101) also add up against AVL's 500 (`NLMAX`): past it,
    /// the file is refused at the body that passes it, on the line that
    /// closes that body (the next BODY line, or the last line).
    #[test]
    fn one_per_body_over_the_limit(ns in proptest::collection::vec(-10i32..400, 0..8)) {
        let mut src = String::new();
        let mut want = Vec::new();
        let (mut total, mut stop) = (0, None);
        for (i, n) in ns.iter().enumerate() {
            src += &format!("BODY\nB{i}\n{n} 1.0\n");
            if *n > 101 {
                want.push(klmax(5 + 3 * i + 3, *n));
            }
            let nvb = (*n).min(101);
            if stop.is_none() && total + nvb > 500 {
                let closing = if i + 1 < ns.len() { 5 + 3 * (i + 1) + 1 } else { 5 + 3 * ns.len() };
                stop = Some((i, total + nvb, closing));
            }
            total += nvb.max(0);
        }
        match stop {
            None => {
                let w = warnings(&src);
                prop_assert!(w.windows(2).all(|p| p[0].line <= p[1].line));
                prop_assert_eq!(w, want);
            }
            Some((i, n, closing)) => {
                let e = parse_avl(&format!("{HEAD}{src}")).unwrap_err();
                prop_assert_eq!(e.line, closing);
                let head = format!("body 'B{i}' would bring AVL's body nodes to {n}, over");
                prop_assert!(e.message.starts_with(&head), "{}", e.message);
            }
        }
    }
}
