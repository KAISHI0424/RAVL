//! T2575: `volar airfoil DIGITS`.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_geom::input::load_avl_bytes;
use volar_geom::naca_airfoil::Naca;
use volar_geom::naca_shape::TrailingEdge;
use volar_io::coords::{AVL_MAX_POINTS, read_coordinates};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("volar-airfoil-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The points read back as AVL's READBL reads them are the section's, to the
/// 7 decimals written, for every option.
#[test]
fn the_file_reads_back() {
    let dir = scratch("read");
    for d in ["0012", "2412", "23012", "23112", "44018"] {
        for (points, closed) in [(None, false), (Some("2"), false), (Some("150"), true)] {
            let mut args = vec!["airfoil", d];
            args.extend(points.iter().flat_map(|n| ["--points", n]));
            args.extend(closed.then_some("--closed-te"));
            let r = volar(&dir, &args);
            assert_eq!((r.status.code(), text(&r.stderr)), (Some(0), String::new()));
            let out = text(&r.stdout);
            assert_eq!(out.lines().next(), Some(format!("NACA {d}").as_str()));
            assert!(!out.contains("-0.0000000"), "{out}");
            let n = points.map_or(100, |n| n.parse().unwrap());
            let read = read_coordinates(&out).unwrap();
            assert!(read.points.len() <= AVL_MAX_POINTS);
            let te = if closed {
                TrailingEdge::Closed
            } else {
                TrailingEdge::Open
            };
            let want = Naca::parse(d).unwrap().coordinates(n, te);
            assert_eq!(read.points.len(), want.len(), "{d}");
            for (a, b) in read.points.iter().zip(&want) {
                let near = |i: usize| (a[i] - b[i]).abs() <= 0.500_001e-7;
                assert!(near(0) && near(1), "{d}: {a:?} {b:?}");
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The wing docs/cli-recipes.md speaks of: 23012 through AFILE, and through
/// a NACA line, whose warning names this command.
#[test]
fn a_wing_with_a_23012() {
    let dir = scratch("wing");
    let r = volar(&dir, &["airfoil", "23012", "-o", "naca23012.dat"]);
    assert_eq!(r.status.code(), Some(0));
    assert_eq!(
        text(&r.stderr),
        "volar airfoil: wrote naca23012.dat: NACA 23012, 199 points\n"
    );
    assert!(r.stdout.is_empty());
    let wing = |airfoil: &str| {
        let section = |y: i32| format!("SECTION\n0 {y} 0 1 0\n{airfoil}\n");
        format!(
            "wing\n0.0\n0 0 0.0\n6. 1. 6.\n0.25 0. 0.\nSURFACE\nWing\n8 1.0 20 1.0\nYDUPLICATE\n0\n{}{}",
            section(0),
            section(3)
        )
    };
    let lift = |airfoil: &str| {
        std::fs::write(dir.join("w.avl"), wing(airfoil)).unwrap();
        let r = volar(&dir, &["solve", "w.avl"]);
        let out = text(&r.stdout);
        let at = out.find("CLtot =").unwrap() + 7;
        let cl: f64 = out[at..]
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        (cl, text(&r.stderr))
    };
    let (cl, err) = lift("AFILE\nnaca23012.dat");
    assert!((cl - 0.0842).abs() < 0.0005, "{cl}");
    assert!(!err.contains("warning"), "{err}");
    // AVL 3.52 itself gives 1.47567 for this file.
    let (cl, err) = lift("NACA\n23012");
    assert_eq!(cl, 1.47567);
    let warning = "w.avl:12: warning: surface 'Wing' section 1: NACA 23012 is not a 4-digit \
                   section; AVL 3.52 reads it as 23 % camber at 0 % of the chord and 12 % \
                   thickness, and VOLAR does the same (`volar airfoil 23012` writes the real \
                   section for an AFILE line)\n";
    assert!(err.starts_with(warning), "{err}");
    // The solid closes, with either trailing edge.
    std::fs::write(dir.join("w.avl"), wing("AFILE\nnaca23012.dat")).unwrap();
    for closed in [&[][..], &["--closed-te"]] {
        let args = [
            &["airfoil", "23012", "--force", "-o", "naca23012.dat"],
            closed,
        ]
        .concat();
        assert_eq!(volar(&dir, &args).status.code(), Some(0));
        let r = volar(&dir, &["stl", "w.avl", "-o", "w.stl"]);
        assert!(!text(&r.stderr).contains("skipped"), "{}", text(&r.stderr));
        assert_eq!(r.status.code(), Some(0));
    }
    let bytes = std::fs::read(dir.join("w.avl")).unwrap();
    assert_eq!(load_avl_bytes(&bytes, &dir).unwrap().warnings, []);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn refusals() {
    let dir = scratch("bad");
    let run = |args: &[&str]| {
        let r = volar(&dir, args);
        assert!(r.stdout.is_empty());
        (r.status.code(), text(&r.stderr))
    };
    let (code, err) = run(&["airfoil", "4012"]);
    let why =
        "volar airfoil: NACA 4012: a camber (the first digit) needs its position (the second)\n";
    assert_eq!((code, err.as_str()), (Some(1), why));
    std::fs::write(dir.join("a.dat"), "mine\n").unwrap();
    let (code, err) = run(&["airfoil", "2412", "-o", "a.dat"]);
    let why = "volar airfoil: a.dat exists; add --force to replace it\n";
    assert_eq!((code, err.as_str()), (Some(1), why));
    assert_eq!(std::fs::read(dir.join("a.dat")).unwrap(), b"mine\n");
    let (code, err) = run(&["airfoil", "2412", "-o", "none/a.dat"]);
    assert_eq!(code, Some(1));
    assert!(
        err.starts_with("volar airfoil: can't write none/a.dat: "),
        "{err}"
    );
    for bad in ["1", "151", "x"] {
        let (code, err) = run(&["airfoil", "2412", "--points", bad]);
        assert_eq!(code, Some(2));
        let why = format!("error: invalid value '{bad}' for '--points <N>': ");
        assert!(err.starts_with(&why), "{err}");
    }
    assert_eq!(run(&["airfoil", "2412", "--force"]).0, Some(2));
    assert_eq!(run(&["airfoil"]).0, Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T2580: `--thickness`.
#[test]
fn thickness_between_the_numbered_sections() {
    let dir = scratch("thick");
    let run = |args: &[&str]| {
        let r = volar(&dir, args);
        (r.status.code(), text(&r.stdout), text(&r.stderr))
    };
    let own = run(&["airfoil", "2412"]);
    assert_eq!(run(&["airfoil", "2412", "--thickness", "12"]), own);
    let (code, out, err) = run(&["airfoil", "2412", "--thickness", "11.5"]);
    assert_eq!((code, err.as_str()), (Some(0), ""));
    let s = Naca::parse("2412").unwrap().with_thickness(11.5).unwrap();
    assert_eq!(out, s.file_text(100, TrailingEdge::Open));
    assert_eq!(out.lines().next(), Some("NACA 2412 at 11.5 % thickness"));
    let read = read_coordinates(&out).unwrap();
    // The thickest point is at 30 % of the chord.
    let at = |side: &[[f64; 2]]| {
        let w = side
            .windows(2)
            .find(|w| (w[0][0] - 0.3) * (w[1][0] - 0.3) <= 0.0)
            .unwrap();
        w[0][1] + (w[1][1] - w[0][1]) * (0.3 - w[0][0]) / (w[1][0] - w[0][0])
    };
    let thick = at(&read.points[..100]) - at(&read.points[99..]);
    assert!((thick - 0.115).abs() < 1e-4, "{thick}");
    for (bad, code) in [
        ("0", 1),
        ("-3", 1),
        ("41", 1),
        ("nan", 2),
        ("inf", 2),
        ("x", 2),
    ] {
        let r = run(&["airfoil", "2412", "--thickness", bad]);
        assert_eq!((r.0, r.1.as_str()), (Some(code), ""), "{bad}");
        if code == 1 {
            let why = format!(
                "volar airfoil: NACA 2412: a thickness of {bad} %: it is above 0 and at most 40 (% of the chord)\n"
            );
            assert_eq!(r.2, why);
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
