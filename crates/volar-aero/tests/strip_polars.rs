//! T1079: each strip's polar over an alpha sweep (`strip_polars`). A b737
//! sweep of 5 alphas gives one set per strip whose cl, cd and cm are the
//! strips' values in `strip_force_blocks` (AVL's FS listing) bit for bit;
//! each set written with `write_polar_csv` reads back bit for bit; bad
//! inputs are refused with the exact message.

mod common;

use common::load_case;
use volar_aero::outsurf::strip_force_blocks;
use volar_aero::polar::strip_polars;
use volar_aero::{OperatingPoint, Prepared};
use volar_geom::Vec3;
use volar_io::polar::{read_polar_csv, write_polar_csv};

#[test]
fn b737_alpha_sweep_strip_polars() {
    let (case, mesh) = load_case("b737");
    let h = &case.avl.header;
    let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let points: Vec<OperatingPoint> = (0..5)
        .map(|i| OperatingPoint {
            alpha: (f64::from(i) * 2.5 - 2.0).to_radians(),
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach: h.mach,
            xyz_ref: h.xyz_ref,
            cdref: h.cdp_used(),
        })
        .collect();
    let sols: Vec<_> = prep
        .solve_batch(&case.avl, &mesh, &points, &[])
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let n = mesh.strips.len();
    let re: Vec<f64> = (0..n).map(|j| 1e6 + 1e3 * j as f64).collect();
    let sets = strip_polars(&mesh, &points, &sols, &re).unwrap();
    assert_eq!(sets.len(), n);
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    for (i, (pt, sol)) in points.iter().zip(&sols).enumerate() {
        let blocks = strip_force_blocks(&mesh, sol, pt.xyz_ref, 1.0);
        for b in &blocks {
            for (k, r) in b.strips.iter().enumerate() {
                let set = &sets[b.first_strip - 1 + k];
                assert_eq!(set.cl[i].to_bits(), r.cl.to_bits());
                assert_eq!(set.cd[i].to_bits(), r.cd.to_bits());
                assert_eq!(set.cm[i].to_bits(), r.cm_c4.to_bits());
                assert_eq!(set.alpha[i].to_bits(), pt.alpha.to_degrees().to_bits());
            }
        }
    }
    for (j, set) in sets.iter().enumerate() {
        assert_eq!(set.reynolds, re[j]);
        assert_eq!(set.mach, h.mach);
        assert_eq!(set.alpha.len(), 5);
        let back = read_polar_csv(&write_polar_csv(std::slice::from_ref(set))).unwrap();
        assert_eq!(back.len(), 1, "strip {j}");
        assert_eq!(bits(&back[0].alpha), bits(&set.alpha));
        assert_eq!(bits(&back[0].cl), bits(&set.cl));
        assert_eq!(bits(&back[0].cd), bits(&set.cd));
        assert_eq!(bits(&back[0].cm), bits(&set.cm));
        assert_eq!(back[0].reynolds.to_bits(), set.reynolds.to_bits());
        assert_eq!(back[0].mach.to_bits(), set.mach.to_bits());
    }
    // Lift rises with alpha on the wing's strips.
    assert!(sets[0].cl.windows(2).all(|w| w[1] > w[0]));

    // Refusals.
    let e = |pts: &[OperatingPoint], s: &[volar_aero::Solution], r: &[f64]| {
        strip_polars(&mesh, pts, s, r).unwrap_err().to_string()
    };
    assert_eq!(
        e(&points, &sols[..4], &re),
        format!(
            "5 states, 4 solutions, {n} Reynolds numbers for {n} strips: give one solution per state and one Reynolds number per strip"
        )
    );
    assert_eq!(
        e(&points, &sols, &re[1..]),
        format!(
            "5 states, 5 solutions, {} Reynolds numbers for {n} strips: give one solution per state and one Reynolds number per strip",
            n - 1
        )
    );
    assert_eq!(e(&[], &[], &re), "no states");
    let mut back = points.clone();
    back.swap(1, 2);
    assert_eq!(
        e(&back, &sols, &re),
        "state 3: alpha must increase from state to state"
    );
    let mut same = points.clone();
    same[4].alpha = same[3].alpha;
    assert_eq!(
        e(&same, &sols, &re),
        "state 5: alpha must increase from state to state"
    );
    let mut mach = points.clone();
    mach[2].mach += 0.1;
    assert_eq!(
        e(&mach, &sols, &re),
        "state 3: the Mach number differs from the first state's"
    );
}
