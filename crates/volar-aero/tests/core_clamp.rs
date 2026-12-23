//! T783: the `O` menu's clamps on typed core sizes, against AVL. A
//! recorded vanilla session (`tests/data/coreclamp/vanilla-o.keys` and
//! `.log`, plain AVL 3.52) types 26 `CC`, `CW` and `CS` items (out of
//! range, NaN of each sign, infinities, ordinary values) and AVL lists
//! the three core sizes after each. `volar_aero::clamp_core` gives every
//! listed value to the printed digits.

use proptest::prelude::*;
use volar_aero::{CoreItem, clamp_core};
use volar_testdata::workspace_root;

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join(format!("tests/data/coreclamp/{name}")))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The typed items, in order: (item, value as typed).
fn typed() -> Vec<(CoreItem, String)> {
    let keys = read("vanilla-o.keys");
    let lines: Vec<&str> = keys.lines().collect();
    assert_eq!(&lines[..2], ["oper", "o"]);
    assert_eq!(&lines[lines.len() - 3..], ["", "", "quit"]);
    lines[2..lines.len() - 3]
        .iter()
        .map(|l| {
            let (item, value) = l.split_once(' ').unwrap();
            let item = match item {
                "cc" => CoreItem::Chord,
                "cw" => CoreItem::Width,
                "cs" => CoreItem::Source,
                _ => panic!("{l}"),
            };
            (item, value.to_string())
        })
        .collect()
}

/// AVL's three core-size lines after each listing of the menu.
fn listed() -> Vec<[String; 3]> {
    let log = read("vanilla-o.log");
    let lines: Vec<&str> = log.lines().collect();
    let labels = [
        "    CC core vortex radius/chord ratio:",
        "    CW core radius/stripwidth ratio:",
        "    CS source-doublet core/radius ratio:",
    ];
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with(labels[0]) {
            out.push(std::array::from_fn(|k| {
                let v = lines[i + k].strip_prefix(labels[k]).unwrap();
                v.trim().to_string()
            }));
        }
    }
    out
}

/// AVL's `F12.5` (after the label's colon) of a stored value.
fn printed(v: f64) -> String {
    assert!(v.is_finite(), "AVL never stores {v}");
    format!("{v:.5}")
}

#[test]
fn the_recorded_session_types_every_kind_of_value() {
    let typed = typed();
    assert_eq!(typed.len(), 26);
    let values: Vec<&str> = typed.iter().map(|(_, v)| v.as_str()).collect();
    for v in ["nan", "-nan", "inf", "-inf", "9", "-7", "20", "-1", "0"] {
        assert!(values.contains(&v), "{v}");
    }
    // One listing on entry, one after each item; no item asked again.
    assert_eq!(listed().len(), 27);
    assert!(!read("vanilla-o.log").contains("Enter core"));
}

/// Every listed value, from vanilla's defaults (no `CORE` line: 0, 2, 1)
/// through each typed item.
#[test]
fn clamp_core_gives_every_listed_value() {
    let typed = typed();
    let listed = listed();
    let mut sizes = [0.0, 2.0, 1.0];
    assert_eq!(listed[0], sizes.map(printed));
    let mut nan_rows = 0;
    for (k, ((item, text), avl)) in typed.iter().zip(&listed[1..]).enumerate() {
        let value: f64 = text.parse().unwrap();
        nan_rows += usize::from(value.is_nan());
        let slot = match item {
            CoreItem::Chord => 0,
            CoreItem::Width => 1,
            CoreItem::Source => 2,
        };
        sizes[slot] = clamp_core(*item, value);
        assert_eq!(&sizes.map(printed), avl, "item {} ({text})", k + 1);
    }
    assert_eq!(nan_rows, 6);
}

/// What the recorded NaNs show, spelled out: the upper limit, and for
/// `CS` the NaN's sign. Rust's own `clamp` would keep the NaN.
#[test]
fn a_nan_takes_the_upper_limit() {
    let neg_nan = -f64::NAN;
    assert!(neg_nan.is_nan() && neg_nan.is_sign_negative());
    assert_eq!(clamp_core(CoreItem::Chord, f64::NAN), 5.0);
    assert_eq!(clamp_core(CoreItem::Chord, neg_nan), 5.0);
    assert_eq!(clamp_core(CoreItem::Width, f64::NAN), 10.0);
    assert_eq!(clamp_core(CoreItem::Width, neg_nan), 10.0);
    assert_eq!(clamp_core(CoreItem::Source, f64::NAN), 5.0);
    assert_eq!(clamp_core(CoreItem::Source, neg_nan), -5.0);
    assert!(f64::NAN.clamp(0.0, 5.0).is_nan());
}

/// The limits, the infinities and values just inside and outside.
#[test]
fn the_limits_hold_at_their_edges() {
    let cases = [
        (CoreItem::Chord, -1e-300, 0.0_f64),
        (CoreItem::Chord, 0.0, 0.0),
        (CoreItem::Chord, 5.0, 5.0),
        (CoreItem::Chord, 5.000_000_000_000_001, 5.0),
        (
            CoreItem::Chord,
            4.999_999_999_999_999,
            4.999_999_999_999_999,
        ),
        (CoreItem::Chord, f64::INFINITY, 5.0),
        (CoreItem::Chord, f64::NEG_INFINITY, 0.0),
        (CoreItem::Width, 10.0, 10.0),
        (CoreItem::Width, 10.000_000_000_000_002, 10.0),
        (CoreItem::Width, -f64::MIN_POSITIVE, 0.0),
        (CoreItem::Width, f64::INFINITY, 10.0),
        (CoreItem::Width, f64::NEG_INFINITY, 0.0),
        (CoreItem::Source, 5.0, 5.0),
        (CoreItem::Source, -5.0, -5.0),
        (CoreItem::Source, 5.5, 5.0),
        (CoreItem::Source, -5.5, -5.0),
        (CoreItem::Source, 1e-300, 1e-300),
        (CoreItem::Source, -1e-300, -1e-300),
        (CoreItem::Source, f64::INFINITY, 5.0),
        (CoreItem::Source, f64::NEG_INFINITY, -5.0),
    ];
    for (item, value, want) in cases {
        assert_eq!(
            clamp_core(item, value).to_bits(),
            want.to_bits(),
            "{item:?} {value:e}"
        );
    }
    // A negative zero keeps its sign for CS (SIGN), as typed.
    assert!(clamp_core(CoreItem::Source, -0.0).is_sign_negative());
    assert!(clamp_core(CoreItem::Source, 0.0).is_sign_positive());
}

fn any_value() -> impl Strategy<Value = f64> {
    prop_oneof![
        -20.0..20.0_f64,
        any::<f64>(),
        Just(f64::NAN),
        Just(-f64::NAN),
        Just(f64::INFINITY),
        Just(f64::NEG_INFINITY),
    ]
}

fn any_item() -> impl Strategy<Value = CoreItem> {
    prop_oneof![
        Just(CoreItem::Chord),
        Just(CoreItem::Width),
        Just(CoreItem::Source)
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    /// The stored value is always finite and in range, a value in range is
    /// kept bit for bit, and clamping again changes nothing.
    #[test]
    fn the_result_is_in_range_and_idempotent(item in any_item(), value in any_value()) {
        let c = clamp_core(item, value);
        let (lo, hi) = match item {
            CoreItem::Chord => (0.0, 5.0),
            CoreItem::Width => (0.0, 10.0),
            CoreItem::Source => (-5.0, 5.0),
        };
        prop_assert!(c.is_finite());
        prop_assert!((lo..=hi).contains(&c), "{c}");
        prop_assert_eq!(clamp_core(item, c).to_bits(), c.to_bits());
        if (lo..=hi).contains(&value) && value != 0.0 {
            prop_assert_eq!(c.to_bits(), value.to_bits());
        }
        if item == CoreItem::Source {
            prop_assert_eq!(c.is_sign_negative(), value.is_sign_negative());
        }
    }
}
