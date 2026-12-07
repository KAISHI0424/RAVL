//! T102: the machine-readable FT and ST listings (MRFTOT, and DERMATS's
//! MRF branch after it) against AVL's own files.
//!
//! - AVL's numbers through the writers give every `ft-<n>.txt` and
//!   `st-<n>.txt` of every sample with reference outputs byte for byte
//!   (the numbers parsed back from the file, the titles as written, the
//!   symmetry lines from the sample's own header).
//! - RAVL's own files for the first run case of the six solver samples
//!   equal AVL's line for line: every label and every blank the same, and
//!   every number to 1e-10 of the largest number on its line (at least 1).

mod common;

use common::{load_case, mrf_titles, mrf_values, printed_point, solved};
use ravl_aero::aic::image_planes;
use ravl_aero::tpforc::FarFieldValues;
use ravl_aero::{
    AxisOptions, ForceDerivatives, MomentDerivatives, StabilityDeriv, StabilitySummary,
    TotalForceHeader, VariableColumn, VariableDerivative, force_derivatives, moment_derivatives,
    references, stability_derivatives_mrf, stability_rates, stability_summary, total_force_values,
    total_forces_mrf, variable_derivatives, vinfab,
};
use ravl_io::case::{Case, RunFile};
use ravl_testdata::{MrfFile, SOLVER_CASES, outputs_dir, reference_case, sample_cases};

/// (samples, FT files, ST files) written byte for byte.
const COVERED: (usize, usize, usize) = (55, 89, 89);

const TOL: f64 = 1e-10;
const XNP: &str = "Neutral point Xnp";
const SPIRAL: &str = "Clb Cnr / Clr Cnb ( > 1 if spirally stable )";

fn raw(name: &str, file: &str) -> String {
    std::fs::read_to_string(outputs_dir().join(name).join(file))
        .unwrap()
        .replace("\r\n", "\n")
}

fn row(m: &MrfFile, q: &str, what: &str) -> StabilityDeriv {
    let s = |k: String| m.scalar(&k).unwrap_or_else(|| panic!("{what}: no {k}"));
    StabilityDeriv {
        alpha: s(format!("{q}a")),
        beta: s(format!("{q}b")),
        p: s(format!("{q}p")),
        q: s(format!("{q}q")),
        r: s(format!("{q}r")),
    }
}

fn per_variable(m: &MrfFile, key: &str, n: usize, what: &str) -> Vec<f64> {
    let v = match m.vector(key) {
        Some(v) => v.to_vec(),
        None => vec![m.scalar(key).unwrap_or_else(|| panic!("{what}: no {key}"))],
    };
    assert_eq!(v.len(), n, "{what}: {key}");
    v
}

fn mrf_columns<'a>(
    m: &MrfFile,
    names: &'a [String],
    letter: char,
    what: &str,
) -> Vec<VariableColumn<'a>> {
    let n = names.len();
    if n == 0 {
        return Vec::new();
    }
    let get = |q: &str| per_variable(m, &format!("{q}{letter}*"), n, what);
    let (cl, cy, cd, roll, pitch, yaw, cdff, e) = (
        get("CL"),
        get("CY"),
        get("CD"),
        get("Cl"),
        get("Cm"),
        get("Cn"),
        get("CDff"),
        get("e"),
    );
    (0..n)
        .map(|k| VariableColumn {
            name: &names[k],
            derivs: VariableDerivative {
                cl: cl[k],
                cy: cy[k],
                cd: cd[k],
                roll: roll[k],
                pitch: pitch[k],
                yaw: yaw[k],
            },
            far_field: FarFieldValues {
                cl: 0.0,
                cy: 0.0,
                cd: cdff[k],
                spanef: e[k],
            },
        })
        .collect()
}

fn missing(x: f64) -> Option<f64> {
    (x != StabilitySummary::MISSING).then_some(x)
}

/// MRFTOT through the writer from AVL's numbers in `m`.
fn avl_head(case: &Case, name: &str, file: &str, m: &MrfFile, fileid: &str) -> String {
    let s = |k: &str| {
        m.scalar(k)
            .unwrap_or_else(|| panic!("{name}/{file}: no {k}"))
    };
    let (title, run_title) = mrf_titles(name, file);
    let head = TotalForceHeader {
        title: &title,
        n_surfaces: s("# surfaces") as usize,
        n_strips: s("# strips") as usize,
        n_vortices: s("# vortices") as usize,
        refs: references(&case.avl.header),
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        axes: AxisOptions::default(),
        run_title: &run_title,
    };
    let refs: Vec<(&str, f64)> = m.controls.iter().map(|(n, v)| (n.as_str(), *v)).collect();
    let des: Vec<(&str, f64)> = m.designs.iter().map(|(n, v)| (n.as_str(), *v)).collect();
    total_forces_mrf(
        fileid,
        &head,
        image_planes(&case.avl.header),
        &mrf_values(m, &format!("{name}/{file}")),
        &refs,
        &des,
    )
}

fn avl_st(name: &str, file: &str, m: &MrfFile) -> String {
    let what = format!("{name}/{file}");
    let s = |k: &str| m.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    let force = ForceDerivatives {
        cl: row(m, "CL", &what),
        cy: row(m, "CY", &what),
        cd: row(m, "CD", &what),
    };
    let moment = MomentDerivatives {
        cl: row(m, "Cl", &what),
        cm: row(m, "Cm", &what),
        cn: row(m, "Cn", &what),
    };
    let summary = StabilitySummary {
        neutral_point: missing(s(XNP)),
        spiral: missing(s(SPIRAL)),
    };
    stability_derivatives_mrf(
        &force,
        &moment,
        &mrf_columns(m, &m.control_names, 'd', &what),
        &mrf_columns(m, &m.design_names, 'g', &what),
        &summary,
    )
}

#[test]
fn avls_numbers_through_the_writers_give_avls_files() {
    let mut covered = (0, 0, 0);
    for name in sample_cases() {
        let Ok(reference) = reference_case(&name) else {
            continue;
        };
        if reference.forces.is_empty() {
            continue;
        }
        let (case, _) = load_case(&name);
        covered.0 += 1;
        for (n, m) in reference.forces.iter().enumerate() {
            let file = format!("ft-{}.txt", n + 1);
            assert_eq!(m.kind, "TOT", "{name}/{file}");
            let written = avl_head(&case, &name, &file, m, "TOT");
            assert_eq!(written, raw(&name, &file), "{name}/{file}");
            covered.1 += 1;
        }
        for (n, m) in reference.stability.iter().enumerate() {
            let file = format!("st-{}.txt", n + 1);
            assert_eq!(m.kind, "DERMATS", "{name}/{file}");
            let written = avl_head(&case, &name, &file, m, "DERMATS") + &avl_st(&name, &file, m);
            assert_eq!(written, raw(&name, &file), "{name}/{file}");
            covered.2 += 1;
        }
    }
    assert_eq!(covered, COVERED);
}

/// Compares RAVL's file with AVL's line for line; returns the worst error.
fn compare(what: &str, mine: &str, avl: &str) -> f64 {
    let got: Vec<&str> = mine.lines().collect();
    let want: Vec<&str> = avl.lines().collect();
    assert_eq!(got.len(), want.len(), "{what}");
    let mut worst = 0.0f64;
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        let at = format!("{what}: line {}", i + 1);
        // Numbers are ES23.15 fields at fixed places; everything else must
        // match byte for byte.
        let numbers = |l: &str| -> Vec<(usize, f64)> {
            l.match_indices('E')
                .filter_map(|(k, _)| {
                    let start = k.checked_sub(19)?;
                    l.get(start..k + 4)?.trim().parse().ok().map(|v| (start, v))
                })
                .collect()
        };
        let (gn, wn) = (numbers(g), numbers(w));
        assert_eq!(
            gn.iter().map(|x| x.0).collect::<Vec<_>>(),
            wn.iter().map(|x| x.0).collect::<Vec<_>>(),
            "{at}: {g:?} vs {w:?}"
        );
        let mask = |l: &str, n: &[(usize, f64)]| {
            let mut b = l.as_bytes().to_vec();
            for (start, _) in n {
                b[*start..start + 23].fill(b'#');
            }
            String::from_utf8(b).unwrap()
        };
        assert_eq!(mask(g, &gn), mask(w, &wn), "{at}");
        let peak = wn.iter().fold(1.0f64, |m, x| m.max(x.1.abs()));
        for ((_, a), (_, b)) in gn.iter().zip(&wn) {
            let err = (a - b).abs() / peak;
            assert!(err <= TOL, "{at}: {a:e} vs {b:e} ({err:e})");
            worst = worst.max(err);
        }
    }
    worst
}

#[test]
fn ravls_own_files_equal_avls() {
    for name in SOLVER_CASES {
        let (case, mesh) = load_case(name);
        let reference = reference_case(name).unwrap();
        let st = &reference.stability[0];
        let p = printed_point(&case, st, 0, name);
        let sol = solved(&case, &mesh, &p, 0, true).unwrap();
        let axes = AxisOptions::default();
        let refs = references(&case.avl.header);
        let run_name = match &case.run {
            RunFile::Read { tables, .. } => tables.titles[0]
                .clone()
                .unwrap_or_else(|| ravl_io::run::tables::UNNAMED.to_string()),
            _ => ravl_io::run::tables::UNNAMED.to_string(),
        };
        let head = TotalForceHeader {
            title: &case.avl.header.title,
            n_surfaces: mesh.surfaces.len(),
            n_strips: mesh.strips.len(),
            n_vortices: mesh.vortices.len(),
            refs,
            xyz_ref: p.xyz_ref,
            axes,
            run_title: &run_name,
        };
        let control_names = case.avl.control_names();
        let design_names = case.avl.design_names();
        let controls: Vec<(&str, f64)> = control_names
            .iter()
            .copied()
            .zip(p.delcon.iter().copied())
            .collect();
        let designs: Vec<(&str, f64)> = design_names.iter().map(|n| (*n, 0.0)).collect();
        let v = total_force_values(&p, &sol, refs, axes);
        let planes = image_planes(&case.avl.header);
        let ft = total_forces_mrf("TOT", &head, planes, &v, &controls, &designs);
        let w_ft = compare(&format!("{name} ft-1"), &ft, &raw(name, "ft-1.txt"));

        let dir = axes.dir();
        let fs = vinfab(p.alpha, p.beta);
        let rates = stability_rates(p.wrot, p.alpha, dir);
        let t = &sol.totals;
        let (dc, dg) = variable_derivatives(t, p.alpha, dir);
        let cc: Vec<VariableColumn> = control_names
            .iter()
            .zip(&dc)
            .zip(&sol.far_field.d)
            .map(|((n, d), f)| VariableColumn {
                name: n,
                derivs: *d,
                far_field: *f,
            })
            .collect();
        let gc: Vec<VariableColumn> = design_names
            .iter()
            .zip(&dg)
            .zip(&sol.far_field.g)
            .map(|((n, d), f)| VariableColumn {
                name: n,
                derivs: *d,
                far_field: *f,
            })
            .collect();
        let st_text = total_forces_mrf("DERMATS", &head, planes, &v, &controls, &designs)
            + &stability_derivatives_mrf(
                &force_derivatives(t, &fs, &rates, refs),
                &moment_derivatives(t, &fs, &rates, p.alpha, dir, refs),
                &cc,
                &gc,
                &stability_summary(t, &fs, &rates, p.alpha, p.xyz_ref[0], refs),
            );
        let w_st = compare(&format!("{name} st-1"), &st_text, &raw(name, "st-1.txt"));
        eprintln!("{name}: worst {w_ft:e} (FT), {w_st:e} (ST)");
    }
}
