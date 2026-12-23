//! T758: `volar solve --trace` prints EXEC's iteration listing (FORMAT 1902
//! and 1905: the header naming the variables, then one line per Newton
//! step) before the totals of a run case that needs trim.
//!
//! - Run case 1 of every sample whose first case needs trim: AVL's session
//!   starts there from the same zeroed state, so the listing equals the
//!   first one in AVL's log (`reference/outputs/<name>/avl.log`): the same
//!   header and number of steps, and every printed step byte for byte
//!   with glibc (one unit of the last digit apart elsewhere), except steps
//!   that are round-off on both sides (below 1e-9), as in volar-aero's
//!   trim_loop test.
//! - The totals that follow are `volar solve`'s without `--trace`.
//! - A direct case prints no listing; `--trace` with `--json` exits 2.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{GLIBC_MATH, outputs_dir, runs_dir};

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

/// A printed step below this on both sides is round-off.
const NOISE: f64 = 1e-9;

/// Whether two `E11.3` numbers are at most one unit of the last printed
/// digit apart.
fn last_digit_apart(a: &str, b: &str) -> bool {
    let unit = |t: &str| {
        let e: i32 = t.trim().rsplit('E').next().unwrap().parse().unwrap();
        10f64.powi(e - 3)
    };
    let (x, y): (f64, f64) = (a.trim().parse().unwrap(), b.trim().parse().unwrap());
    (x - y).abs() <= 1.000_001 * unit(a).max(unit(b))
}

/// The first iteration listing in AVL's log of `name`: header and steps.
fn avl_listing(name: &str) -> Vec<String> {
    let log = std::fs::read(outputs_dir().join(format!("{name}/avl.log"))).unwrap();
    let log = String::from_utf8_lossy(&log).replace("\r\n", "\n");
    let mut lines = log.lines().skip_while(|l| !l.starts_with(" iter d(alpha)"));
    let mut out = vec![lines.next().unwrap().to_string()];
    out.extend(
        lines
            .take_while(|l| l.len() > 4 && l[..4].trim().parse::<usize>().is_ok())
            .map(str::to_string),
    );
    out
}

#[test]
fn first_trimmed_cases_print_avls_listing() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|f| f.strip_suffix(".run").map(str::to_string))
        .filter(|n| dir.join(format!("{n}.avl")).is_file())
        .filter(|n| outputs_dir().join(n).join("avl.log").is_file())
        .collect();
    names.sort();
    let (mut samples, mut steps, mut numbers, mut noise, mut off_by_one) = (0, 0, 0, 0, 0);
    for name in &names {
        let file = format!("{name}.avl");
        let plain = volar(&dir, &["solve", &file]);
        let traced = volar(&dir, &["solve", &file, "--trace"]);
        assert_eq!(traced.status.code(), Some(0), "{name}");
        let (plain, traced) = (text(&plain.stdout), text(&traced.stdout));
        let listing = traced
            .strip_suffix(&plain)
            .unwrap_or_else(|| panic!("{name}: the totals follow the listing unchanged"));
        if listing.is_empty() {
            // A direct first case: no Newton steps.
            continue;
        }
        let ours: Vec<&str> = listing.lines().collect();
        let avl = avl_listing(name);
        assert_eq!(ours[0], avl[0], "{name}: header");
        assert_eq!(ours.len(), avl.len(), "{name}: steps");
        for (o, l) in ours[1..].iter().zip(&avl[1..]) {
            assert_eq!(o.len(), l.len(), "{name}: {o} vs {l}");
            assert_eq!(&o[..4], &l[..4], "{name}");
            for (a, b) in o.as_bytes()[4..]
                .chunks(11)
                .zip(l.as_bytes()[4..].chunks(11))
            {
                let (a, b) = (
                    std::str::from_utf8(a).unwrap(),
                    std::str::from_utf8(b).unwrap(),
                );
                let (x, y): (f64, f64) = (a.trim().parse().unwrap(), b.trim().parse().unwrap());
                numbers += 1;
                if x.abs() < NOISE && y.abs() < NOISE {
                    noise += 1;
                } else if GLIBC_MATH {
                    assert_eq!(a, b, "{name}: step {o} vs {l}");
                } else if a != b {
                    assert!(last_digit_apart(a, b), "{name}: step {o} vs {l}");
                    off_by_one += 1;
                }
            }
        }
        samples += 1;
        steps += ours.len() - 1;
    }
    eprintln!(
        "{samples} samples, {steps} steps, {numbers} printed ({noise} round-off, {off_by_one} one digit apart off glibc)"
    );
    assert_eq!((samples, steps, numbers), (12, 38, 308));
}

#[test]
fn direct_cases_and_json() {
    let dir = runs_dir();
    for file in ["circle.avl", "testdes.avl"] {
        let plain = volar(&dir, &["solve", file]);
        let traced = volar(&dir, &["solve", file, "--trace"]);
        assert_eq!(traced.status.code(), Some(0), "{file}");
        assert_eq!(traced.stdout, plain.stdout, "{file}");
    }
    let out = volar(&dir, &["solve", "plane.avl", "--trace", "--json"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("the argument '--trace' cannot be used with '--json'"));
}
