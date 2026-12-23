//! T378: `volar solve --surfaces --strips --elements --bodies` also print
//! AVL's FN, FS, FE and FB listings after the total forces, in that order.
//!
//! - testdes (AVL's default case): FT, FN, FS, FE and FB together equal
//!   AVL's five text listings byte for byte.
//! - vanilla and bd, whose first run cases need trim: solved at AVL's
//!   trimmed state (alpha, beta and every deflection set directly from
//!   AVL's full-precision MRF file, T381), each listing equals AVL's
//!   (`reference/outputs/<case>/text/{ft,fn,fs,fe,fb}-1.txt`) in every
//!   line but for the sign of a printed zero (AVL's rounding noise) and
//!   the C.P. of strips whose lift is noise in AVL's own solution.
//! - Each flag adds only its own listing, and the order is fixed.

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

const KINDS: [(&str, &str); 4] = [
    ("--surfaces", "fn"),
    ("--strips", "fs"),
    ("--elements", "fe"),
    ("--bodies", "fb"),
];

fn avl_text(name: &str, kind: &str) -> String {
    std::fs::read_to_string(outputs_dir().join(format!("{name}/text/{kind}-1.txt")))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn testdes_equals_avls_listings() {
    let mut args = vec!["solve", "testdes.avl"];
    args.extend(KINDS.iter().map(|k| k.0));
    let out = volar(&runs_dir(), &args);
    assert_eq!(out.status.code(), Some(0));
    let want: String = ["ft", "fn", "fs", "fe", "fb"]
        .iter()
        .map(|k| avl_text("testdes", k))
        .collect();
    assert_eq!(text(&out.stdout), want);
}

/// `line` with each printed negative zero written as a positive one (a
/// whole field only).
fn unsigned_zeros(line: &str) -> String {
    let mut out = line.to_string();
    for z in ["-0.0000000", "-0.000000", "-0.00000", "-0.0000", "-0.000"] {
        let mut parts = out.split(z);
        let mut s = parts.next().unwrap().to_string();
        for part in parts {
            if part.starts_with(|c: char| c.is_ascii_digit()) {
                s += z;
            } else {
                s += " ";
                s += &z[1..];
            }
            s += part;
        }
        out = s;
    }
    out
}

/// Strips whose lift is rounding noise in AVL's own solution (`|cl| <
/// 1e-12` in `mrf/fs-1.txt`, a strip on the plane of symmetry or a fin at
/// zero sideslip): their C.P. = 0.25 - cm_c/4 / cl is noise over noise,
/// so the strip listing leaves that last field out there, as
/// volar-aero's outstrp_text does.
fn noise_strips(name: &str) -> Vec<usize> {
    let mrf = std::fs::read_to_string(outputs_dir().join(format!("{name}/mrf/fs-1.txt"))).unwrap();
    mrf.lines()
        .filter(|l| l.len() == 4 + 14 * 23)
        .filter_map(|l| {
            let j: usize = l[..4].trim().parse().ok()?;
            let cl: f64 = l[4 + 8 * 23..4 + 9 * 23].trim().parse().ok()?;
            (cl.abs() < 1e-12).then_some(j)
        })
        .collect()
}

/// A strip line of AVL's text strip listing: its strip number.
fn strip_of(line: &str) -> Option<usize> {
    let head = line.get(..6)?;
    (line.len() == 6 + 13 * 9 + 9 && head.starts_with("  "))
        .then(|| head.trim().parse().ok())
        .flatten()
}

/// The overrides that put run case 1 of `name` at AVL's printed state.
fn avl_state(name: &str) -> Vec<String> {
    let ft = &reference_case(name).unwrap().forces[0];
    let mut args = vec![
        format!("--alpha={:e}", ft.scalar("Alpha").unwrap()),
        format!("--beta={:e}", ft.scalar("Beta").unwrap()),
    ];
    for (c, v) in &ft.controls {
        args.push(format!("--control={c}={v:e}"));
    }
    args
}

#[test]
fn trimmed_first_cases_at_avls_state() {
    let dir = runs_dir();
    let mut noisy = Vec::new();
    for name in ["vanilla", "bd"] {
        let noise = noise_strips(name);
        let file = format!("{name}.avl");
        let state = avl_state(name);
        let mut args: Vec<&str> = vec!["solve", &file];
        args.extend(state.iter().map(String::as_str));
        let ft_only = volar(&dir, &args);
        assert_eq!(ft_only.status.code(), Some(0), "{}", text(&ft_only.stderr));
        let mut whole = String::new();
        let mut expected_parts = vec![text(&ft_only.stdout)];
        for (flag, kind) in KINDS {
            let mut a = args.clone();
            a.push(flag);
            let out = volar(&dir, &a);
            assert_eq!(out.status.code(), Some(0), "{name} {flag}");
            let got = text(&out.stdout);
            // FT first, then this listing only.
            let own = got
                .strip_prefix(&expected_parts[0])
                .unwrap_or_else(|| panic!("{name} {flag}: FT first"));
            let want = avl_text(name, kind);
            let (g, w): (Vec<&str>, Vec<&str>) = (own.lines().collect(), want.lines().collect());
            assert_eq!(g.len(), w.len(), "{name} {flag}");
            for (i, (a, b)) in g.iter().zip(&w).enumerate() {
                let noisy_cp =
                    kind == "fs" && a != b && strip_of(b).is_some_and(|j| noise.contains(&j));
                if noisy_cp {
                    let cut = b.len() - 9;
                    assert_eq!(
                        unsigned_zeros(&a[..cut]),
                        unsigned_zeros(&b[..cut]),
                        "{name} {flag} line {}",
                        i + 1
                    );
                    noisy.push((name, i + 1));
                    continue;
                }
                assert_eq!(
                    unsigned_zeros(a),
                    unsigned_zeros(b),
                    "{name} {flag} line {}",
                    i + 1
                );
            }
            whole += own;
            expected_parts.push(own.to_string());
        }
        // FT against AVL's text too.
        let ft = text(&ft_only.stdout);
        let want = avl_text(name, "ft");
        assert_eq!(ft.lines().count(), want.lines().count(), "{name}");
        for (a, b) in ft.lines().zip(want.lines()) {
            assert_eq!(unsigned_zeros(a), unsigned_zeros(b), "{name} FT");
        }
        // All four flags, in any order: FT, FN, FS, FE, FB.
        let mut a = args.clone();
        a.extend(["--bodies", "--elements", "--strips", "--surfaces"]);
        let all = volar(&dir, &a);
        assert_eq!(
            text(&all.stdout),
            expected_parts[0].clone() + &whole,
            "{name}"
        );
    }
    // Only noise strips may differ, and only in their C.P.
    eprintln!("noisy C.P. lines: {noisy:?}");
    // How many differ depends on the math library's rounding: pinned with
    // glibc (AVL's reference outputs were made there), printed elsewhere.
    if volar_testdata::GLIBC_MATH {
        assert_eq!(noisy.len(), NOISY_CP, "{noisy:?}");
    }
}

/// Strip lines of vanilla and bd whose noise C.P. differs from AVL's (5 in
/// vanilla, 8 in bd; every other line matches).
const NOISY_CP: usize = 13;

#[test]
fn zero_sign_normalisation() {
    assert_eq!(unsigned_zeros("  a = -0.00000  b"), "  a =  0.00000  b");
    assert_eq!(unsigned_zeros("x -0.000012"), "x -0.000012");
    assert_eq!(unsigned_zeros("-0.0000000"), " 0.0000000");
}
