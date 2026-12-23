//! T1354 (plan C4): Lock's wave drag in polar solves
//! (`volar_aero::polar::WaveDrag`, `SpanPolars::wave_drag`).
//!
//! - `WaveDrag::new` on test.avl: one thickness ratio and sweep per strip
//!   (`strip_thickness_ratios`, `quarter_chord_sweep` bit for bit).
//! - `WaveDrag::at`: `lock_wave_drag` at the strip's Korn critical Mach
//!   bit for bit; its slope is the central difference of that in cl to
//!   1e-6 relative; both exactly 0 at and below the critical Mach.
//! - `WaveDrag::add` adds exactly those to cd and dcd/dcl and leaves cm.
//! - A polar solve of test.avl at Mach 0.3 (below every strip's critical
//!   Mach at its cl) is bit for bit the solve without it; at Mach 0.75 the
//!   viscous drag rises and every strip's viscous drag is at least the
//!   plain one's.

use volar_aero::compress::{
    KAPPA_CONVENTIONAL, critical_mach, lock_wave_drag, quarter_chord_sweep, strip_thickness_ratios,
};
use volar_aero::polar::{SectionPolar, WaveDrag};
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, workspace_root};

fn test_avl() -> (volar_io::avl::AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    (file, mesh)
}

#[test]
fn per_strip_values_and_slope() {
    let (file, mesh) = test_avl();
    let w = WaveDrag::new(&file, &mesh, &runs_dir(), KAPPA_CONVENTIONAL).unwrap();
    let t = strip_thickness_ratios(&file, &runs_dir()).unwrap();
    assert_eq!(w.t_over_c, t);
    assert_eq!(w.sweep.len(), mesh.strips.len());
    for (j, s) in mesh.strips.iter().enumerate() {
        assert_eq!(w.sweep[j].to_bits(), quarter_chord_sweep(s).to_bits());
    }
    let wave = |j: usize, cl: f64, m: f64| {
        lock_wave_drag(m, critical_mach(cl, t[j], w.sweep[j], KAPPA_CONVENTIONAL))
    };
    for j in [0, 5, 25, 30] {
        for &cl in &[0.0, 0.4, 0.9, 1.3] {
            for &m in &[0.3, 0.6, 0.7, 0.8] {
                let (cd, slope) = w.at(j, cl, m);
                assert_eq!(cd.to_bits(), wave(j, cl, m).to_bits(), "{j} {cl} {m}");
                if cd == 0.0 {
                    assert_eq!(slope.to_bits(), 0.0f64.to_bits());
                    continue;
                }
                let h = 1e-6;
                let fd = (wave(j, cl + h, m) - wave(j, cl - h, m)) / (2.0 * h);
                assert!(
                    (slope - fd).abs() <= 1e-6 * fd.abs(),
                    "{j} {cl} {m}: {slope} {fd}"
                );
                let p = SectionPolar {
                    cd: 0.01,
                    cm: -0.05,
                    dcd_dcl: 0.02,
                    dcm_dcl: 0.003,
                    clamped: Default::default(),
                };
                let q = w.add(j, cl, m, p);
                assert_eq!(q.cd.to_bits(), (0.01 + cd).to_bits());
                assert_eq!(q.dcd_dcl.to_bits(), (0.02 + slope).to_bits());
                assert_eq!(q.cm.to_bits(), p.cm.to_bits());
                assert_eq!(q.dcm_dcl.to_bits(), p.dcm_dcl.to_bits());
            }
        }
    }
}

#[test]
fn polar_solve_below_and_above() {
    use volar_aero::polar::{read_side_file, solve_with_span_polars_clamps};
    let (file, mesh) = test_avl();
    let data = workspace_root().join("tests/data/polars");
    let text = std::fs::read_to_string(data.join("test.polars")).unwrap();
    let plain = read_side_file(&text, &file, &data).unwrap();
    let mut waved = plain.clone();
    waved.wave_drag = Some(WaveDrag::new(&file, &mesh, &runs_dir(), KAPPA_CONVENTIONAL).unwrap());
    let reynolds = vec![2.0e6; mesh.strips.len()];
    let deldes = vec![0.0; file.design_names().len()];
    for (mach, changes) in [(0.3, false), (0.75, true)] {
        let point = volar_aero::exec::OperatingPoint {
            alpha: 4f64.to_radians(),
            beta: 0.0,
            wrot: volar_geom::vec::Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach,
            xyz_ref: [0.5, 0.0, 0.0],
            cdref: 0.0,
        };
        let prep =
            volar_aero::Prepared::new(&file, &mesh, mach, point.xyz_ref, point.xyz_ref).unwrap();
        let solve = |p: &volar_aero::polar::SpanPolars| {
            solve_with_span_polars_clamps(&prep, &file, &mesh, &point, &deldes, Some(p), &reynolds)
                .unwrap()
                .0
        };
        let (a, b) = (solve(&plain), solve(&waved));
        if changes {
            assert!(b.strip_cdv.iter().sum::<f64>() > a.strip_cdv.iter().sum::<f64>());
            for (x, y) in a.strip_cdv.iter().zip(&b.strip_cdv) {
                assert!(y >= x, "{x} {y}");
            }
        } else {
            for (x, y) in a.strip_cdv.iter().zip(&b.strip_cdv) {
                assert_eq!(x.to_bits(), y.to_bits());
            }
        }
    }
}
