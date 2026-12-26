//! T3088: what the JSON holds for a short period of two real roots, one or
//! both exactly zero (T3086), and the sentences on it in docs/cli-json.md
//! and docs/sweep.md.

use serde_json::{Value, json};
use volar_cli::modes_json::{Hq, modes_json};
use volar_dyn::eigen::{Complex, Eigenvalue, Mode};
use volar_dyn::hq::{AircraftClass, Category, Level};
use volar_dyn::names::mode_infos;
use volar_dyn::sysmat::{NSYS, je};

/// A real mode of the angle of attack with the eigenvalue `re`.
fn short(re: f64) -> Mode {
    let mut vector = [Complex { re: 0.0, im: 0.0 }; NSYS];
    vector[je::W].re = 1.0;
    let value = Eigenvalue { re, im: 0.0 };
    Mode { value, vector }
}

/// The modes JSON of the roots, with the levels' keys.
fn json_of(roots: [f64; 2]) -> Vec<Value> {
    let modes = roots.map(short);
    let infos = mode_infos(&modes, 50.0);
    let hq = Hq {
        levels: (Category::A, AircraftClass::IIL),
        n_alpha: 8.0,
    };
    let mut all = modes_json(&modes, 50.0);
    let all = all.as_array_mut().unwrap();
    for (m, info) in all.iter_mut().zip(&infos) {
        hq.add_json(m, info, &infos);
    }
    let (cap, level) = hq.short_period(&infos);
    // `volar sweep`'s columns come from the same two numbers.
    if roots.contains(&0.0) {
        assert_eq!((cap, level), (0.0, Level::Worse), "{roots:?}");
    }
    all.clone()
}

#[test]
fn what_a_root_at_zero_gives() {
    for (roots, frequency, damping, cap, level) in [
        ([-2.0, -8.0], json!(4.0), json!(1.25), json!(2.0), "one"),
        (
            [0.0, -1.0],
            json!(0.0),
            json!("Infinity"),
            json!(0.0),
            "worse",
        ),
        (
            [-1.0, 0.0],
            json!(0.0),
            json!("Infinity"),
            json!(0.0),
            "worse",
        ),
        ([0.0, 0.0], json!(0.0), json!("NaN"), json!(0.0), "worse"),
        (
            [-8.0, 0.5],
            json!("NaN"),
            json!("NaN"),
            json!("NaN"),
            "worse",
        ),
    ] {
        for m in json_of(roots) {
            assert_eq!(m["name"], "short_period", "{roots:?}");
            assert_eq!(m["pair_frequency"], frequency, "{roots:?}");
            assert_eq!(m["pair_damping_ratio"], damping, "{roots:?}");
            assert_eq!(m["cap"], cap, "{roots:?}");
            assert_eq!(m["pair_level"], level, "{roots:?}");
        }
    }
}

/// T3090: a mode that slows down to a stand keeps its name in the JSON.
#[test]
fn a_mode_keeps_its_name_down_to_zero() {
    for (angle, rate, ratio, name) in [
        (je::PS, je::R, 0.1, "spiral"),
        (je::PH, je::P, 1.0, "roll"),
        (je::TH, je::Q, 0.0, "short_period"),
    ] {
        for re in [-1.0, -1e-30, -1e-300, 0.0, 1e-300, 1.0] {
            let mut m = short(re);
            m.vector[je::W].re = 1e-3;
            m.vector[je::PH].re = ratio;
            m.vector[angle].re = 1.0;
            m.vector[rate].re = re;
            let v = modes_json(&[m], 50.0);
            assert_eq!(v[0]["name"], name, "at {re}: {v}");
        }
    }
}

/// T3098: a mode at exactly zero has no damping ratio (0/0): `"NaN"` in the
/// JSON, `-` in the table, and docs/cli-json.md says so.
#[test]
fn a_neutral_spiral_has_no_damping_ratio() {
    let mut m = short(0.0);
    m.vector[je::W].re = 0.0;
    m.vector[je::PH].re = 0.1;
    m.vector[je::PS].re = 1.0;
    let v = modes_json(&[m.clone()], 50.0);
    assert_eq!(v[0]["name"], "spiral");
    assert_eq!(v[0]["natural_frequency"], json!(0.0));
    assert_eq!(v[0]["damping_ratio"], json!("NaN"));
    for key in ["period", "time_to_half", "time_to_double"] {
        assert_eq!(v[0][key], Value::Null, "{key}");
    }
    let infos = mode_infos(&[m.clone()], 50.0);
    let text = volar_dyn::listing::mode_summary(1, "neutral", &[m], &infos);
    assert_eq!(
        text,
        " Run case 1: neutral
   mode                 real        imag  freq rad/s   damping    period s    t half s  t double s
   spiral           0.0000e0    0.0000e0    0.0000e0         -           -           -           -
"
    );
    let page = volar_testdata::doc_text("docs/cli-json.md");
    let words = page.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(words.contains(
        "a mode at exactly zero, such as a neutral spiral, has the frequency 0 and the \
         `damping_ratio` `\"NaN\"`, which is 0/0; the table and the panel say `-`"
    ));
}

#[test]
fn the_pages_say_it() {
    let words = |page: &str| {
        let text = volar_testdata::doc_text(page);
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let json = words("docs/cli-json.md");
    assert!(json.contains(
        "`\"NaN\"` when one of them grows (T3088: with a root at zero the frequency is 0 and the \
         damping ratio `\"Infinity\"`, or `\"NaN\"` when both are zero)"
    ));
    let sweep = words("docs/sweep.md");
    assert!(sweep.contains(
        "`cap` is `NaN` and the level 4 when one of the two grows, and 0 and 4 when one is zero)"
    ));
}
