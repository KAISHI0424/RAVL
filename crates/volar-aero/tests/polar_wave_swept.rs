//! T1359: Lock's wave drag with simple sweep theory (`PolarSetup::swept`).
//! Korn's equation already holds the strip's sweep, so `WaveDrag::add`
//! gets the strip's own cl (CL_LSTRP), not the swept lookup's normal cl
//! (`cl / cos^2`): on a NACA 0012 wing of 30 degrees quarter-chord sweep at
//! Mach 0.8 and a fixed state, each strip's viscous drag rises by
//! `WaveDrag::at` of its cl (from `spanload_rows`) to 1e-12, with the
//! swept setup as with the plain one, and the swept and plain rises
//! differ only through the strips' cl.

use volar_aero::compress::KAPPA_CONVENTIONAL;
use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::outsurf::spanload_rows;
use volar_aero::polar::{PolarSetup, SpanPolars, WaveDrag, solve_with_polar_setup};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_io::polar::read_polar_csv;

const CSV: &str = "re,mach,alpha,cl,cd,cm\n\
                   1e6,0,-6,-0.5,0.012,-0.02\n1e6,0,0,0.1,0.008,-0.04\n\
                   1e6,0,6,0.7,0.011,-0.05\n1e6,0,14,1.3,0.030,-0.06\n";

#[test]
fn swept_rise_is_the_law_at_the_strip_cl() {
    let x_tip = 4.0 * 30f64.to_radians().tan();
    let src = format!(
        "Swept\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n0.0\n\
         SURFACE\nWing\n4 1.0 10 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nNACA\n0012\nSECTION\n{x_tip} 4 0 1 0\nNACA\n0012\n"
    );
    let file = parse_avl(&src).unwrap();
    let dir = std::path::Path::new(".");
    let mesh = Mesh::from_avl(&file, dir, false).unwrap();
    let mach = 0.8;
    let xyz = [0.25, 0.0, 0.0];
    let point = OperatingPoint {
        alpha: 6f64.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: Vec::new(),
        mach,
        xyz_ref: xyz,
        cdref: 0.0,
    };
    let p = Prepared::new(&file, &mesh, mach, xyz, xyz).unwrap();
    let plain = SpanPolars {
        sweep_cos: None,
        karman_tsien: false,
        wave_drag: None,
        tables: vec![read_polar_csv(CSV).unwrap()],
        sections: vec![vec![Some(0); 2]],
    };
    let w = WaveDrag::new(&file, &mesh, dir, KAPPA_CONVENTIONAL).unwrap();
    assert!(w.t_over_c.iter().all(|t| (t - 0.12).abs() < 2e-3));
    let mut waved = plain.clone();
    waved.wave_drag = Some(w.clone());
    let re = vec![1e6; mesh.strips.len()];
    let mut rises = Vec::new();
    for swept in [false, true] {
        let (mut sp, mut sw) = (
            PolarSetup::new(&plain, &file).unwrap(),
            PolarSetup::new(&waved, &file).unwrap(),
        );
        if swept {
            sp = sp.swept(&mesh);
            sw = sw.swept(&mesh);
        }
        let a = solve_with_polar_setup(&p, &file, &mesh, &point, &[], Some(&sp), &re).unwrap();
        let b = solve_with_polar_setup(&p, &file, &mesh, &point, &[], Some(&sw), &re).unwrap();
        let cl: Vec<f64> = spanload_rows(&mesh, &a, xyz).iter().map(|r| r.cl).collect();
        let mut past = 0;
        let mut rise = Vec::new();
        for (j, &clj) in cl.iter().enumerate() {
            let r = b.strip_cdv[j] - a.strip_cdv[j];
            let (law, _) = w.at(j, clj, mach);
            assert!(
                (r - law).abs() <= 1e-12,
                "swept {swept} strip {j}: {r} {law}"
            );
            if law > 0.0 {
                past += 1;
            }
            rise.push(r);
        }
        assert!(past > 0, "swept {swept}");
        rises.push((rise, cl));
    }
    // The swept lookups change the strips' cd, not their cl: the rises
    // agree where the cl does (a rise is a difference of two cdv values,
    // so it may differ in the last bit).
    let ((r0, c0), (r1, c1)) = (&rises[0], &rises[1]);
    for j in 0..r0.len() {
        if c0[j] == c1[j] {
            assert!(
                (r0[j] - r1[j]).abs() <= 1e-15,
                "strip {j}: {} {}",
                r0[j],
                r1[j]
            );
        }
    }
}
