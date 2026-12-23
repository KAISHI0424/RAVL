//! T1425: `volar_aero::polar::wave_drag_share` (T1371) on test.avl with
//! tests/data/polars' test.polars at Mach 0.7 with the Karman-Tsien rule
//! and Lock's wave drag (kappa 0.87), at a fixed state (alpha 4):
//!
//! - it equals the rise of CDvis (the surfaces' `surface_cdv` summed) of
//!   `solve_with_span_polars_clamps` with the wave drag over the same
//!   solve without it, to 1e-12 of the rise, and the rise is not zero;
//! - it is exactly 0 without polars and without a wave drag;
//! - a Reynolds list of the wrong length is refused with `StripCount`;
//! - (T1426) on b737's swept wing (every wing section with root.csv,
//!   tests/data/polars-b737) at Mach 0.78, alpha 2, kappa 0.95 it is the
//!   CDvis rise to 1e-12 of it too;
//! - (T1427) `PolarSession::wave_drag_share` on test.avl at Mach 0.7 (each
//!   strip's own Reynolds and Mach number), with and without simple sweep
//!   theory (`PolarSession::swept`), is the rise of `PolarSession::solve`'s
//!   CDvis to 1e-12 of it, and the swept and plain shares differ.

use volar_aero::compress::KAPPA_CONVENTIONAL;
use volar_aero::polar::{
    PolarSession, PolarSolveError, SpanPolars, StripConditions, WaveDrag, read_side_file,
    solve_with_span_polars_clamps, wave_drag_share,
};
use volar_geom::mesh::Mesh;
use volar_testdata::{runs_dir, workspace_root};

#[test]
fn share_is_the_cdvis_rise() {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let data = workspace_root().join("tests/data/polars");
    let text = std::fs::read_to_string(data.join("test.polars")).unwrap();
    let mut plain: SpanPolars = read_side_file(&text, &file, &data).unwrap();
    plain.karman_tsien = true;
    let mut waved = plain.clone();
    waved.wave_drag = Some(WaveDrag::new(&file, &mesh, &dir, KAPPA_CONVENTIONAL).unwrap());
    let reynolds = vec![2.0e6; mesh.strips.len()];
    let deldes = vec![0.0; file.design_names().len()];
    let point = volar_aero::exec::OperatingPoint {
        alpha: 4f64.to_radians(),
        beta: 0.0,
        wrot: volar_geom::vec::Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.7,
        xyz_ref: [0.5, 0.0, 0.0],
        cdref: 0.0,
    };
    let prep =
        volar_aero::Prepared::new(&file, &mesh, point.mach, point.xyz_ref, point.xyz_ref).unwrap();
    let cdvis = |p: &SpanPolars| -> f64 {
        solve_with_span_polars_clamps(&prep, &file, &mesh, &point, &deldes, Some(p), &reynolds)
            .unwrap()
            .0
            .surface_cdv
            .iter()
            .sum()
    };
    let rise = cdvis(&waved) - cdvis(&plain);
    assert!(rise > 0.0, "{rise}");
    let share = |p: Option<&SpanPolars>, re: &[f64]| {
        wave_drag_share(&prep, &file, &mesh, &point, &deldes, p, re)
    };
    let s = share(Some(&waved), &reynolds).unwrap();
    assert!((s - rise).abs() <= 1e-12 * rise, "{s} {rise}");
    assert_eq!(share(None, &reynolds).unwrap().to_bits(), 0.0f64.to_bits());
    assert_eq!(
        share(Some(&plain), &reynolds).unwrap().to_bits(),
        0.0f64.to_bits()
    );
    let short = &reynolds[1..];
    assert!(matches!(
        share(Some(&waved), short),
        Err(PolarSolveError::StripCount { strips, reynolds })
            if strips == mesh.strips.len() && reynolds == mesh.strips.len() - 1
    ));
}

#[test]
fn b737_share_is_the_cdvis_rise() {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("b737.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let text = std::fs::read_to_string(workspace_root().join("tests/data/polars-b737/b737.polars"))
        .unwrap();
    let data = workspace_root().join("tests/data/polars");
    let mut plain: SpanPolars = read_side_file(&text, &file, &data).unwrap();
    plain.karman_tsien = true;
    let mut waved = plain.clone();
    waved.wave_drag = Some(WaveDrag::new(&file, &mesh, &dir, 0.95).unwrap());
    let reynolds = vec![2.0e7; mesh.strips.len()];
    let deldes = vec![0.0; file.design_names().len()];
    let point = volar_aero::exec::OperatingPoint {
        alpha: 2f64.to_radians(),
        beta: 0.0,
        wrot: volar_geom::vec::Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.78,
        xyz_ref: file.header.xyz_ref,
        cdref: 0.0,
    };
    let prep =
        volar_aero::Prepared::new(&file, &mesh, point.mach, point.xyz_ref, point.xyz_ref).unwrap();
    let cdvis = |p: &SpanPolars| -> f64 {
        solve_with_span_polars_clamps(&prep, &file, &mesh, &point, &deldes, Some(p), &reynolds)
            .unwrap()
            .0
            .surface_cdv
            .iter()
            .sum()
    };
    let rise = cdvis(&waved) - cdvis(&plain);
    assert!(rise > 0.0, "{rise}");
    let s = wave_drag_share(
        &prep,
        &file,
        &mesh,
        &point,
        &deldes,
        Some(&waved),
        &reynolds,
    )
    .unwrap();
    assert!((s - rise).abs() <= 1e-12 * rise, "{s} {rise}");
}

#[test]
fn session_share_is_the_cdvis_rise() {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let data = workspace_root().join("tests/data/polars");
    let text = std::fs::read_to_string(data.join("test.polars")).unwrap();
    let mut plain: SpanPolars = read_side_file(&text, &file, &data).unwrap();
    plain.karman_tsien = true;
    let mut waved = plain.clone();
    waved.wave_drag = Some(WaveDrag::new(&file, &mesh, &dir, KAPPA_CONVENTIONAL).unwrap());
    let n = mesh.strips.len();
    let conditions = || StripConditions {
        reynolds: (0..n).map(|j| 1.0e6 + 1.0e4 * j as f64).collect(),
        mach: vec![0.7; n],
    };
    let point = volar_aero::exec::OperatingPoint {
        alpha: 4f64.to_radians(),
        beta: 0.0,
        wrot: volar_geom::vec::Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: 0.7,
        xyz_ref: [0.5, 0.0, 0.0],
        cdref: 0.0,
    };
    let deldes = vec![0.0; file.design_names().len()];
    let prep =
        volar_aero::Prepared::new(&file, &mesh, point.mach, point.xyz_ref, point.xyz_ref).unwrap();
    let mut shares = Vec::new();
    for swept in [false, true] {
        let session = |p: &SpanPolars| {
            let s = PolarSession::new(p.clone(), &file, &mesh, conditions()).unwrap();
            if swept { s.swept(&mesh) } else { s }
        };
        let (a, b) = (session(&plain), session(&waved));
        let cdvis = |s: &PolarSession| -> f64 {
            s.solve(&prep, &file, &mesh, &point, &deldes)
                .unwrap()
                .surface_cdv
                .iter()
                .sum()
        };
        let rise = cdvis(&b) - cdvis(&a);
        assert!(rise > 0.0, "swept {swept}: {rise}");
        let share = b
            .wave_drag_share(&prep, &file, &mesh, &point, &deldes)
            .unwrap();
        assert!(
            (share - rise).abs() <= 1e-12 * rise,
            "swept {swept}: {share} {rise}"
        );
        let none = a
            .wave_drag_share(&prep, &file, &mesh, &point, &deldes)
            .unwrap();
        assert_eq!(none.to_bits(), 0.0f64.to_bits());
        shares.push(share);
    }
    assert_ne!(shares[0].to_bits(), shares[1].to_bits());
}
