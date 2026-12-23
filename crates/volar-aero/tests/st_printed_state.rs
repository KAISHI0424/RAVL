//! T394: every reference ST output, the trimmed run cases too.
//!
//! Every case is solved at the state AVL printed in the output's own
//! header (no trim), with the body setup of the reference session
//! (T098), and every value of the listing is compared: the head (the
//! state and the totals, as in the FT output), the derivatives by alpha
//! and beta, by the three rates, by each control and each design
//! variable, and the two numbers at the end.
//!
//! The task's limit is 1e-10 of the row's largest value. A row of
//! rounding noise (a symmetric aircraft's rolling moment by alpha, 1e-17
//! beside a pitching moment slope of 1) has no size of its own, so a row
//! never counts as smaller than a thousandth of its block's largest.

mod common;

use common::{FT_NAMES, N_STATE, ft_values, load_case, printed, printed_point, solved};
use volar_aero::{
    AxisOptions, StabilityDeriv, StabilitySummary, force_derivatives, moment_derivatives,
    references, stability_rates, stability_summary, variable_derivatives, vinfab,
};
use volar_testdata::{MrfFile, reference_case, sample_cases};

/// The limit: this fraction of the row's scale (see [`Row`]).
const TOL: f64 = 1e-10;

/// A row never counts as smaller than this fraction of its block's
/// largest value: a row of rounding noise (a symmetric aircraft's side
/// force by alpha) is measured against the block.
const ROW_FLOOR: f64 = 1e-3;

const XNP: &str = "Neutral point Xnp";
const SPIRAL: &str = "Clb Cnr / Clr Cnb ( > 1 if spirally stable )";

/// One row of the listing: the values VOLAR has and AVL printed.
#[derive(Clone)]
struct Row {
    name: String,
    /// The block the row belongs to (see [`BLOCKS`]).
    block: usize,
    got: Vec<f64>,
    want: Vec<f64>,
    /// What the row's errors are measured against, when it is not the
    /// row's own largest value: the largest total for the totals (as in
    /// the FT check), the chord for the neutral point.
    scale: Option<f64>,
}

const BLOCKS: [&str; 6] = [
    "totals",
    "alpha and beta",
    "rates",
    "controls",
    "design variables",
    "end",
];

/// A row of per-variable values: a vector, or a scalar when there is one
/// variable.
fn per_variable(t: &MrfFile, key: &str, n: usize, what: &str) -> Vec<f64> {
    let v = match t.vector(key) {
        Some(v) => v.to_vec(),
        None => vec![t.scalar(key).unwrap_or_else(|| panic!("{what}: no {key}"))],
    };
    assert_eq!(v.len(), n, "{what}: {key}");
    v
}

/// Every row of one ST output, with VOLAR's values for it.
fn rows(name: &str, ir: usize, session: bool) -> Result<Vec<Row>, String> {
    let what = format!("{name} st-{}", ir + 1);
    let (case, mesh) = load_case(name);
    let st = &reference_case(name).unwrap().stability[ir];
    let s = |k: &str| st.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    let p = printed_point(&case, st, ir, &what);
    let names: Vec<String> = case
        .avl
        .control_names()
        .iter()
        .map(|n| n.to_string())
        .collect();
    if names != st.control_names || st.design_names.len() != mesh.n_designs {
        return Err(format!("{what}: other variables than the file's"));
    }
    if !st.designs.iter().all(|d| d.1 == 0.0) {
        return Err(format!("{what}: design values {:?}", st.designs));
    }
    let sol = solved(&case, &mesh, &p, ir, session).map_err(|e| format!("{what}: {e}"))?;
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    let fs = vinfab(p.alpha, p.beta);
    let rates = stability_rates(p.wrot, p.alpha, dir);
    let t = &sol.totals;
    let mut out = Vec::new();

    // The head: the state (rounding only) and the totals.
    let ours = ft_values(&case, &p, &sol);
    let head = printed(st, &what);
    let size = peak(&head[N_STATE..]).max(1e-3);
    for (i, k) in FT_NAMES.iter().enumerate().skip(N_STATE) {
        out.push(Row {
            name: k.to_string(),
            block: 0,
            got: vec![ours[i]],
            want: vec![head[i]],
            scale: Some(size),
        });
    }
    for (i, k) in FT_NAMES.iter().enumerate().take(N_STATE) {
        let scale = match *k {
            "pb/2V" | "p'b/2V" | "rb/2V" | "r'b/2V" => ours[7].abs().max(ours[12].abs()),
            _ => head[i].abs(),
        };
        if (ours[i] - head[i]).abs() > 1e-14 * scale {
            return Err(format!("{what}: {k} {:e} vs {:e}", ours[i], head[i]));
        }
    }

    // Alpha and beta, then the rates.
    let f = force_derivatives(t, &fs, &rates, refs);
    let m = moment_derivatives(t, &fs, &rates, p.alpha, dir, refs);
    let six: [(&str, StabilityDeriv); 6] = [
        ("CL", f.cl),
        ("CY", f.cy),
        ("CD", f.cd),
        ("Cl", m.cl),
        ("Cm", m.cm),
        ("Cn", m.cn),
    ];
    for (q, d) in &six {
        out.push(Row {
            name: format!("{q}a, {q}b"),
            block: 1,
            got: vec![d.alpha, d.beta],
            want: vec![s(&format!("{q}a")), s(&format!("{q}b"))],
            scale: None,
        });
    }
    for (q, d) in &six {
        out.push(Row {
            name: format!("{q}p, {q}q, {q}r"),
            block: 2,
            got: vec![d.p, d.q, d.r],
            want: ["p", "q", "r"].map(|k| s(&format!("{q}{k}"))).to_vec(),
            scale: None,
        });
    }

    // Each control and each design variable.
    let (dc, dg) = variable_derivatives(t, p.alpha, dir);
    for (block, suffix, list, far) in [
        (3, "d*", &dc, &sol.far_field.d),
        (4, "g*", &dg, &sol.far_field.g),
    ] {
        if list.is_empty() {
            continue;
        }
        let n = list.len();
        assert_eq!(far.len(), n, "{what}");
        let columns: [(&str, Vec<f64>); 8] = [
            ("CL", list.iter().map(|x| x.cl).collect()),
            ("CY", list.iter().map(|x| x.cy).collect()),
            ("CD", list.iter().map(|x| x.cd).collect()),
            ("Cl", list.iter().map(|x| x.roll).collect()),
            ("Cm", list.iter().map(|x| x.pitch).collect()),
            ("Cn", list.iter().map(|x| x.yaw).collect()),
            ("CDff", far.iter().map(|x| x.cd).collect()),
            ("e", far.iter().map(|x| x.spanef).collect()),
        ];
        for (q, got) in columns {
            let key = format!("{q}{suffix}");
            out.push(Row {
                want: per_variable(st, &key, n, &what),
                name: key,
                block,
                got,
                scale: None,
            });
        }
    }

    // The end: AVL's "no value" number must be said by both, exactly.
    let end = stability_summary(t, &fs, &rates, p.alpha, p.xyz_ref[0], refs);
    let (xnp, bb) = end.file_values();
    for (key, got, scale) in [(XNP, xnp, Some(refs.cref)), (SPIRAL, bb, None)] {
        let want = s(key);
        if got == StabilitySummary::MISSING || want == StabilitySummary::MISSING {
            if got.to_bits() != want.to_bits() {
                return Err(format!("{what}: {key} {got:e} vs {want:e}"));
            }
            continue;
        }
        // The neutral point is a place: its error is measured in chords.
        out.push(Row {
            name: key.to_string(),
            block: 5,
            got: vec![got],
            want: vec![want],
            scale,
        });
    }
    Ok(out)
}

fn peak(v: &[f64]) -> f64 {
    v.iter().fold(0.0f64, |a, x| a.max(x.abs()))
}

/// What each row's errors are measured against: its own largest value,
/// but not less than [`ROW_FLOOR`] of its block's largest.
fn scales(rows: &[Row]) -> Vec<f64> {
    let mut block_peak = [0.0f64; 6];
    for r in rows {
        block_peak[r.block] = block_peak[r.block].max(peak(&r.want));
    }
    rows.iter()
        .map(|r| {
            r.scale
                .unwrap_or_else(|| peak(&r.want).max(ROW_FLOOR * block_peak[r.block]))
        })
        .collect()
}

/// What one output gave.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Counts {
    values: usize,
    /// Control and design variable columns.
    controls: usize,
    designs: usize,
    /// The output has a neutral point, a spiral parameter.
    neutral_point: usize,
    spiral: usize,
}

/// Compares the rows; returns the number of values and the worst error
/// per block.
fn compare(what: &str, rows: &[Row]) -> Result<(usize, [f64; 6]), String> {
    let mut worst = [0.0f64; 6];
    let mut values = 0;
    for (r, scale) in rows.iter().zip(scales(rows)) {
        for (got, want) in r.got.iter().zip(&r.want) {
            values += 1;
            // A block of zeros (testdes's side force) has no scale.
            if got == want {
                continue;
            }
            let err = (got - want).abs() / scale;
            if err.is_nan() || err > TOL {
                return Err(format!(
                    "{what}: {} {got:e} vs {want:e} (error {err:e})",
                    r.name
                ));
            }
            worst[r.block] = worst[r.block].max(err);
        }
    }
    Ok((values, worst))
}

fn every_output() -> Vec<(String, usize)> {
    let mut jobs = Vec::new();
    for name in sample_cases() {
        let n = reference_case(&name).unwrap().stability.len();
        jobs.extend((0..n).map(|ir| (name.clone(), ir)));
    }
    jobs
}

type Checked = Result<(Counts, [f64; 6]), String>;

/// One reference ST output: the solve at the state AVL printed, with the
/// body setup of the session (`session` true) or of a fresh run.
fn check_output(name: &str, ir: usize, session: bool) -> Checked {
    let what = format!("{name} st-{}", ir + 1);
    let rows = rows(name, ir, session)?;
    let (values, worst) = compare(&what, &rows)?;

    // The comparison sees an error of 100 times the limit in any single
    // value, and names its row.
    for (i, scale) in scales(&rows).into_iter().enumerate() {
        for k in 0..rows[i].got.len() {
            let mut off = rows.clone();
            // Where everything is zero, any value is an error.
            off[i].got[k] += 100.0 * TOL * if scale > 0.0 { scale } else { 1.0 };
            match compare(&what, &off) {
                Err(e) if e.starts_with(&format!("{what}: {} ", rows[i].name)) => {}
                other => {
                    return Err(format!("{what}: a shifted {} gave {other:?}", rows[i].name));
                }
            }
        }
    }
    let width = |block: usize| {
        rows.iter()
            .find(|r| r.block == block)
            .map_or(0, |r| r.got.len())
    };
    let has = |key: &str| rows.iter().filter(|r| r.name == key).count();
    Ok((
        Counts {
            values,
            controls: width(3),
            designs: width(4),
            neutral_point: has(XNP),
            spiral: has(SPIRAL),
        },
        worst,
    ))
}

fn run_all(session: bool) -> Vec<((String, usize), Checked)> {
    use rayon::prelude::*;
    every_output()
        .into_par_iter()
        .map(|(name, ir)| {
            let r = check_output(&name, ir, session);
            ((name, ir), r)
        })
        .collect()
}

/// The task's check: the list of differences over all 89 outputs is empty.
#[test]
fn every_reference_st_output_at_the_printed_state() {
    let results = run_all(true);
    let bad: Vec<&str> = results
        .iter()
        .filter_map(|r| r.1.as_ref().err().map(|s| s.as_str()))
        .collect();
    assert!(
        bad.is_empty(),
        "{} of {} outputs differ:\n{}",
        bad.len(),
        results.len(),
        bad.join("\n")
    );
    let ok: Vec<_> = results.iter().map(|r| r.1.as_ref().unwrap()).collect();
    for (k, b) in BLOCKS.iter().enumerate() {
        let w = ok.iter().map(|r| r.1[k]).fold(0.0f64, f64::max);
        eprintln!("{b}: worst {w:e}");
    }
    let mut sum = Counts::default();
    for (c, _) in &ok {
        sum.values += c.values;
        sum.controls += c.controls;
        sum.designs += c.designs;
        sum.neutral_point += c.neutral_point;
        sum.spiral += c.spiral;
    }
    eprintln!("{} outputs: {sum:?}", ok.len());
    assert_eq!((ok.len(), sum), COVERED);
}

/// The outputs and what they hold: 16 totals, 12 and 18 derivatives per
/// output, 8 per control and design variable column, and the numbers at
/// the end where AVL has them (T098).
const COVERED: (usize, Counts) = (
    89,
    Counts {
        values: 89 * (16 + 12 + 18) + 8 * (197 + 24) + 89 + 63,
        controls: 197,
        designs: 24,
        neutral_point: 89,
        spiral: 63,
    },
);

/// AVL's stale body setup (T098) is in the reference outputs: a fresh
/// solve of each run case misses exactly the later cases of the two
/// samples with bodies whose run cases move the centre of gravity, and
/// what it misses first is a derivative by a rotation rate.
#[test]
fn a_fresh_body_setup_misses_the_later_cases_of_bd2_and_bdc() {
    let results = run_all(false);
    let bad: Vec<(String, &String)> = results
        .iter()
        .filter_map(|((name, ir), r)| {
            r.as_ref()
                .err()
                .map(|e| (format!("{name} st-{}", ir + 1), e))
        })
        .collect();
    let want: Vec<String> = ["bd2", "bdc"]
        .iter()
        .flat_map(|n| (2..=7).map(move |k| format!("{n} st-{k}")))
        .collect();
    let names: Vec<&String> = bad.iter().map(|b| &b.0).collect();
    assert_eq!(names, want.iter().collect::<Vec<_>>());
    for (what, e) in &bad {
        let row = e.strip_prefix(&format!("{what}: ")).unwrap();
        assert!(
            ["p, ", "q, "].iter().any(|k| row[2..].starts_with(k)),
            "{e}"
        );
    }
}
