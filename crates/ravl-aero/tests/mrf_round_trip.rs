//! T712: every MRF writer read back. The FT, ST, SM and SB files go
//! through `ravl_testdata::parse_mrf`, the FN file through a plain line
//! reader; every value read back equals the written one to the 16 printed
//! digits (zeros exactly, with their sign), for random states, controls
//! and designs: values from 1e-300 to 1e300 (three-digit exponents, which
//! Fortran writes without the `E`), signed zeros, and more than 40
//! controls (rows that Fortran's format reversion breaks after 40 values).

use proptest::prelude::*;
use ravl_aero::{
    AxisOptions, BodyAxisDeriv, BodyAxisDerivatives, FarFieldValues, ForceDerivatives, ImagePlanes,
    MomentDerivatives, References, StabilityDeriv, StabilitySummary, SurfaceForceRow,
    TotalForceHeader, TotalForceValues, VariableColumn, VariableDerivative,
    body_axis_derivatives_mrf, body_moment_derivatives_mrf, stability_derivatives_mrf,
    surface_forces_mrf, total_forces_mrf,
};
use ravl_testdata::{MrfFile, fortran_number, parse_mrf};

/// Rounding to 16 significant digits and reading back.
const DIGITS: f64 = 6e-16;

/// `back` is `x` to the printed digits; zeros keep their sign.
fn same(what: &str, x: f64, back: f64) {
    if x == 0.0 {
        assert_eq!(
            back.to_bits(),
            x.to_bits(),
            "{what}: {x:e} read as {back:e}"
        );
    } else {
        assert!(
            (back - x).abs() <= DIGITS * x.abs(),
            "{what}: {x:e} read as {back:e}"
        );
    }
}

fn value() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(0.0),
        Just(-0.0),
        Just(1e-300),
        Just(-1e300),
        Just(9.999_999_999_999_999e99),
        -1e3..1e3f64,
        (-1.0..1.0f64, -300..300i32).prop_map(|(m, e)| m * 10f64.powi(e)),
    ]
}

fn values(n: usize) -> impl Strategy<Value = Vec<f64>> {
    prop::collection::vec(value(), n)
}

fn sd(v: &[f64]) -> StabilityDeriv {
    StabilityDeriv {
        alpha: v[0],
        beta: v[1],
        p: v[2],
        q: v[3],
        r: v[4],
    }
}

fn names(prefix: &str, n: usize) -> Vec<String> {
    (1..=n).map(|k| format!("{prefix}{k}")).collect()
}

fn columns<'a>(names: &'a [String], v: &[f64]) -> Vec<VariableColumn<'a>> {
    names
        .iter()
        .enumerate()
        .map(|(k, n)| {
            let c = &v[10 * k..10 * k + 10];
            VariableColumn {
                name: n,
                derivs: VariableDerivative {
                    cl: c[0],
                    cy: c[1],
                    cd: c[2],
                    roll: c[3],
                    pitch: c[4],
                    yaw: c[5],
                },
                far_field: FarFieldValues {
                    cl: c[6],
                    cy: c[7],
                    cd: c[8],
                    spanef: c[9],
                },
            }
        })
        .collect()
}

fn vector(f: &MrfFile, key: &str, n: usize) -> Vec<f64> {
    if n == 0 {
        assert!(f.vector(key).is_none(), "{key} without variables");
        return Vec::new();
    }
    f.vector(key).unwrap_or_else(|| panic!("no {key}")).to_vec()
}

/// The FT head's values from the file, in `TotalForceValues` order.
fn total_values(t: &TotalForceValues) -> [(&'static str, f64); 24] {
    [
        ("Alpha", t.alpha),
        ("pb/2V", t.pb2v),
        ("p'b/2V", t.pb2v_s),
        ("Beta", t.beta),
        ("qc/2V", t.qc2v),
        ("Mach", t.mach),
        ("rb/2V", t.rb2v),
        ("r'b/2V", t.rb2v_s),
        ("CXtot", t.cx),
        ("Cltot", t.cl_roll),
        ("Cl'tot", t.cl_roll_s),
        ("CYtot", t.cy),
        ("Cmtot", t.cm),
        ("CZtot", t.cz),
        ("Cntot", t.cn),
        ("Cn'tot", t.cn_s),
        ("CLtot", t.cl),
        ("CDtot", t.cd),
        ("CDvis", t.cdv),
        ("CDind", t.cdi),
        ("CLff", t.clff),
        ("CDff", t.cdff),
        ("CYff", t.cyff),
        ("e", t.e),
    ]
}

fn totals(v: &[f64]) -> TotalForceValues {
    TotalForceValues {
        alpha: v[0],
        pb2v: v[1],
        pb2v_s: v[2],
        beta: v[3],
        qc2v: v[4],
        mach: v[5],
        rb2v: v[6],
        rb2v_s: v[7],
        cx: v[8],
        cl_roll: v[9],
        cl_roll_s: v[10],
        cy: v[11],
        cm: v[12],
        cz: v[13],
        cn: v[14],
        cn_s: v[15],
        cl: v[16],
        cd: v[17],
        cdv: v[18],
        cdi: v[19],
        clff: v[20],
        cdff: v[21],
        cyff: v[22],
        e: v[23],
    }
}

const REFS: References = References {
    sref: 9.0,
    cref: 0.9,
    bref: 10.0,
};

/// The FT head written and read back: its numbers, the controls and the
/// designs with their names.
fn check_head(
    fileid: &str,
    t: &TotalForceValues,
    controls: &[(&str, f64)],
    designs: &[(&str, f64)],
) -> String {
    let head = TotalForceHeader {
        title: "Round trip",
        n_surfaces: 5,
        n_strips: 41,
        n_vortices: 294,
        refs: REFS,
        xyz_ref: [0.65, 0.0, -0.0],
        axes: AxisOptions::default(),
        run_title: "case",
    };
    let planes = ImagePlanes {
        iysym: 1,
        ysym: 0.0,
        izsym: -1,
        zsym: -2.5e-301,
    };
    let text = total_forces_mrf(fileid, &head, planes, t, controls, designs);
    let f = parse_mrf(&text).unwrap();
    assert_eq!(f.kind, fileid);
    for (key, x) in total_values(t) {
        same(key, x, f.scalar(key).unwrap_or_else(|| panic!("no {key}")));
    }
    for (key, x) in [("Xref", 0.65), ("Zref", -0.0), ("# vortices", 294.0)] {
        same(key, x, f.scalar(key).unwrap());
    }
    for (list, back) in [(controls, &f.controls), (designs, &f.designs)] {
        assert_eq!(list.len(), back.len());
        for ((n, x), (bn, bx)) in list.iter().zip(back) {
            assert_eq!(n, bn);
            same(n, *x, *bx);
        }
    }
    text
}

fn variable_rows(f: &MrfFile, cols: &[VariableColumn], letter: char, rows: &[Row]) {
    for (key, pick) in rows {
        let key = format!("{key}{letter}*");
        let back = vector(f, &key, cols.len());
        assert_eq!(back.len(), cols.len(), "{key}");
        for (c, b) in cols.iter().zip(back) {
            same(&key, pick(c), b);
        }
    }
}

type Row = (&'static str, fn(&VariableColumn) -> f64);

const ROWS: [Row; 8] = [
    ("CL", |c| c.derivs.cl),
    ("CY", |c| c.derivs.cy),
    ("CD", |c| c.derivs.cd),
    ("Cl", |c| c.derivs.roll),
    ("Cm", |c| c.derivs.pitch),
    ("Cn", |c| c.derivs.yaw),
    ("CDff", |c| c.far_field.cd),
    ("e", |c| c.far_field.spanef),
];

fn six(v: &[f64]) -> [StabilityDeriv; 6] {
    std::array::from_fn(|k| sd(&v[5 * k..5 * k + 5]))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn stability_files_read_back(
        t in values(24),
        d in values(30),
        n_controls in prop_oneof![0usize..3, 39usize..45],
        n_designs in 0usize..3,
        v in values(470),
        summary in values(2),
        missing in 0usize..4,
    ) {
        let control_names = names("ctl", n_controls);
        let design_names = names("des", n_designs);
        let controls = columns(&control_names, &v[..10 * n_controls]);
        let designs = columns(&design_names, &v[10 * n_controls..10 * (n_controls + n_designs)]);
        let deflections: Vec<(&str, f64)> = controls.iter().map(|c| (c.name, c.derivs.cl)).collect();
        let settings: Vec<(&str, f64)> = designs.iter().map(|c| (c.name, c.derivs.cy)).collect();
        let t = totals(&t);
        let [fl, fy, fd, ml, mm, mn] = six(&d);
        let force = ForceDerivatives { cl: fl, cy: fy, cd: fd };
        let moment = MomentDerivatives { cl: ml, cm: mm, cn: mn };
        let s = StabilitySummary {
            neutral_point: (missing & 1 == 0).then_some(summary[0]),
            spiral: (missing & 2 == 0).then_some(summary[1]),
        };
        for (fileid, sm) in [("DERMATS", false), ("DERMATM", true)] {
            let mut text = check_head(fileid, &t, &deflections, &settings);
            text += &if sm {
                body_moment_derivatives_mrf(&force, &moment, &controls, &designs, &s)
            } else {
                stability_derivatives_mrf(&force, &moment, &controls, &designs, &s)
            };
            let f = parse_mrf(&text).unwrap();
            for (q, x) in [("CL", fl), ("CY", fy), ("CD", fd), ("Cl", ml), ("Cm", mm), ("Cn", mn)] {
                for (sfx, y) in [("a", x.alpha), ("b", x.beta), ("p", x.p), ("q", x.q), ("r", x.r)] {
                    let key = format!("{q}{sfx}");
                    same(&key, y, f.scalar(&key).unwrap_or_else(|| panic!("{fileid}: no {key}")));
                }
            }
            assert_eq!(f.control_names, control_names);
            assert_eq!(f.design_names, design_names);
            variable_rows(&f, &controls, 'd', &ROWS);
            // DERMATM's design block has no drag row.
            let design_rows: Vec<Row> = ROWS.iter().copied().filter(|r| !(sm && r.0 == "CD")).collect();
            variable_rows(&f, &designs, 'g', &design_rows);
            if sm && n_designs > 0 {
                assert!(f.vector("CDg*").is_none());
            }
            for (key, x) in [
                ("Neutral point Xnp", s.neutral_point),
                ("Clb Cnr / Clr Cnb ( > 1 if spirally stable )", s.spiral),
            ] {
                same(key, x.unwrap_or(StabilitySummary::MISSING), f.scalar(key).unwrap());
            }
        }
    }

    #[test]
    fn body_axis_file_reads_back(
        t in values(24),
        d in values(36),
        n_controls in prop_oneof![0usize..3, 39usize..45],
        n_designs in 0usize..3,
        v in values(282),
    ) {
        let deriv = |c: &[f64]| BodyAxisDeriv { cx: c[0], cy: c[1], cz: c[2], cl: c[3], cm: c[4], cn: c[5] };
        let m = BodyAxisDerivatives {
            velocity: std::array::from_fn(|k| deriv(&d[6 * k..])),
            rate: std::array::from_fn(|k| deriv(&d[18 + 6 * k..])),
            controls: (0..n_controls).map(|k| deriv(&v[6 * k..])).collect(),
            designs: (0..n_designs).map(|k| deriv(&v[6 * (n_controls + k)..])).collect(),
        };
        let control_names = names("ctl", n_controls);
        let design_names = names("des", n_designs);
        let cn: Vec<&str> = control_names.iter().map(String::as_str).collect();
        let dn: Vec<&str> = design_names.iter().map(String::as_str).collect();
        let settings: Vec<(&str, f64)> = cn.iter().map(|n| (*n, 0.5)).collect();
        let text = check_head("DERMATB", &totals(&t), &settings, &[])
            + &body_axis_derivatives_mrf(&m, &cn, &dn);
        let f = parse_mrf(&text).unwrap();
        let q = ["CX", "CY", "CZ", "Cl", "Cm", "Cn"];
        for (sfx, cols) in [(["u", "v", "w"], &m.velocity), (["p", "q", "r"], &m.rate)] {
            for (k, c) in cols.iter().enumerate() {
                for (row, x) in c.rows().iter().enumerate() {
                    let key = format!("{}{}", q[row], sfx[k]);
                    same(&key, *x, f.scalar(&key).unwrap_or_else(|| panic!("no {key}")));
                }
            }
        }
        for (letter, cols) in [('d', &m.controls), ('g', &m.designs)] {
            for (row, name) in q.iter().enumerate() {
                let key = format!("{name}{letter}*");
                let back = vector(&f, &key, cols.len());
                for (c, b) in cols.iter().zip(back) {
                    same(&key, c.rows()[row], b);
                }
            }
        }
        assert_eq!(f.control_names, control_names);
        assert_eq!(f.design_names, design_names);
    }

    #[test]
    fn surface_file_reads_back(v in values(120), areas in prop::collection::vec(0.1..10.0f64, 10), n in 0usize..10) {
        let names = names("Wing ", n);
        let rows: Vec<SurfaceForceRow> = names
            .iter()
            .enumerate()
            .map(|(k, name)| {
                let r = &v[12 * k..12 * k + 12];
                SurfaceForceRow {
                    name,
                    area: areas[k],
                    mean_chord: r[1],
                    cl: r[2],
                    cd: r[3],
                    cm: r[4],
                    cy: r[5],
                    cy_stability: r[6],
                    cn: r[7],
                    cl_roll: r[8],
                    cdv: r[9],
                    cl_local: r[10],
                    cd_local: r[11],
                }
            })
            .collect();
        let text = surface_forces_mrf(REFS, [1.0, -0.0, 2.0], AxisOptions::default(), &rows);
        let lines: Vec<&str> = text.lines().collect();
        let nums = |l: &str| -> Vec<f64> {
            l.split('|')
                .next()
                .unwrap()
                .split_whitespace()
                .map(|t| fortran_number(t).unwrap_or_else(|| panic!("{t}")))
                .collect()
        };
        assert_eq!(lines.len(), 6 + 4 * n);
        for (k, r) in rows.iter().enumerate() {
            let at = 6 + 4 * k;
            assert_eq!(lines[at], "SURFACE");
            assert_eq!(lines[at + 1], r.name);
            let a = nums(lines[at + 2]);
            let b = nums(lines[at + 3]);
            let want_a = [(k + 1) as f64, r.area, r.cl, r.cd, r.cm, r.cy_stability, r.cn, r.cl_roll, r.cd - r.cdv, r.cdv];
            let want_b = [(k + 1) as f64, r.area, r.mean_chord, r.cl_local, r.cd_local, r.cdv * REFS.sref / r.area];
            assert_eq!((a.len(), b.len()), (10, 6));
            for (x, y) in want_a.iter().zip(&a).chain(want_b.iter().zip(&b)) {
                same("FN", *x, *y);
            }
        }
    }
}
