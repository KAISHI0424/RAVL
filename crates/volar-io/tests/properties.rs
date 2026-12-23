//! Property tests for the line tokenizer and Fortran number formatting
//! (task T052). Each property runs 1,000 random cases.

use proptest::prelude::*;
use volar_io::fortran_fmt::fortran_g;
use volar_io::lexer::{Line, keyword, significant_lines};
use volar_io::userio::{GETFLT_COLUMNS, ReadError, read_reals};

/// Every finite `f64`: normal, subnormal and zero, of either sign.
fn finite() -> impl Strategy<Value = f64> {
    use proptest::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
    POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO
}

/// A finite value whose magnitude is 0 or in 1e-90..1e90, the range where
/// `Gw.d` prints a two-digit exponent that a Fortran reader takes back.
fn moderate() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(0.0),
        Just(-0.0),
        (-90.0f64..90.0, any::<bool>()).prop_map(|(e, neg)| {
            let v = 10f64.powf(e);
            if neg { -v } else { v }
        }),
        // Values next to a rounding boundary of 4 significant digits.
        (1u32..10_000, -20i32..20, any::<bool>()).prop_map(|(m, e, neg)| {
            let v = (f64::from(m) - 0.5) * 10f64.powi(e);
            if neg { -v } else { v }
        }),
    ]
}

/// A separator after a number: a run of blanks, or a comma right after the
/// number with optional blanks after it.
///
/// These are the forms where AVL's `GETFLT` and VOLAR agree. AVL counts a
/// comma after a blank or another comma, a tab-joined field and a `/` in its
/// own way; task T134 ports that exactly.
fn separator() -> impl Strategy<Value = String> {
    prop_oneof![" {1,3}", ", {0,2}"]
}

/// The ways Rust and Fortran write a number: plain, `{:?}`, `e`, `E`, `d`, `D`.
fn spellings(x: f64) -> Vec<String> {
    let e = format!("{x:e}");
    vec![
        format!("{x}"),
        format!("{x:?}"),
        e.clone(),
        format!("{x:E}"),
        e.replace('e', "d"),
        e.replace('e', "D"),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// A number printed by Rust in any spelling reads back to the same bits.
    #[test]
    fn printed_numbers_read_back_exactly(x in finite()) {
        for s in spellings(x) {
            let y = read_reals(&s, 1).unwrap()[0].value;
            prop_assert_eq!(y.map(f64::to_bits), Some(x.to_bits()), "text {:?}", s);
        }
    }

    /// A field with any character outside digits, `.+-eEdD` is not a number
    /// (`*` is left out: `1*5` is a repeat count, and `,` `/` and blanks are
    /// separators).
    #[test]
    fn fields_with_other_characters_are_rejected(
        x in finite(),
        bad in "[a-cf-zA-CF-Z_@#$%^&()=:;?]",
        at in any::<prop::sample::Index>(),
    ) {
        let s = format!("{x:e}");
        let k = at.index(s.len() + 1);
        let field = format!("{}{}{}", &s[..k], bad, &s[k..]);
        prop_assert_eq!(
            read_reals(&field, 1),
            Err(ReadError::NotANumber { column: 1, text: field.clone() }),
            "field {:?}", field
        );
    }

    /// A list of numbers with blank or comma separators reads back exactly
    /// with a list-directed `READ` of that many items, whatever follows them.
    #[test]
    fn number_lists_read_back_exactly(
        xs in prop::collection::vec(finite(), 0..20),
        seps in prop::collection::vec(separator(), 20),
        lead in " {0,3}",
        tail in prop_oneof![
            Just(String::new()),
            Just("  ".to_string()),
            Just(" ! 1 2 3".to_string()),
            Just(" x".to_string()),
            Just(",".to_string()),
            Just(", ! 4".to_string()),
            Just("/".to_string()),
            Just(" / 9".to_string()),
        ],
    ) {
        let mut text = lead;
        for (i, x) in xs.iter().enumerate() {
            if i > 0 {
                text.push_str(&seps[i]);
            }
            text.push_str(&format!("{x:e}"));
        }
        text.push_str(&tail);
        let got = read_reals(&text, xs.len()).unwrap();
        prop_assert_eq!(
            got.iter().map(|f| f.value.map(f64::to_bits)).collect::<Vec<_>>(),
            xs.iter().map(|v| Some(v.to_bits())).collect::<Vec<_>>(),
            "text {:?}", text
        );
    }

    /// A word in a list is reported at its own 1-based column with its text.
    /// (Words starting with `d`, `e`, `i` or `n` are left out: `inf` and
    /// `nan` are numbers to gfortran.)
    #[test]
    fn a_bad_field_is_reported_at_its_column(
        xs in prop::collection::vec(finite(), 0..10),
        bad in "[a-cf-hj-mo-zA-CF-HJ-MO-Z][a-z]{0,5}",
        k in any::<prop::sample::Index>(),
    ) {
        let k = k.index(xs.len() + 1);
        let mut fields: Vec<String> = xs.iter().map(|x| format!("{x:?}")).collect();
        fields.insert(k, bad.clone());
        let text = fields.join(" ");
        let offset: usize = fields[..k].iter().map(|f| f.chars().count() + 1).sum();
        let err = read_reals(&text, xs.len() + 1).unwrap_err();
        prop_assert_eq!(err, ReadError::NotANumber { column: 1 + offset, text: bad });
    }

    /// `GETFLT` reads at most `max` fields: text after them does not matter,
    /// and a bad field before them is an error at its column.
    #[test]
    fn getflt_stops_after_max_fields(
        xs in prop::collection::vec(finite(), 0..12),
        max in 0usize..14,
    ) {
        let mut text: String = xs.iter().map(|x| format!("{x:?} ")).collect();
        text.push_str("junk");
        let line = Line { number: 5, text: &text, full: &text, column: 3 };
        let got = line.getflt(max);
        if text.len() > GETFLT_COLUMNS {
            // AVL's GETFLT reads only the first 128 characters (T134): the
            // rest of the line does not matter.
            let short = Line { number: 5, text: &text[..GETFLT_COLUMNS], full: &text[..GETFLT_COLUMNS], column: 3 };
            prop_assert_eq!(got, short.getflt(max));
        } else if max <= xs.len() {
            let got = got.unwrap();
            prop_assert_eq!(
                got.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                xs[..max].iter().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
        } else {
            let err = got.unwrap_err();
            prop_assert_eq!(err.column, 3 + text.len() - 4);
            prop_assert_eq!(err.message, "expected a number, found 'junk'");
        }
    }

    /// The same with short numbers, so every line fits in GETFLT's 128 columns.
    #[test]
    fn getflt_stops_after_max_fields_short_lines(
        xs in prop::collection::vec(-9999i32..9999, 0..12),
        max in 0usize..14,
    ) {
        let mut text: String = xs.iter().map(|x| format!("{x} ")).collect();
        text.push_str("junk");
        prop_assert!(text.len() <= GETFLT_COLUMNS);
        let line = Line { number: 5, text: &text, full: &text, column: 3 };
        let got = line.getflt(max);
        if max <= xs.len() {
            prop_assert_eq!(
                got.unwrap(),
                xs[..max].iter().map(|&x| f64::from(x)).collect::<Vec<_>>()
            );
        } else {
            let err = got.unwrap_err();
            prop_assert_eq!(err.column, 3 + text.len() - 4);
            prop_assert_eq!(err.message, "expected a number, found 'junk'");
        }
    }

    /// `significant_lines` keeps exactly the lines AVL reads, with the right
    /// numbers, columns and text.
    #[test]
    fn significant_lines_match_avl_rules(
        lines in prop::collection::vec(
            prop_oneof![
                // Blank lines.
                "[ ]{0,4}".prop_map(|s| (s, None)),
                // Lines of blanks and tabs: a tab is not a blank to RDLINE, so
                // AVL returns the line with its outer blanks stripped.
                ("[ ]{0,2}", "\t[ \t]{0,2}").prop_map(|(lead, rest)| {
                    let raw = format!("{lead}{rest}");
                    let text = rest.trim_end_matches(' ').to_string();
                    (raw, Some((text, lead.len() + 1)))
                }),
                // Comment lines: '#' or '!' in column 1.
                "[#!][ -~]{0,10}".prop_map(|s| (s, None)),
                // Text lines: leading blanks, a word, an optional inline comment.
                ("[ ]{0,4}", "[A-Za-z0-9.,][A-Za-z0-9 .,+-]{0,12}", prop::option::of("[ -~]{0,8}"), "[ ]{0,3}")
                    .prop_map(|(lead, body, comment, trail)| {
                        let mut raw = format!("{lead}{body}");
                        // Blanks before an inline '!' stay (NLINE = KEXL-1);
                        // trailing blanks of a line without one go.
                        let text = if let Some(c) = &comment {
                            raw.push('!');
                            raw.push_str(c);
                            body.clone()
                        } else {
                            raw.push_str(&trail);
                            body.trim_end_matches(' ').to_string()
                        };
                        let col = lead.len() + 1;
                        (raw, Some((text, col)))
                    }),
            ],
            0..15,
        ),
    ) {
        let src = lines.iter().map(|(raw, _)| raw.as_str()).collect::<Vec<_>>().join("\n");
        let got: Vec<(usize, String, usize)> = significant_lines(&src)
            .map(|l| (l.number, l.text.to_string(), l.column))
            .collect();
        let want: Vec<(usize, String, usize)> = lines
            .iter()
            .enumerate()
            .filter_map(|(i, (_, exp))| exp.clone().map(|(text, col)| (i + 1, text, col)))
            .collect();
        prop_assert_eq!(got, want, "source {:?}", src);
    }

    /// Keywords ignore case and everything after the fourth character.
    #[test]
    fn keywords_use_four_characters_any_case(word in "[A-Za-z]{0,10}", tail in "[ -~]{0,6}") {
        let k = keyword(&word);
        prop_assert_eq!(k.chars().count(), 4);
        prop_assert_eq!(&k, &keyword(&word.to_ascii_lowercase()));
        prop_assert_eq!(&k, &keyword(&word.to_ascii_uppercase()));
        if word.len() >= 4 {
            prop_assert_eq!(&k, &keyword(&format!("{}{tail}", &word[..4])));
            prop_assert_eq!(k, word[..4].to_ascii_uppercase());
        } else {
            prop_assert_eq!(k, format!("{:<4}", word.to_ascii_uppercase()));
        }
    }

    /// `G12.4` text is 12 characters wide and reads back as the value rounded
    /// to 4 significant digits, with its sign.
    #[test]
    fn g12_4_reads_back_to_four_digits(x in moderate()) {
        check_g(x, 12, 4)?;
    }

    /// The same for any `Gw.d` wide enough for the `E` form (`w >= d + 7`).
    #[test]
    fn gw_d_reads_back_to_d_digits(x in moderate(), d in 1usize..=10, extra in 0usize..=5) {
        check_g(x, d + 7 + extra, d)?;
    }
}

fn check_g(x: f64, w: usize, d: usize) -> Result<(), TestCaseError> {
    let text = fortran_g(x, w, d);
    prop_assert_eq!(text.len(), w, "{:?}", text);
    prop_assert!(!text.contains('*'), "{:?}", text);
    let y = read_reals(&text, 1).unwrap()[0].value;
    let rounded: f64 = format!("{:.*e}", d - 1, x).parse().unwrap();
    prop_assert_eq!(
        y.map(f64::to_bits),
        Some(rounded.to_bits()),
        "x = {:e}, G{}.{} = {:?}",
        x,
        w,
        d,
        text
    );
    Ok(())
}
