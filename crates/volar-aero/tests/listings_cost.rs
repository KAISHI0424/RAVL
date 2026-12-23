//! T729: writing every listing of b737's solved state costs little next
//! to the solve. Release builds assert that the eleven MRF files (all but
//! FSB) and the twelve texts are built in under 50 ms (best of five, so a
//! busy runner does not fail it); every build checks they are not empty.
//! The timing per listing is the `listings_b737` benchmark in kernels.rs.

mod common;

use common::load_case;
use volar_aero::listings::{Listing, SolvedState};
use volar_aero::{AxisOptions, OperatingPoint, solve};
use volar_geom::Vec3;

#[test]
fn all_b737_listings_are_cheap() {
    let (case, mesh) = load_case("b737");
    let h = &case.avl.header;
    let point = OperatingPoint {
        alpha: 0.06,
        beta: 0.02,
        wrot: Vec3::new(0.01, 0.0, -0.01),
        delcon: vec![0.5; mesh.n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    };
    let sol = solve(&case.avl, &mesh, &point, &[]).unwrap();
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &point,
        solution: &sol,
        run_case: 0,
        axes: AxisOptions::default(),
    };
    let all = || {
        let mut bytes = 0;
        let mut files = 0;
        for which in Listing::ALL {
            bytes += state.text(which).len();
            if which.has_mrf() {
                bytes += state.mrf(which).unwrap().len();
                files += 1;
            }
        }
        (files, bytes)
    };
    let (files, bytes) = all();
    assert_eq!(files, 11);
    assert!(bytes > 100_000, "{bytes} bytes");
    let fe = state.mrf(Listing::Fe).unwrap();
    assert!(
        fe.lines().count() > mesh.vortices.len(),
        "FE has a line per vortex"
    );
    if cfg!(debug_assertions) {
        return;
    }
    let best = (0..5)
        .map(|_| {
            let t = std::time::Instant::now();
            std::hint::black_box(all());
            t.elapsed()
        })
        .min()
        .unwrap();
    eprintln!("all listings of b737: {best:?}");
    assert!(best.as_secs_f64() < 0.050, "{best:?}");
}
