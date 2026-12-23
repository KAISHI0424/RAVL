//! T391: the mixed-axis derivative matrix (`DERMATM`, the `SM` command)
//! against AVL's own SM listing in full precision
//! (`reference/outputs/<case>/mrf/sm-1.txt`, T360) for the first run case
//! of the six solver samples, each solved at the state AVL printed.

mod common;

use common::{load_case, printed_point, solved};
use volar_aero::{
    AxisOptions, BodyMomentDerivatives, StabilitySummary, body_moment_derivatives, references,
    stability_rates, vinfab,
};
use volar_testdata::{
    CommandFormat, MrfFile, SOLVER_CASES, command_output, parse_mrf, reference_case,
};

/// The limit, as a part of the largest of a column's values.
const TOL: f64 = 1e-12;

const ROWS: [&str; 6] = ["CL", "CY", "CD", "Cl", "Cm", "Cn"];
const XNP: &str = "Neutral point Xnp";
const SPIRAL: &str = "Clb Cnr / Clr Cnb ( > 1 if spirally stable )";

/// One column of the listing: a name, VOLAR's values and AVL's.
struct Column {
    what: String,
    got: Vec<f64>,
    want: Vec<f64>,
    rows: Vec<String>,
}

fn sm_listing(name: &str) -> MrfFile {
    let sm = parse_mrf(&command_output(name, CommandFormat::Mrf, "sm").unwrap())
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert_eq!(sm.kind, "DERMATM", "{name}");
    assert!(sm.text.iter().any(|l| l == "Derivatives..."), "{name}");
    sm
}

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

struct Listing {
    columns: Vec<Column>,
    /// (VOLAR's, AVL's) neutral point and spiral parameter as the file
    /// has them.
    end: [(f64, f64); 2],
    cref: f64,
    alpha: f64,
    /// The ST output's spiral parameter (AVL's).
    st_spiral: f64,
}

/// Every column of one sample.
fn listing(name: &str) -> Listing {
    let (case, mesh) = load_case(name);
    let st = &reference_case(name).unwrap().stability[0];
    let p = printed_point(&case, st, 0, name);
    let sol = solved(&case, &mesh, &p, 0, true).unwrap_or_else(|e| panic!("{name}: {e}"));
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    let m: BodyMomentDerivatives = body_moment_derivatives(
        &sol.totals,
        &vinfab(p.alpha, p.beta),
        &stability_rates(p.wrot, p.alpha, dir),
        dir,
        p.xyz_ref[0],
        refs,
    );
    let sm = sm_listing(name);
    // The listing is of the state the solve ran at.
    for k in [
        "Alpha", "Beta", "pb/2V", "qc/2V", "rb/2V", "Mach", "Xref", "CLtot",
    ] {
        assert_eq!(
            sm.scalar(k).unwrap().to_bits(),
            st.scalar(k).unwrap().to_bits(),
            "{name} {k}"
        );
    }
    assert_eq!(m.controls.len(), sm.control_names.len(), "{name}");
    assert_eq!(m.designs.len(), sm.design_names.len(), "{name}");

    let six = [
        m.forces.cl,
        m.forces.cy,
        m.forces.cd,
        m.moments.cl,
        m.moments.cm,
        m.moments.cn,
    ];
    let mut columns = Vec::new();
    for (c, s) in ["a", "b", "p", "q", "r"].iter().enumerate() {
        columns.push(Column {
            what: format!("{name} {s}"),
            got: six
                .iter()
                .map(|d| [d.alpha, d.beta, d.p, d.q, d.r][c])
                .collect(),
            want: ROWS
                .iter()
                .map(|row| {
                    let key = format!("{row}{s}");
                    sm.scalar(&key)
                        .unwrap_or_else(|| panic!("{name}: no {key}"))
                })
                .collect(),
            rows: ROWS.iter().map(|r| format!("{r}{s}")).collect(),
        });
    }
    // The controls have eight rows. The design block of AVL's listing has
    // seven: it leaves the drag row out.
    assert!(
        sm.vector("CDg*").is_none() && sm.scalar("CDg*").is_none(),
        "{name}"
    );
    for (suffix, list, far, names, keys) in [
        (
            "d*",
            &m.controls,
            &sol.far_field.d,
            &sm.control_names,
            vec!["CL", "CY", "CD", "Cl", "Cm", "Cn", "CDff", "e"],
        ),
        (
            "g*",
            &m.designs,
            &sol.far_field.g,
            &sm.design_names,
            vec!["CL", "CY", "Cl", "Cm", "Cn", "CDff", "e"],
        ),
    ] {
        let n = list.len();
        for k in 0..n {
            let (v, f) = (&list[k], &far[k]);
            let value = |row: &str| match row {
                "CL" => v.cl,
                "CY" => v.cy,
                "CD" => v.cd,
                "Cl" => v.roll,
                "Cm" => v.pitch,
                "Cn" => v.yaw,
                "CDff" => f.cd,
                "e" => f.spanef,
                _ => unreachable!(),
            };
            columns.push(Column {
                what: format!("{name} {suffix} {}", names[k].trim()),
                got: keys.iter().map(|r| value(r)).collect(),
                want: keys
                    .iter()
                    .map(|r| per_variable(&sm, &format!("{r}{suffix}"), n, name)[k])
                    .collect(),
                rows: keys.iter().map(|r| format!("{r}{suffix}")).collect(),
            });
        }
    }
    let (xnp, bb) = m.summary.file_values();
    let end = |k: &str| sm.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    Listing {
        columns,
        end: [(xnp, end(XNP)), (bb, end(SPIRAL))],
        cref: refs.cref,
        alpha: p.alpha,
        st_spiral: st.scalar(SPIRAL).unwrap(),
    }
}

/// Compares one column; returns the worst error as a part of the
/// column's largest value, or the first difference. Where AVL's column is
/// all zero, VOLAR's must be zero to rounding against `listing_peak`.
fn compare(c: &Column, listing_peak: f64) -> Result<f64, String> {
    let peak = c.want.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let (scale, limit) = if peak > 0.0 {
        (peak, TOL)
    } else {
        (listing_peak, 1e-14)
    };
    let mut worst = 0.0f64;
    for ((g, w), row) in c.got.iter().zip(&c.want).zip(&c.rows) {
        let err = (g - w).abs() / scale;
        if err.is_nan() || err > limit {
            return Err(format!("{} {row}: {g:e} vs {w:e} (error {err:e})", c.what));
        }
        worst = worst.max(err);
    }
    Ok(if peak > 0.0 { worst } else { 0.0 })
}

#[test]
fn the_six_solver_samples_give_avls_sm_listing() {
    use rayon::prelude::*;
    let all: Vec<Listing> = SOLVER_CASES.par_iter().map(|name| listing(name)).collect();
    let mut bad = Vec::new();
    let mut worst = (0.0f64, String::new());
    let (mut values, mut controls, mut designs, mut zero_columns) = (0, 0, 0, 0);
    let mut end_worst = [0.0f64; 2];
    let mut end_count = [0usize; 2];
    for (name, l) in SOLVER_CASES.iter().zip(&all) {
        let top = l
            .columns
            .iter()
            .flat_map(|c| &c.want)
            .fold(0.0f64, |m, v| m.max(v.abs()));
        assert!(top > 1.0, "{name}: a listing has its pitch damping");
        for c in &l.columns {
            match compare(c, top) {
                Ok(e) => {
                    if e > worst.0 {
                        worst = (e, c.what.clone());
                    }
                }
                Err(e) => bad.push(e),
            }
            values += c.got.len();
            controls += usize::from(c.what.contains(" d* "));
            designs += usize::from(c.what.contains(" g* "));
            // A shift of ten times the limit in any one entry is caught.
            let peak = c.want.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            zero_columns += usize::from(peak == 0.0);
            let shift = if peak > 0.0 {
                10.0 * TOL * peak
            } else {
                1e-13 * top
            };
            for row in 0..c.got.len() {
                let mut off = Column {
                    what: c.what.clone(),
                    got: c.got.clone(),
                    want: c.want.clone(),
                    rows: c.rows.clone(),
                };
                off.got[row] += shift;
                let e = compare(&off, top).unwrap_err();
                assert!(
                    e.starts_with(&format!("{} {}: ", c.what, c.rows[row])),
                    "{e}"
                );
            }
        }
        // The end: "no value" must be said by both, exactly; the neutral
        // point is a place (chords), the spiral parameter a ratio.
        for (k, (got, want)) in l.end.iter().enumerate() {
            if *got == StabilitySummary::MISSING || *want == StabilitySummary::MISSING {
                assert_eq!(got.to_bits(), want.to_bits(), "{name} end {k}");
                continue;
            }
            let scale = if k == 0 { l.cref } else { want.abs() };
            let err = (got - want).abs() / scale;
            assert!(err <= TOL, "{name} end {k}: {got:e} vs {want:e} ({err:e})");
            end_worst[k] = end_worst[k].max(err);
            end_count[k] += 1;
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    eprintln!(
        "{values} values, worst {:e} of the column's largest ({}); neutral point {:e} chords, \
         spiral parameter {:e}",
        worst.0, worst.1, end_worst[0], end_worst[1]
    );
    assert_eq!(
        (values, controls, designs, zero_columns, end_count),
        COVERED
    );
}

/// Values, control columns (eight rows), design columns (seven), columns
/// that are all zero in AVL's listing, and the samples with a neutral
/// point and with a spiral parameter.
const COVERED: (usize, usize, usize, usize, [usize; 2]) =
    (6 * 30 + 18 * 8 + 6 * 7, 18, 6, 2, [6, 5]);

/// The SM listing's spiral parameter is of the body-axis moments: at an
/// angle of attack it is another number than the ST output's.
#[test]
fn the_spiral_parameter_is_not_the_st_outputs() {
    let mut differing = 0;
    for name in SOLVER_CASES {
        let l = listing(name);
        let (sm, st) = (l.end[1].1, l.st_spiral);
        if sm == StabilitySummary::MISSING {
            assert_eq!(st.to_bits(), sm.to_bits(), "{name}");
            continue;
        }
        assert!(l.alpha.abs() > 1e-3, "{name}");
        assert!(
            (sm - st).abs() > 1e-3 * st.abs(),
            "{name}: {sm:e} vs {st:e}"
        );
        differing += 1;
    }
    assert_eq!(differing, 5);
}
