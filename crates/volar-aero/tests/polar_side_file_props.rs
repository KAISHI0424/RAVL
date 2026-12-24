//! T1127: the side file round trip as a property: random span polars
//! (1-3 surfaces of 2-5 sections (AVL needs 2), up to 3 tables in first-use order,
//! random sets) written with `write_side_file` and `write_polar_csv` and
//! read back with `read_side_file` equal the input bit for bit.

use proptest::prelude::*;
use volar_aero::polar::{SpanPolars, read_side_file, write_side_file};
use volar_io::avl::{AvlFile, parse_avl};
use volar_io::polar::{PolarSet, write_polar_csv};

/// An `.avl` file with surfaces `S0`, `S1`, ... of the given section
/// counts.
fn avl(counts: &[usize]) -> AvlFile {
    let mut text = String::from("Props\n0.0\n0 0 0.0\n6.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n");
    for (s, &n) in counts.iter().enumerate() {
        text += &format!("SURFACE\nS{s}\n4 1.0 8 1.0\n");
        for k in 0..n {
            text += &format!("SECTION\n{} {} {} 1 0\n", 0.1 * k as f64, k, s);
        }
    }
    parse_avl(&text).unwrap()
}

/// Relabels raw table picks so that tables are numbered in the order the
/// sections first use them (as the reader builds them); returns the
/// number of tables used.
fn first_use(raw: &[Vec<Option<usize>>]) -> (Vec<Vec<Option<usize>>>, usize) {
    let mut order: Vec<usize> = Vec::new();
    let sections = raw
        .iter()
        .map(|s| {
            s.iter()
                .map(|p| {
                    p.map(|t| match order.iter().position(|&o| o == t) {
                        Some(i) => i,
                        None => {
                            order.push(t);
                            order.len() - 1
                        }
                    })
                })
                .collect()
        })
        .collect();
    (sections, order.len())
}

fn set(k: usize, rows: &[(f64, f64, f64, f64)], mach: f64, re: f64) -> PolarSet {
    // Strictly increasing alphas: a running sum of positive steps.
    let mut alpha = Vec::new();
    let mut a = -10.0;
    for r in rows {
        a += r.0;
        alpha.push(a);
    }
    PolarSet {
        reynolds: re * (k + 1) as f64,
        mach,
        alpha,
        cl: rows.iter().map(|r| r.1).collect(),
        cd: rows.iter().map(|r| r.2).collect(),
        cm: rows.iter().map(|r| r.3).collect(),
    }
}

fn bits(p: &SpanPolars) -> Vec<u64> {
    p.tables
        .iter()
        .flatten()
        .flat_map(|s| {
            [s.reynolds, s.mach]
                .into_iter()
                .chain(
                    s.alpha
                        .iter()
                        .chain(&s.cl)
                        .chain(&s.cd)
                        .chain(&s.cm)
                        .copied(),
                )
                .map(f64::to_bits)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn round_trip(counts: &[usize], polars: &SpanPolars, tag: &str) {
    let file = avl(counts);
    let dir = std::env::temp_dir().join(format!(
        "volar-side-props-{}-{tag}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let names: Vec<String> = (0..polars.tables.len())
        .map(|t| format!("t{t}.csv"))
        .collect();
    for (n, table) in names.iter().zip(&polars.tables) {
        std::fs::write(dir.join(n), write_polar_csv(table)).unwrap();
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let text = write_side_file(polars, &file, &refs).unwrap();
    let back = read_side_file(&text, &file, &dir).unwrap();
    assert_eq!(&back, polars);
    assert_eq!(bits(&back), bits(polars));
}

fn rows() -> impl Strategy<Value = Vec<(f64, f64, f64, f64)>> {
    prop::collection::vec(
        (0.001f64..5.0, -2.0f64..2.0, 0.0f64..0.2, -0.3f64..0.3),
        1..5,
    )
}

fn case() -> impl Strategy<Value = (Vec<usize>, SpanPolars)> {
    prop::collection::vec(
        prop::collection::vec(prop::option::of(0usize..3), 2..=5),
        1..=3,
    )
    .prop_flat_map(|raw| {
        let counts: Vec<usize> = raw.iter().map(Vec::len).collect();
        let (sections, n) = first_use(&raw);
        let tables = prop::collection::vec(
            prop::collection::vec((rows(), 0.0f64..0.8, 1e4f64..1e7), 1..=2),
            n,
        );
        (Just(counts), Just(sections), tables)
    })
    .prop_map(|(counts, sections, tables)| {
        let tables = tables
            .into_iter()
            .map(|sets| {
                sets.iter()
                    .enumerate()
                    .map(|(k, (r, m, re))| set(k, r, *m, *re))
                    .collect()
            })
            .collect();
        (
            counts,
            SpanPolars {
                sweep_cos: None,
                karman_tsien: false,
                wave_drag: None,
                tables,
                sections,
            },
        )
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn random_side_files_round_trip((counts, polars) in case()) {
        round_trip(&counts, &polars, "random");
    }
}

/// The smallest interesting case: one surface, one table on its last
/// section only.
#[test]
fn one_table_on_the_last_section() {
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![vec![set(0, &[(1.0, 0.1, 0.01, -0.02)], 0.0, 1e6)]],
        sections: vec![vec![None, None, Some(0)]],
    };
    round_trip(&[3], &polars, "last");
    let file = avl(&[3]);
    assert_eq!(
        write_side_file(&polars, &file, &["t0.csv"]).unwrap(),
        "S0, 3, t0.csv\n"
    );
}
