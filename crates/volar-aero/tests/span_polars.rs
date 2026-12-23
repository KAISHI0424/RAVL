//! T1030 (plan P5): polar tables blended along the span exactly as AVL
//! blends `CDCL` between sections. The strips' weights are `MAKESURF`'s
//! (checked through AVL's own blended `CDCL`: a section pair with CDmin 0
//! and 1 makes the strip's CDmin its weight, bit for bit, image strips
//! included); a blend of two constant tables equals the strip's AVL
//! polar bit for bit; a section pair with the same table gives that
//! table everywhere; a section without a polar counts as zero.

use volar_aero::polar::{SpanPolars, StripWeight, lookup, strip_lookup, strip_weights};
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_io::polar::{PolarSet, read_polar_csv};
use volar_testdata::runs_dir;

/// A tapered wing with YDUPLICATE and three sections whose CDCL CDmin is
/// `cdmin[k]`, plus a fin with two sections (no CDCL).
fn model(cdmin: [f64; 3]) -> (AvlFile, Mesh) {
    let sec = |x: f64, y: f64, c: f64, cd: f64| {
        format!("SECTION\n{x} {y} 0 {c} 0\nCDCL\n-0.5 0.03 0.1 {cd} 1.0 0.04\n")
    };
    let src = format!(
        "Blend\n0.0\n0 0 0.0\n6.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n4 1.0 13 -2.0\nYDUPLICATE\n0.0\n{}{}{}\
         SURFACE\nFin\n3 1.0 5 1.0\nSECTION\n4 0 0 0.6 0\nSECTION\n4.3 0 1.2 0.4 0\n",
        sec(0.0, 0.0, 1.0, cdmin[0]),
        sec(0.2, 1.5, 0.8, cdmin[1]),
        sec(0.5, 4.0, 0.4, cdmin[2]),
    );
    let avl = parse_avl(&src).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    (avl, mesh)
}

fn constant(cd: f64, cm: f64) -> Vec<PolarSet> {
    read_polar_csv(&format!(
        "re,mach,alpha,cl,cd,cm\n1e6,0,-5,-0.5,{cd},{cm}\n1e6,0,10,1.2,{cd},{cm}\n"
    ))
    .unwrap()
}

#[test]
fn weights_are_makesurfs_cdcl_weights() {
    // CDmin 0 then 1 then 0: on the first interval the strip's CDmin is
    // (1 - fc) 0 + fc 1 = fc, on the second (1 - fc) 1 + fc 0 = 1 - fc.
    let (avl, mesh) = model([0.0, 1.0, 0.0]);
    let w = strip_weights(&avl).unwrap();
    assert_eq!(w.len(), mesh.strips.len());
    let wing = mesh.surface_strips(0).len();
    assert_eq!(wing, 13);
    for (k, (wk, st)) in w.iter().zip(&mesh.strips).enumerate() {
        let file_surface = usize::from(st.surface >= 2);
        assert_eq!(wk.surface, file_surface, "strip {k}");
        if wk.surface == 0 {
            let want = if wk.section == 0 {
                wk.frac
            } else {
                1.0 - wk.frac
            };
            assert_eq!(st.polar[3], want, "strip {k}: {wk:?}");
            assert!(wk.section <= 1);
        }
    }
    // The image's strips (surface 1) repeat the wing's.
    assert_eq!(&w[wing..2 * wing], &w[..wing]);
    // Both intervals hold strips.
    assert!(w[..wing].iter().any(|x| x.section == 0));
    assert!(w[..wing].iter().any(|x| x.section == 1));
}

#[test]
fn blends_equal_avls_polar_blend_bit_for_bit() {
    let (avl, mesh) = model([0.0, 1.0, 0.0]);
    let w = strip_weights(&avl).unwrap();
    // Tables with cd 0, 1, 0 (as the sections' CDmin) blend like CDCL.
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![constant(0.0, 0.0), constant(1.0, 2.0)],
        sections: vec![vec![Some(0), Some(1), Some(0)], vec![None, None]],
    };
    for (wk, st) in w.iter().zip(&mesh.strips) {
        let got = strip_lookup(&polars, wk, 0.3, 1e6, 0.0);
        if wk.surface == 0 {
            let got = got.unwrap();
            assert_eq!(got.cd, st.polar[3]);
            assert_eq!(got.cm, 2.0 * st.polar[3]);
            assert!(!got.clamped.any());
        } else {
            assert_eq!(got, None, "the fin has no polar");
        }
    }
}

#[test]
fn same_table_on_both_sides_is_that_table() {
    let (avl, _) = model([0.01; 3]);
    let w = strip_weights(&avl).unwrap();
    let table = read_polar_csv(
        "re,mach,alpha,cl,cd,cm\n1e6,0,-4,-0.3,0.0093,-0.01\n1e6,0,4,0.5,0.0071,-0.03\n\
         1e6,0,10,1.1,0.0167,-0.04\n2e6,0,-4,-0.31,0.0081,-0.011\n2e6,0,10,1.15,0.015,-0.042\n",
    )
    .unwrap();
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![table.clone()],
        sections: vec![vec![Some(0); 3], vec![Some(0); 2]],
    };
    for wk in &w {
        for (cl, re) in [(0.2, 1e6), (0.77, 1.4e6), (1.3, 3e6)] {
            assert_eq!(
                strip_lookup(&polars, wk, cl, re, 0.0).unwrap(),
                lookup(&table, cl, re, 0.0)
            );
        }
    }
}

#[test]
fn a_section_without_a_polar_counts_as_zero() {
    let w = StripWeight {
        surface: 0,
        section: 0,
        frac: 0.25,
        cdcl: None,
    };
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![constant(0.02, -0.04)],
        sections: vec![vec![Some(0), None]],
    };
    let got = strip_lookup(&polars, &w, 0.0, 1e6, 0.0).unwrap();
    assert_eq!(got.cd, (1.0 - 0.25) * 0.02);
    assert_eq!(got.cm, (1.0 - 0.25) * -0.04);
    // Clamping is passed on.
    let got = strip_lookup(&polars, &w, 3.0, 1e6, 0.0).unwrap();
    assert!(got.clamped.cl);
}

#[test]
fn polar_drag_is_strip_lookup_for_the_solver() {
    use volar_aero::polar::{polar_drag, polar_moment};
    let (avl, mesh) = model([0.0, 1.0, 0.0]);
    let w = strip_weights(&avl).unwrap();
    let polars = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![constant(0.01, 0.0), constant(0.03, 0.0)],
        sections: vec![vec![Some(0), Some(1), None], vec![None, None]],
    };
    let re: Vec<f64> = (0..mesh.strips.len()).map(|j| 1e6 + j as f64).collect();
    let f = polar_drag(&polars, &w, &re, 0.0);
    let m = polar_moment(&polars, &w, &re, 0.0);
    for j in 0..mesh.strips.len() {
        let l = strip_lookup(&polars, &w[j], 0.4, re[j], 0.0);
        assert_eq!(f(j, 0.4), l.map(|p| (p.cd, p.dcd_dcl)), "strip {j}");
        assert_eq!(m(j, 0.4), l.map(|p| (p.cm, p.dcm_dcl)), "strip {j}");
    }
    assert_eq!(f(mesh.strips.len() - 1, 0.4), None, "the fin");
}
