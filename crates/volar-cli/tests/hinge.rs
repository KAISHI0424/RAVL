//! T380: `volar hinge FILE.avl [--case N]` prints AVL's control hinge-moment
//! table (the HM listing) of one run case.
//!
//! - testdes (AVL's default case, no controls): AVL's empty table, byte
//!   for byte.
//! - vanilla, plane, bd, b737 and supra, whose first run cases need trim,
//!   solved at AVL's state (alpha, beta and every deflection from AVL's
//!   full-precision `ft-1.txt` MRF file, set with the T381 overrides):
//!   AVL's `text/hm-1.txt` byte for byte, except control lines where AVL
//!   printed rounding noise (a hinge moment below 1e-10 of the sample's
//!   largest, or a deflection below 1e-10 degrees that is not an exact
//!   zero), which keep the name and the layout; the same rule as
//!   volar-aero's hinge_table test.
//! - b737's case 1 trimmed by VOLAR itself (T759): AVL's table but for
//!   the noise lines. A case that doesn't exist, `--case 0`, an unknown
//!   control: exit 1 or 2.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{outputs_dir, reference_case, runs_dir};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn avl_text(name: &str) -> String {
    std::fs::read_to_string(outputs_dir().join(format!("{name}/text/hm-1.txt")))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn testdes_prints_avls_empty_table() {
    let out = volar(&runs_dir(), &["hinge", "testdes.avl"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(&out.stdout), avl_text("testdes"));
    assert_eq!(text(&out.stderr), "");
    // Six lines of frame and the closing rule: no control line.
    assert_eq!(text(&out.stdout).lines().count(), 7);
}

/// Control lines equal to AVL's byte for byte, and lines where AVL
/// printed noise (with glibc).
const LINES: (usize, usize) = (9, 9);

#[test]
fn samples_at_avls_state() {
    let dir = runs_dir();
    let (mut exact, mut noisy) = (0, 0);
    for name in ["vanilla", "plane", "bd", "b737", "supra"] {
        let ft = &reference_case(name).unwrap().forces[0];
        let mut state = vec![
            format!("--alpha={:e}", ft.scalar("Alpha").unwrap()),
            format!("--beta={:e}", ft.scalar("Beta").unwrap()),
        ];
        for (c, v) in &ft.controls {
            state.push(format!("--control={c}={v:e}"));
        }
        let file = format!("{name}.avl");
        let mut args = vec!["hinge", file.as_str()];
        args.extend(state.iter().map(String::as_str));
        let out = volar(&dir, &args);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        let got = text(&out.stdout);
        let want = avl_text(name);
        let (g, w): (Vec<&str>, Vec<&str>) = (got.lines().collect(), want.lines().collect());
        assert_eq!(g.len(), w.len(), "{name}");
        assert_eq!(g.len(), 7 + ft.controls.len(), "{name}");
        // AVL's printed hinge moments, for the noise rule.
        let chinge: Vec<f64> = w[6..6 + ft.controls.len()]
            .iter()
            .map(|l| l[17..].split_whitespace().next().unwrap().parse().unwrap())
            .collect();
        let peak = chinge.iter().fold(0.0f64, |m, c| m.max(c.abs()));
        for (k, (a, b)) in g.iter().zip(&w).enumerate() {
            let control = k.checked_sub(6).filter(|c| *c < ft.controls.len());
            let noise = control.is_some_and(|c| {
                let d = ft.controls[c].1;
                chinge[c].abs() < 1e-10 * peak || (d != 0.0 && d.abs() < 1e-10)
            });
            if noise {
                assert_eq!(a.len(), b.len(), "{name} line {}", k + 1);
                assert_eq!(a[..17], b[..17], "{name} line {}", k + 1);
                noisy += 1;
            } else {
                assert_eq!(a, b, "{name} line {}", k + 1);
                exact += usize::from(control.is_some());
            }
        }
    }
    eprintln!("{exact} control lines byte for byte, {noisy} with noise");
    assert_eq!(exact + noisy, LINES.0 + LINES.1);
    if volar_testdata::GLIBC_MATH {
        assert_eq!((exact, noisy), LINES);
    }
}

#[test]
fn trimmed_and_refused_cases() {
    let dir = runs_dir();
    // T759: b737's case 1, trimmed by VOLAR itself: AVL's table, except
    // the aileron and rudder lines, where AVL printed rounding noise
    // (1e-18 in symmetric flight), which keep their name and layout.
    let out = volar(&dir, &["hinge", "b737.avl"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let got = text(&out.stdout);
    let want = avl_text("b737");
    assert_eq!(got.lines().count(), want.lines().count());
    for (a, b) in got.lines().zip(want.lines()) {
        if b.starts_with(" aileron ") || b.starts_with(" rudder ") {
            assert_eq!((a.len(), &a[..17]), (b.len(), &b[..17]));
        } else {
            assert_eq!(a, b);
        }
    }
    let out = volar(&dir, &["hinge", "testdes.avl", "--case", "2"]);
    assert_eq!(out.status.code(), Some(1));
    let out = volar(&dir, &["hinge", "testdes.avl", "--case", "0"]);
    assert_eq!(out.status.code(), Some(2));
    // An unknown control is named.
    let out = volar(&dir, &["hinge", "testdes.avl", "--control", "flap=1"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "volar hinge: --control flap=1: testdes.avl has no control named \"flap\" (it has none)\n"
    );
}
