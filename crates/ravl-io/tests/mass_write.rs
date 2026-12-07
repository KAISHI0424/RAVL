//! `.mass` writer round trips (task T056): every AVL sample, and random files.

use proptest::prelude::*;
use ravl_io::mass::{MASS_COLUMNS, MassFile, MassItem, Quantity, parse_mass, read_mass_file};
use ravl_testdata::runs_dir;

/// Units, gravity, density and rows (values and labels; not line numbers),
/// compared bit for bit, except that both zeros count as zero.
fn assert_same_contents(a: &MassFile, b: &MassFile, what: &str) {
    let bits = |x: f64| if x == 0.0 { 0 } else { x.to_bits() };
    let quantities = |f: &MassFile| {
        [
            &f.length_unit,
            &f.mass_unit,
            &f.time_unit,
            &f.gravity,
            &f.density,
        ]
        .map(|q| (bits(q.value), q.unit.clone()))
    };
    assert_eq!(quantities(a), quantities(b), "{what}");
    assert_eq!(a.items.len(), b.items.len(), "{what}");
    for (i, (x, y)) in a.items.iter().zip(&b.items).enumerate() {
        assert_eq!(
            x.values().map(bits),
            y.values().map(bits),
            "{what} row {}",
            i + 1
        );
        assert_eq!(x.label, y.label, "{what} row {}", i + 1);
    }
}

#[test]
fn every_sample_mass_file_round_trips() {
    let mut paths: Vec<_> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mass"))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 10);
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let original = read_mass_file(&path).unwrap();
        let text = original.write().unwrap();
        let back = parse_mass(&text);
        assert!(back.warnings.is_empty(), "{name}: {:?}", back.warnings);
        assert_same_contents(&original, &back, &name);
        // Same totals, so AVL's summary is unchanged too.
        assert_eq!(back.properties(), original.properties(), "{name}");
        // Writing again gives the same text.
        assert_eq!(back.write().unwrap(), text, "{name}");
        // Every row fits in the 128 columns AVL reads.
        assert!(
            text.lines()
                .all(|l| l.split('!').next().unwrap().len() <= 128)
        );
    }
}

/// A value with 1 to 6 significant digits and a moderate exponent, like the
/// numbers people type, or (less often) any finite value at all.
fn value() -> impl Strategy<Value = f64> {
    use proptest::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
    prop_oneof![
        4 => (-999_999i64..=999_999, -8i32..=8).prop_map(|(m, e)| m as f64 * 10f64.powi(e)),
        1 => Just(0.0),
        1 => POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO,
    ]
}

fn quantity() -> impl Strategy<Value = Quantity> {
    (
        value(),
        prop_oneof![
            3 => "([A-Za-z/^*.0-9]{1,6}( [A-Za-z/^*.0-9=!#]{1,6})?)?",
            // T291: up to 40 characters of any width, about 32 bytes.
            1 => "([^\\s]([^\\r\\n]{0,38}[^\\s])?)?",
        ],
    )
        .prop_map(|(value, unit)| Quantity { value, unit })
}

fn item() -> impl Strategy<Value = MassItem> {
    (
        prop::array::uniform10(value()),
        prop::option::of("[A-Za-z0-9_./#!-]([A-Za-z0-9 _./#!-]{0,10}[A-Za-z0-9_./#!-])?"),
    )
        .prop_map(|(v, label)| MassItem {
            line: 0,
            label,
            mass: v[0],
            xyz: [v[1], v[2], v[3]],
            inertia: [v[4], v[5], v[6], v[7], v[8], v[9]],
        })
}

fn mass_file() -> impl Strategy<Value = MassFile> {
    (
        prop::array::uniform5(quantity()),
        prop::collection::vec(item(), 0..12),
    )
        .prop_map(|([l, m, t, g, rho], items)| MassFile {
            length_unit: l,
            mass_unit: m,
            time_unit: t,
            gravity: g,
            density: rho,
            items,
            warnings: Vec::new(),
            latin1: false,
            unit_partial_bytes: [0; 3],
        })
}

/// The shortest text of `x` that Rust reads back exactly.
fn shortest(x: f64) -> usize {
    if x == 0.0 {
        return 1;
    }
    format!("{x}").len().min(format!("{x:e}").len())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// Writing then reading gives the same file, and writing that again gives
    /// the same text. The only refusals are a unit name longer than AVL's 32
    /// bytes and a row too long for AVL.
    #[test]
    fn written_files_read_back_unchanged(f in mass_file()) {
        let lengths: Vec<usize> = f
            .items
            .iter()
            .map(|it| it.values().iter().map(|&v| shortest(v)).sum::<usize>() + MASS_COLUMNS - 1)
            .collect();
        let longest = lengths.iter().copied().max().unwrap_or(0);
        match f.write() {
            Ok(text) => {
                prop_assert!(longest <= 128);
                let back = parse_mass(&text);
                prop_assert!(back.warnings.is_empty(), "{:?}\n{}", back.warnings, text);
                assert_same_contents(&f, &back, &text);
                prop_assert_eq!(back.write().unwrap(), text);
            }
            Err(e) => {
                // The parameters are written first: the first unit name over
                // 32 bytes.
                let params = [
                    ("Lunit", &f.length_unit),
                    ("Munit", &f.mass_unit),
                    ("Tunit", &f.time_unit),
                    ("g", &f.gravity),
                    ("rho", &f.density),
                ];
                if let Some((name, q)) = params.iter().find(|(_, q)| q.unit.len() > 32) {
                    prop_assert_eq!(
                        e.message,
                        format!(
                            "the {name} unit name '{}' is {} bytes long, but AVL keeps only 32",
                            q.unit,
                            q.unit.len()
                        )
                    );
                    return Ok(());
                }
                // The first row that is too long, single-spaced.
                let (i, len) = lengths.iter().enumerate().find(|(_, l)| **l > 128).unwrap();
                prop_assert_eq!(
                    e.message,
                    format!(
                        "row {} (line 0): its numbers need {len} characters, but AVL reads only 128",
                        i + 1
                    )
                );
            }
        }
    }

    /// Writing never panics, whatever the values (NaN, infinity) and text.
    #[test]
    fn writing_any_file_does_not_panic(
        values in prop::array::uniform10(any::<f64>()),
        label in prop::option::of(".{0,12}"),
        unit in ".{0,8}",
    ) {
        let f = MassFile {
            mass_unit: Quantity { value: values[0], unit },
            items: vec![MassItem {
                line: 3,
                label,
                mass: values[0],
                xyz: [values[1], values[2], values[3]],
                inertia: [values[4], values[5], values[6], values[7], values[8], values[9]],
            }],
            ..MassFile::default()
        };
        if let Ok(text) = f.write() {
            let back = parse_mass(&text);
            // No warning: since T287 non-ASCII text counts bytes as AVL does.
            prop_assert!(back.warnings.is_empty(), "{:?}", back.warnings);
            assert_same_contents(&f, &back, &text);
        }
    }
}

/// Any finite value, most with all 17 significant digits (T655).
fn full_value() -> impl Strategy<Value = f64> {
    use proptest::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
    prop_oneof![
        6 => (-1e6..1e6f64),
        3 => POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO,
        1 => Just(-0.0),
    ]
}

/// Rows of full-precision numbers (often too long for one 128-column row
/// when all ten are given, so some files are refused) with labels up to
/// 150 characters, which run the line past AVL's 128 columns.
fn full_item() -> impl Strategy<Value = MassItem> {
    (
        prop::array::uniform10(full_value()),
        0usize..=10,
        prop::option::of("[A-Za-z0-9_./#!-]([A-Za-z0-9 _./#!-]{0,148}[A-Za-z0-9_./#!-])?"),
    )
        .prop_map(|(mut v, zeros, label)| {
            // Zero the last columns: short rows are the ones AVL reads.
            for x in v.iter_mut().skip(10 - zeros) {
                *x = 0.0;
            }
            MassItem {
                line: 0,
                label,
                mass: v[0],
                xyz: [v[1], v[2], v[3]],
                inertia: [v[4], v[5], v[6], v[7], v[8], v[9]],
            }
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// T655: every value written reads back bit for bit (zeros of either
    /// sign as zero, the writer's one documented change), with no warning
    /// at all from the reader, T651's skip warnings included; a row the
    /// writer refuses is exactly the first one whose numbers, single-spaced,
    /// need more than 128 columns.
    #[test]
    fn full_precision_rows_read_back_bit_for_bit(
        items in prop::collection::vec(full_item(), 1..8),
        g in full_value(),
    ) {
        let f = MassFile {
            gravity: Quantity { value: g, unit: String::new() },
            items,
            ..MassFile::default()
        };
        let lengths: Vec<usize> = f
            .items
            .iter()
            .map(|it| it.values().iter().map(|&v| shortest(v)).sum::<usize>() + MASS_COLUMNS - 1)
            .collect();
        match f.write() {
            Ok(text) => {
                prop_assert!(lengths.iter().all(|&l| l <= 128));
                let back = parse_mass(&text);
                prop_assert!(back.warnings.is_empty(), "{:?}\n{}", back.warnings, text);
                assert_same_contents(&f, &back, &text);
                for (a, b) in f.items.iter().zip(&back.items) {
                    for (x, y) in a.values().iter().zip(b.values()) {
                        prop_assert!(x.to_bits() == y.to_bits() || (*x == 0.0 && y.to_bits() == 0));
                    }
                }
                prop_assert_eq!(back.write().unwrap(), text);
            }
            Err(e) => {
                let (i, len) = lengths.iter().enumerate().find(|(_, l)| **l > 128).unwrap();
                prop_assert_eq!(
                    e.message,
                    format!(
                        "row {} (line 0): its numbers need {len} characters, but AVL reads only 128",
                        i + 1
                    )
                );
            }
        }
    }
}
