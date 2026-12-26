//! T2969: `volar_math::Portable`.
//!
//! - Each function is the one its name says: within 2 units in the last
//!   place of `f64`'s own over many arguments, on every system.
//! - The bits of every function at the arguments in `bits.txt` are those of
//!   the file, which holds the `libm` crate's: without glibc `Portable`
//!   itself is checked, so Windows, both kinds of Mac and musl agree with one
//!   another; with glibc the crate is, so that a new version of it that
//!   rounds another way is seen on Linux too, and `Portable` is `f64`'s own
//!   bit for bit, `hypot` aside, which is the crate's everywhere.
//! - `psin_cos` is `psin` and `pcos` bit for bit.
//!
//! `VOLAR_UPDATE_SNAPSHOTS=1` writes `bits.txt` again.

use std::fmt::Write as _;
use std::path::PathBuf;

use proptest::prelude::*;
use volar_math::Portable;

const GLIBC: bool = cfg!(all(target_os = "linux", target_env = "gnu"));

type One = fn(f64) -> f64;
type Two = fn(f64, f64) -> f64;

/// The functions of one argument: the name, `Portable`'s, `f64`'s own, the
/// `libm` crate's, and the arguments' range.
const ONE: [(&str, One, One, One, [f64; 2]); 11] = [
    ("sin", Portable::psin, f64::sin, libm::sin, [-40.0, 40.0]),
    ("cos", Portable::pcos, f64::cos, libm::cos, [-40.0, 40.0]),
    ("tan", Portable::ptan, f64::tan, libm::tan, [-1.5, 1.5]),
    ("acos", Portable::pacos, f64::acos, libm::acos, [-1.0, 1.0]),
    (
        "atan",
        Portable::patan,
        f64::atan,
        libm::atan,
        [-50.0, 50.0],
    ),
    ("exp", Portable::pexp, f64::exp, libm::exp, [-30.0, 30.0]),
    ("ln", Portable::pln, f64::ln, libm::log, [1e-9, 1e9]),
    ("log2", Portable::plog2, f64::log2, libm::log2, [1e-9, 1e9]),
    (
        "log10",
        Portable::plog10,
        f64::log10,
        libm::log10,
        [1e-9, 1e9],
    ),
    ("cbrt", Portable::pcbrt, f64::cbrt, libm::cbrt, [-1e6, 1e6]),
    // The two halves of psin_cos under the names of the functions they are.
    (
        "sin",
        |x| x.psin_cos().0,
        f64::sin,
        |x| libm::sincos(x).0,
        [-40.0, 40.0],
    ),
];

const TWO: [(&str, Two, Two, Two, [f64; 4]); 3] = [
    (
        "atan2",
        Portable::patan2,
        f64::atan2,
        libm::atan2,
        [-9.0, 9.0, -9.0, 9.0],
    ),
    (
        "hypot",
        Portable::phypot,
        f64::hypot,
        libm::hypot,
        [-9.0, 9.0, -9.0, 9.0],
    ),
    (
        "powf",
        Portable::ppowf,
        f64::powf,
        libm::pow,
        [1e-3, 1e3, -9.0, 9.0],
    ),
];

/// `n` arguments across `range`, spread unevenly and the same on every system.
fn arguments(range: [f64; 2], n: usize, seed: u64) -> Vec<f64> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            // Knuth's 64-bit linear congruential generator.
            s = s
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let u = (s >> 11) as f64 / (1u64 << 53) as f64;
            range[0] + (range[1] - range[0]) * u
        })
        .collect()
}

/// How many units in the last place of `want` lie between the two.
fn units(got: f64, want: f64) -> f64 {
    (got - want).abs() / (want.abs() * f64::EPSILON).max(f64::MIN_POSITIVE)
}

#[test]
fn each_function_is_the_one_its_name_says() {
    for (name, ours, own, _, range) in ONE {
        for x in arguments(range, 20_000, 1) {
            let (got, want) = (ours(x), own(x));
            // Next to a zero of sin, cos and tan the last place is the argument's.
            let near_zero = want.abs() < 1e-3 && (got - want).abs() < 1e-18;
            assert!(
                near_zero || units(got, want) <= 2.0,
                "{name}({x:e}): {got:e} vs {want:e}"
            );
        }
    }
    for (name, ours, own, _, r) in TWO {
        let (x, y) = (
            arguments([r[0], r[1]], 20_000, 2),
            arguments([r[2], r[3]], 20_000, 3),
        );
        for (x, y) in x.into_iter().zip(y) {
            let (got, want) = (ours(x, y), own(x, y));
            assert!(
                units(got, want) <= 2.0,
                "{name}({x:e}, {y:e}): {got:e} vs {want:e}"
            );
        }
    }
}

#[test]
fn special_values() {
    let (zero, inf) = (0.0f64, f64::INFINITY);
    assert_eq!(zero.psin_cos(), (0.0, 1.0));
    assert!((-zero).psin().is_sign_negative());
    assert_eq!(
        [zero.pexp(), 1f64.pln(), 8f64.plog2(), 1000f64.plog10()],
        [1.0, 0.0, 3.0, 3.0]
    );
    assert_eq!([zero.pln(), (-inf).pexp(), inf.pexp()], [-inf, 0.0, inf]);
    assert_eq!(
        [3f64.phypot(4.0), 2f64.ppowf(10.0), 27f64.pcbrt()],
        [5.0, 1024.0, 3.0]
    );
    assert_eq!(zero.patan2(-1.0), std::f64::consts::PI);
    assert_eq!((-zero).patan2(-1.0), -std::f64::consts::PI);
    for x in [inf.psin(), (-1f64).pln(), 1.5f64.pacos(), f64::NAN.pexp()] {
        assert!(x.is_nan());
    }
}

/// Each function's value at its arguments, as text: the name, the arguments'
/// bits and the value's.
fn bits(one: impl Fn(usize) -> One, two: impl Fn(usize) -> Two) -> String {
    let mut out = String::new();
    for (k, (name, .., range)) in ONE.iter().enumerate() {
        for x in arguments(*range, 200, 10 + k as u64) {
            let _ = writeln!(
                out,
                "{name} {:016x} {:016x}",
                x.to_bits(),
                one(k)(x).to_bits()
            );
        }
    }
    for (k, (name, .., r)) in TWO.iter().enumerate() {
        let x = arguments([r[0], r[1]], 200, 30 + k as u64);
        let y = arguments([r[2], r[3]], 200, 40 + k as u64);
        for (x, y) in x.into_iter().zip(y) {
            let v = two(k)(x, y).to_bits();
            let _ = writeln!(
                out,
                "{name} {:016x} {:016x} {v:016x}",
                x.to_bits(),
                y.to_bits()
            );
        }
    }
    out
}

#[test]
fn the_same_bits_on_every_system() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/bits.txt");
    let library = bits(|k| ONE[k].3, |k| TWO[k].3);
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &library).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(want.lines().count(), 200 * (ONE.len() + TWO.len()));
    let ours = bits(|k| ONE[k].1, |k| TWO[k].1);
    let differs = |got: &str| {
        got.lines()
            .zip(want.lines())
            .find(|(g, w)| g != w)
            .map(|(g, w)| format!("{g} vs {w}"))
    };
    assert_eq!(differs(&library), None, "the libm crate");
    if GLIBC {
        // `hypot` is the crate's there too: glibc's own versions differ.
        let own = |k: usize| {
            if TWO[k].0 == "hypot" {
                TWO[k].3
            } else {
                TWO[k].2
            }
        };
        assert!(ours == bits(|k| ONE[k].2, own), "not f64's own");
    } else {
        assert_eq!(differs(&ours), None);
    }
}

proptest! {
    #[test]
    fn sine_and_cosine_together_are_those_apart(x in -1e4f64..1e4) {
        let (s, c) = x.psin_cos();
        prop_assert_eq!([s.to_bits(), c.to_bits()], [x.psin().to_bits(), x.pcos().to_bits()]);
    }
}
