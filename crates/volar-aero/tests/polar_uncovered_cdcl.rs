//! T2657: with section polars, a strip that no section polar covers keeps
//! its `.avl` file's `CDCL` profile drag (as `volar check` says of it);
//! before, its drag was dropped without a word.
//!
//! - `strip_weights` carries each strip's own `CDCL` polar: the mesh's,
//!   bit for bit, on AVL's two samples with `CDCL`; none on test.avl.
//! - With polars that cover no section, the polar solve, sweep and loads of
//!   both samples are the plain ones bit for bit at three states, and so
//!   is a trim's state.
//! - test.avl with a `CDCL` on its fin and the side file's tables on the
//!   rest: the fin's drag is the plain solve's bit for bit, every other
//!   strip's is the same as without the fin's `CDCL`, and the total is
//!   the two together (1e-12); at alpha 4 and 3 degrees of sideslip.
//! - A strip with one covered section takes the tables alone.
//! - `StripWeight::drag_source` (T2669) names where `polar_drag` takes each
//!   strip's drag from, on five models and five coverages.
//! - A `CDCL` whose CL values can't be ordered adds no drag, as AVL's CDCL
//!   returns zeros for it.

mod common;

use common::load_case;
use volar_aero::exec::exec_with_options;
use volar_aero::polar::{
    DragSource, PolarSetup, SpanPolars, StripWeight, polar_drag, solve_batch_with_polars,
    solve_with_span_polars, strip_weights, trim_with_polar_setup,
};
use volar_aero::{AxisOptions, OperatingPoint, Prepared, TRIM_ITERATIONS, TrimOptions, cdcl};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::polar::PolarSet;
use volar_io::run::tables::Constraint;

const SAMPLES: [&str; 2] = ["testcdcl-section", "testcdcl_surface"];
const STATES: [(f64, f64); 3] = [(2.0, 0.0), (6.0, 1.0), (-3.0, -1.0)];

fn point(h: &volar_io::avl::Header, n_controls: usize, alpha: f64, k: f64) -> OperatingPoint {
    OperatingPoint {
        alpha: alpha.to_radians(),
        beta: (3.0 * k).to_radians(),
        wrot: Vec3::new(0.02 * k, -0.01 * k, 0.015 * k),
        delcon: vec![k; n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    }
}

/// Polars that cover the sections `covered` says (surface, section) with
/// one table of cd 0.01 + 0.005 cl^2, cm -0.02.
fn polars(file: &volar_io::avl::AvlFile, covered: impl Fn(usize, usize) -> bool) -> SpanPolars {
    let cl: Vec<f64> = (-30..=30).map(|i| f64::from(i) * 0.1).collect();
    let set = PolarSet {
        reynolds: 1e6,
        mach: 0.0,
        alpha: cl.iter().map(|c| c * 10.0).collect(),
        cd: cl.iter().map(|c| 0.01 + 0.005 * c * c).collect(),
        cm: vec![-0.02; cl.len()],
        cl,
    };
    SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![vec![set]],
        sections: file
            .surfaces
            .iter()
            .enumerate()
            .map(|(s, surf)| {
                (0..surf.sections.len())
                    .map(|k| covered(s, k).then_some(0))
                    .collect()
            })
            .collect(),
    }
}

#[test]
fn weights_carry_the_strips_cdcl() {
    for name in SAMPLES {
        let (case, mesh) = load_case(name);
        let w = strip_weights(&case.avl).unwrap();
        assert_eq!(w.len(), mesh.strips.len());
        for (j, (w, s)) in w.iter().zip(&mesh.strips).enumerate() {
            assert!(s.viscous, "{name}: every strip has a CDCL");
            let got = w.cdcl.unwrap();
            assert_eq!(got.map(f64::to_bits), s.polar.map(f64::to_bits), "{j}");
            for cl in [-2.0, -0.4, 0.0, 0.31, 1.9] {
                assert_eq!(w.cdcl_drag(cl), Some(cdcl(&s.polar, cl).unwrap()));
            }
        }
    }
    let (case, mesh) = load_case("test");
    let w = strip_weights(&case.avl).unwrap();
    assert_eq!(w.len(), mesh.strips.len());
    assert!(w.iter().all(|w| w.cdcl.is_none()));
    assert!(w.iter().all(|w| w.cdcl_drag(0.3).is_none()));
}

#[test]
fn polars_that_cover_nothing_change_nothing() {
    for name in SAMPLES {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.0; mesh.n_designs];
        let none = polars(&case.avl, |_, _| false);
        let re = vec![1e6; mesh.strips.len()];
        let w = strip_weights(&case.avl).unwrap();
        let points = STATES.map(|(a, k)| point(h, mesh.n_controls, a, k));
        let swept =
            solve_batch_with_polars(&prep, &case.avl, &mesh, &points, &deldes, Some(&none), &re);
        for (p, swept) in points.iter().zip(swept) {
            let want = prep.solve(&case.avl, &mesh, p, &deldes).unwrap();
            assert!(want.totals.cdv > h.cdp_used(), "{name}: viscous drag");
            let got = solve_with_span_polars(&prep, &case.avl, &mesh, p, &deldes, Some(&none), &re)
                .unwrap();
            assert_eq!(got, want, "{name}");
            assert_eq!(swept.unwrap(), want, "{name}: batch");
            let drag = polar_drag(&none, &w, &re, h.mach);
            assert_eq!(
                prep.loads_with_polars(&mesh, p, &deldes, &drag).unwrap(),
                prep.loads(&mesh, p, &deldes).unwrap(),
                "{name}: loads"
            );
        }
        // A trim to CL 0.4 (the files have no controls).
        let icon = [
            Constraint::Cl,
            Constraint::Beta,
            Constraint::RollRate,
            Constraint::PitchRate,
            Constraint::YawRate,
        ]
        .map(Constraint::index);
        assert_eq!(mesh.n_controls, 0);
        let mut conval = vec![0.0; 10];
        conval[Constraint::Cl.index() - 1] = 0.4;
        let (axes, opts) = (AxisOptions::default(), TrimOptions::default());
        let start = point(h, 0, 0.0, 0.0);
        let want = exec_with_options(
            &prep,
            &case.avl,
            &mesh,
            &icon,
            &conval,
            &start,
            &deldes,
            TRIM_ITERATIONS,
            axes,
            opts,
        )
        .unwrap();
        let setup = PolarSetup::new(&none, &case.avl).unwrap();
        let (got, clamps) = trim_with_polar_setup(
            &prep,
            &case.avl,
            &mesh,
            &icon,
            &conval,
            &start,
            &deldes,
            TRIM_ITERATIONS,
            axes,
            opts,
            &setup,
            &re,
        )
        .unwrap();
        assert_eq!(got, want, "{name}: trim");
        assert!(got.point.alpha != 0.0);
        assert!(clamps.is_empty());
    }
}

/// test.avl with `CDCL` and the six numbers `cdcl` on its fin's two
/// sections, or as it is.
fn fin_model(cdcl: Option<&str>) -> (volar_io::avl::AvlFile, Mesh) {
    let runs = volar_testdata::runs_dir();
    let mut text = std::fs::read_to_string(runs.join("test.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    if let Some(cdcl) = cdcl {
        for line in [
            "0.0     0.     0.0     0.7     0.    0          0\n",
            "0.14    0.     1.0     0.42    0.    0          0\n",
        ] {
            assert_eq!(text.matches(line).count(), 1, "{line}");
            text = text.replace(line, &format!("{line}CDCL\n{cdcl}\n"));
        }
    }
    let file = volar_io::avl::parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&file, &runs, false).unwrap();
    (file, mesh)
}

#[test]
fn a_fin_keeps_its_cdcl_beside_the_tables() {
    let (file, mesh) = fin_model(Some("-1.0 0.02 0.0 0.009 1.0 0.03"));
    let (bare, bare_mesh) = fin_model(None);
    let h = &file.header;
    let fin = file.surfaces.len() - 1;
    assert_eq!(file.surfaces[fin].name, "V-stab");
    let p = point(h, mesh.n_controls, 4.0, 1.0);
    let deldes = vec![0.0; mesh.n_designs];
    let re = vec![1e6; mesh.strips.len()];
    let prep = Prepared::new(&file, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let bare_prep = Prepared::new(&bare, &bare_mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();

    let cdcl_only = prep.solve(&file, &mesh, &p, &deldes).unwrap();
    let solved = |prep: &Prepared, file: &volar_io::avl::AvlFile, mesh: &Mesh| {
        let span = polars(file, |s, _| s != fin);
        solve_with_span_polars(prep, file, mesh, &p, &deldes, Some(&span), &re).unwrap()
    };
    let tables_only = solved(&bare_prep, &bare, &bare_mesh);
    let both = solved(&prep, &file, &mesh);

    let w = strip_weights(&file).unwrap();
    let mut on_fin = 0;
    assert_eq!(w.len(), mesh.strips.len());
    for (j, w) in w.iter().enumerate() {
        let (got, want) = if w.surface == fin {
            on_fin += 1;
            assert_eq!(tables_only.strip_cdv[j], 0.0);
            assert!(cdcl_only.strip_cdv[j] > 0.0);
            (&both.strips[j], &cdcl_only.strips[j])
        } else {
            assert_eq!(cdcl_only.strip_cdv[j], 0.0);
            (&both.strips[j], &tables_only.strips[j])
        };
        assert_eq!(got, want, "strip {j}");
        assert_eq!(
            both.strip_cdv[j].to_bits(),
            (tables_only.strip_cdv[j] + cdcl_only.strip_cdv[j]).to_bits(),
            "strip {j}"
        );
    }
    assert_eq!(on_fin, 5);
    let (a, b, c) = (
        both.totals.cdv - p.cdref,
        tables_only.totals.cdv - p.cdref,
        cdcl_only.totals.cdv - p.cdref,
    );
    assert!(b > 0.0 && c > 0.0);
    assert!((a - (b + c)).abs() <= 1e-12 * a, "{a} vs {b} + {c}");
}

#[test]
fn a_half_covered_strip_takes_the_tables_alone() {
    let (file, mesh) = fin_model(Some("-1.0 0.02 0.0 0.009 1.0 0.03"));
    let fin = file.surfaces.len() - 1;
    let span = polars(&file, |s, k| s == fin && k == 0);
    let w = strip_weights(&file).unwrap();
    let re = vec![1e6; mesh.strips.len()];
    let drag = polar_drag(&span, &w, &re, 0.0);
    let mut seen = 0;
    for (j, wk) in w.iter().enumerate().filter(|(_, w)| w.surface == fin) {
        let (cd, dcd) = drag(j, 0.0).unwrap();
        assert!(
            (cd - (1.0 - wk.frac) * 0.01).abs() < 1e-15,
            "strip {j}: {cd}"
        );
        assert!(dcd.abs() < 1.0);
        seen += 1;
    }
    assert_eq!(seen, 5);
}

#[test]
fn a_cdcl_out_of_order_adds_nothing() {
    let (file, mesh) = fin_model(Some("0.5 0.02 0.5 0.01 0.5 0.02"));
    let (bare, bare_mesh) = fin_model(None);
    let h = &file.header;
    let fin = file.surfaces.len() - 1;
    let p = point(h, mesh.n_controls, 4.0, 1.0);
    let deldes = vec![0.0; mesh.n_designs];
    let re = vec![1e6; mesh.strips.len()];
    let solved = |file: &volar_io::avl::AvlFile, mesh: &Mesh| {
        let prep = Prepared::new(file, mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let span = polars(file, |s, _| s != fin);
        solve_with_span_polars(&prep, file, mesh, &p, &deldes, Some(&span), &re).unwrap()
    };
    assert_eq!(solved(&file, &mesh), solved(&bare, &bare_mesh));
    let bad = StripWeight {
        surface: 0,
        section: 0,
        frac: 0.5,
        cdcl: Some([0.5, 0.02, 0.5, 0.01, 0.5, 0.02]),
    };
    assert_eq!(bad.cdcl_drag(0.5), None);
    // The plain solve still refuses it.
    let prep = Prepared::new(&file, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    assert_eq!(
        prep.solve(&file, &mesh, &p, &deldes)
            .unwrap_err()
            .to_string(),
        "* CDCL: input CL data out of order"
    );
}

/// T2669: with a strip's `CDCL` taken away only the strips of the `CDCL`
/// source lose their drag, and only the strips of no source have none; the
/// three counts over the fin model, with a `CDCL`, without and with one out
/// of order, on hershey (no `CDCL`) and on the two samples with one.
#[test]
fn sources_match_the_drag() {
    let (mut names, mut seen) = (Vec::new(), std::collections::BTreeMap::new());
    let mut models = Vec::new();
    for (tag, cdcl) in [
        ("fin", Some("-1.0 0.02 0.0 0.009 1.0 0.03")),
        ("bare", None),
        ("bad", Some("0.5 0.02 0.5 0.01 0.5 0.02")),
    ] {
        models.push((tag, fin_model(cdcl).0));
    }
    for name in ["hershey", "testcdcl-section", "testcdcl_surface"] {
        models.push((name, load_case(name).0.avl));
    }
    type Covered = fn(usize, usize) -> bool;
    let coverages: [(&str, Covered); 5] = [
        ("none", |_, _| false),
        ("all", |_, _| true),
        ("first surface", |s, _| s == 0),
        ("first sections", |_, k| k == 0),
        ("tail's last section", |s, k| s == 1 && k == 1),
    ];
    for (tag, file) in &models {
        let w = strip_weights(file).unwrap();
        let bare: Vec<StripWeight> = w.iter().map(|w| StripWeight { cdcl: None, ..*w }).collect();
        let re = vec![1e6; w.len()];
        for (coverage, covered) in &coverages {
            let span = polars(file, covered);
            let (own, tables) = (
                polar_drag(&span, &w, &re, 0.0),
                polar_drag(&span, &bare, &re, 0.0),
            );
            let mut counts = [0; 3];
            for (j, w) in w.iter().enumerate() {
                let at = format!("{tag}, {coverage}: strip {j}");
                for cl in [-0.4, 0.0, 0.7] {
                    let (got, table) = (own(j, cl), tables(j, cl));
                    match w.drag_source(&span) {
                        DragSource::Polar => {
                            assert!(table.is_some(), "{at}");
                            assert_eq!(got, table, "{at}");
                        }
                        DragSource::Cdcl => {
                            assert!(got.unwrap().0 > 0.0 && table.is_none(), "{at}");
                            assert_eq!(got, w.cdcl_drag(cl), "{at}");
                        }
                        DragSource::None => assert_eq!((got, table), (None, None), "{at}"),
                    }
                }
                counts[w.drag_source(&span) as usize] += 1;
            }
            assert_eq!(counts.iter().sum::<usize>(), w.len());
            seen.insert((*tag, *coverage), counts);
        }
        names.push(*tag);
    }
    // The side file of test.avl covers all but the fin's five strips.
    assert_eq!(seen[&("bare", "none")], [0, 0, 41]);
    assert_eq!(seen[&("fin", "none")], [0, 5, 36]);
    assert_eq!(seen[&("bad", "none")], [0, 0, 41]);
    let n = seen[&("hershey", "all")][0];
    assert_eq!(seen[&("hershey", "none")], [0, 0, n]);
    for name in SAMPLES {
        let n = seen[&(name, "all")][0];
        assert_eq!(seen[&(name, "none")], [0, n, 0], "{name}");
    }
    for name in names {
        let [_, cdcl, none] = seen[&(name, "all")];
        assert_eq!([cdcl, none], [0, 0], "{name}");
    }
}
