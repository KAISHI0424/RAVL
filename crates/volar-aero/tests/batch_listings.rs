//! T997: one MRF file per state of a batch. On b737 and supra, a 48-state
//! `solve_batch` gives FT and ST files equal to the single-state writer's
//! bit for bit, in order; a failed state gives `None` and leaves the
//! others; FSB is refused. Release builds assert that writing the 48 FT
//! files costs less than the batch's own solve (best of three).

mod common;

use common::load_case;
use volar_aero::listings::{Listing, NoMrfFile, SolvedState, batch_mrf};
use volar_aero::{AxisOptions, OperatingPoint, Prepared};
use volar_geom::Vec3;

fn grid(case: &volar_io::case::Case, n_controls: usize) -> Vec<OperatingPoint> {
    let h = &case.avl.header;
    let mut out = Vec::new();
    for i in 0..4u32 {
        for j in 0..3u32 {
            for k in 0..4u32 {
                out.push(OperatingPoint {
                    alpha: (-3.0 + 3.0 * f64::from(i)).to_radians(),
                    beta: (-4.0 + 4.0 * f64::from(j)).to_radians(),
                    wrot: Vec3::new(0.01 * f64::from(k), 0.0, -0.005 * f64::from(k)),
                    delcon: (0..n_controls)
                        .map(|n| (k as usize + n) as f64 - 1.5)
                        .collect(),
                    mach: h.mach,
                    xyz_ref: h.xyz_ref,
                    cdref: h.cdp_used(),
                });
            }
        }
    }
    out
}

#[test]
fn batch_files_equal_single_state_files() {
    for name in ["b737", "supra"] {
        let (case, mesh) = load_case(name);
        let h = &case.avl.header;
        let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
        let deldes = vec![0.2; mesh.n_designs];
        let mut points = grid(&case, mesh.n_controls);
        assert_eq!(points.len(), 48);
        // One state that cannot be solved.
        points[7].delcon.push(1.0);
        let sols = prep.solve_batch(&case.avl, &mesh, &points, &deldes);
        let axes = AxisOptions::default();
        for which in [Listing::Ft, Listing::St] {
            let files = batch_mrf(&case, &mesh, &points, &sols, 0, axes, which).unwrap();
            assert_eq!(files.len(), 48);
            for (k, (file, (p, sol))) in files.iter().zip(points.iter().zip(&sols)).enumerate() {
                let what = format!("{name} {which:?} state {k}");
                match sol {
                    Err(_) => {
                        assert_eq!(k, 7, "{what}");
                        assert!(file.is_none(), "{what}");
                    }
                    Ok(solution) => {
                        let single = SolvedState {
                            case: &case,
                            mesh: &mesh,
                            point: p,
                            solution,
                            run_case: 0,
                            axes,
                        }
                        .mrf(which)
                        .unwrap();
                        assert_eq!(file.as_deref(), Some(single.as_str()), "{what}");
                    }
                }
            }
            assert_ne!(files[0], files[1], "{name}: states differ");
        }
        assert_eq!(
            batch_mrf(&case, &mesh, &points, &sols, 0, axes, Listing::Fsb),
            Err(NoMrfFile(Listing::Fsb))
        );
        if name != "b737" || cfg!(debug_assertions) {
            continue;
        }
        let best = |f: &dyn Fn()| {
            (0..3)
                .map(|_| {
                    let t = std::time::Instant::now();
                    f();
                    t.elapsed()
                })
                .min()
                .unwrap()
        };
        let solve = best(&|| {
            std::hint::black_box(prep.solve_batch(&case.avl, &mesh, &points, &deldes));
        });
        let write = best(&|| {
            std::hint::black_box(
                batch_mrf(&case, &mesh, &points, &sols, 0, axes, Listing::Ft).unwrap(),
            );
        });
        eprintln!("b737 48 states: solve {solve:?}, FT files {write:?}");
        assert!(write < solve, "FT files {write:?}, solve {solve:?}");
    }
}
