//! T202: `parse_avl_bytes_with` calls its shape hook on each shape AVL
//! samples with GETCAM, when its line comes: every `AIRFOIL`, every `AFILE`
//! AVL uses (not one it replaces with its zero-camber default), and every
//! `BFILE` AVL uses (not one that drops the body). Its warnings join the
//! file's, and its error stops the parse at that line.

use volar_io::Warning;
use volar_io::avl::{ShapeKind, ShapePoints, parse_avl_bytes_with};
use volar_io::lexer::LexError;
use volar_testdata::workspace_root;

const HEAD: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";

type Seen = Vec<(ShapeKind, usize, usize, Option<[f64; 2]>)>;

fn run(src: &str, fail_at: Option<usize>) -> (Result<volar_io::avl::AvlFile, LexError>, Seen) {
    let dir = workspace_root().join("tests/data/avl-quirks/shape-warn");
    let mut seen = Vec::new();
    let r = parse_avl_bytes_with(
        format!("{HEAD}{src}").as_bytes(),
        &dir,
        |_| Ok(()),
        |s: &ShapePoints<'_>| {
            seen.push((s.kind, s.line, s.points.len(), s.x_range));
            if Some(s.line) == fail_at {
                return Err(LexError {
                    line: s.line,
                    column: 1,
                    message: "stop".into(),
                });
            }
            Ok(vec![Warning {
                line: s.line,
                message: format!("shape {}", s.points.len()),
            }])
        },
    );
    (r, seen)
}

const SURF: &str = "SURFACE\nW\n4 1 4 1\nSECTION\n0 0 0 1 0\n";

#[test]
fn called_on_every_shape_avl_samples_in_line_order() {
    let src = format!(
        "{SURF}AIRFOIL 0.1 0.9\n1 0\n0 0\n1 0.1\nAFILE\ngood.dat\nSECTION\n0 1 0 1 0\n\
         AFILE\nmissing.dat\nNACA\n2412\nBODY\nB\n10 1\nBFILE\npod.dat\n"
    );
    let (r, seen) = run(&src, None);
    let f = r.unwrap();
    // Lines: AIRFOIL 11; AFILE good.dat 16; missing.dat 20 (zero camber, no
    // call); NACA none; BFILE pod.dat 27.
    assert_eq!(
        seen,
        vec![
            (ShapeKind::Airfoil, 11, 3, Some([0.1, 0.9])),
            (ShapeKind::Airfoil, 16, 15, None),
            (ShapeKind::Body, 27, 7, None),
        ]
    );
    let shape: Vec<(usize, &str)> = f
        .warnings
        .iter()
        .filter(|w| w.message.starts_with("shape"))
        .map(|w| (w.line, w.message.as_str()))
        .collect();
    assert_eq!(
        shape,
        vec![(11, "shape 3"), (16, "shape 15"), (27, "shape 7")]
    );
    // The zero-camber fallback is still a warning of its own, in order.
    let lines: Vec<usize> = f.warnings.iter().map(|w| w.line).collect();
    assert_eq!(lines, vec![11, 16, 20, 27]);
}

#[test]
fn not_called_for_a_body_avl_drops() {
    let (r, seen) = run(
        "BODY\nB\n10 1\nBFILE\nmissing.dat\nBODY\nC\n10 1\nBFILE\nline3.dat\n",
        None,
    );
    let f = r.unwrap();
    assert_eq!(seen, vec![(ShapeKind::Body, 15, 3, None)]);
    assert_eq!(f.bodies.len(), 1);
    assert_eq!(f.bodies[0].name, "C");
}

#[test]
fn its_error_stops_at_that_line_before_later_errors() {
    // The second AIRFOIL fails in the hook; the bad line after it is never
    // reached, as AVL never reaches it.
    let src =
        format!("{SURF}AIRFOIL\n1 0\n0 0\nSECTION\n0 1 0 1 0\nAIRFOIL\n1 0\n0 0\nSECTION\nx\n");
    let (r, seen) = run(&src, Some(16));
    assert_eq!(r.unwrap_err().line, 16);
    assert_eq!(seen.len(), 2);
    // Without the stop, the bad SECTION line is the error.
    let (r, _) = run(&src, None);
    assert_eq!(r.unwrap_err().line, 20);
}

#[test]
fn the_other_parsers_never_call_it() {
    // parse_avl_bytes_in_checking is parse_avl_bytes_with and a hook that
    // does nothing: no shape warnings.
    let dir = workspace_root().join("tests/data/avl-quirks/shape-warn");
    let bytes = std::fs::read(dir.join("s18_mixed.avl")).unwrap();
    let f = volar_io::avl::parse_avl_bytes_in_checking(&bytes, &dir, |_| Ok(())).unwrap();
    assert!(f.warnings.is_empty(), "{:?}", f.warnings);
}
