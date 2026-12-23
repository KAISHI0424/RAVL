//! T077: the solver dumps `reference/outputs/<case>/solver.txt` (AVL 3.52's
//! normalwash AIC matrix before `LUDCMP` and `GUCALC`'s unit solutions) are
//! checked against the geometry VOLAR builds for the same file:
//!
//! - the header carries the file's Mach number, `BETM = sqrt(1 - M^2)` and
//!   the file's moment reference point;
//! - `LVNC` is false exactly at the trailing-edge vortex of every strip on
//!   a surface that sheds no wake, and those rows are AVL's
//!   `sum(Gamma) = 0` rows (ones on the strip, zeros elsewhere);
//! - every printed row adds up, in order, to the dump's row sum bit for bit,
//!   and its diagonal entry is the dump's diagonal;
//! - for the samples without bodies, the unit solutions solve the printed
//!   rows: `sum_j AIC(i,j) GAM(j,u)` equals `GUCALC`'s right-hand side
//!   (`-ENC . (unit freestream)` and `-ENC . (r x unit rotation)` about
//!   `XYZREF`, zero on the no-wake rows) to 1e-12 of the row's size.

use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, reference_solver, runs_dir, solver_rows};

fn file_and_mesh(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

/// The rows AVL's SETUP turns into `sum(Gamma) = 0` rows: the last vortex
/// of each strip on a surface that sheds no wake (0-based), with the
/// strip's first vortex.
fn no_wake_rows(m: &Mesh) -> Vec<(usize, usize)> {
    let mut rows = Vec::new();
    for s in m.surfaces.iter().filter(|s| !s.sheds_wake) {
        for st in &m.strips[s.first_strip..s.first_strip + s.n_span] {
            rows.push((st.first_vortex + st.n_vortices - 1, st.first_vortex));
        }
    }
    rows
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// GUCALC's right-hand side for unit solution `u` (0..6) at vortex `i`.
fn rhs(m: &Mesh, lvnc: bool, i: usize, u: usize, xyzref: [f64; 3]) -> f64 {
    if !lvnc {
        return 0.0;
    }
    let v = &m.vortices[i];
    let mut unit = [0.0; 3];
    if v.sees_freestream {
        unit[u % 3] = 1.0;
    }
    let unit = Vec3::new(unit[0], unit[1], unit[2]);
    let vel = if u < 3 {
        unit
    } else {
        let r = v.control_point - Vec3::new(xyzref[0], xyzref[1], xyzref[2]);
        r.cross(unit)
    };
    -dot(v.normal_control, vel)
}

#[test]
fn every_solver_dump_matches_its_geometry() {
    let mut no_wake_total = 0;
    let mut residuals = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = file_and_mesh(case);
        let n = m.vortices.len();
        assert_eq!((d.nvor, d.nbody), (n, m.bodies.len()), "{case}: counts");
        assert_eq!(d.mach, file.header.mach, "{case}: MACH");
        assert_eq!(d.betm, (1.0 - d.mach * d.mach).sqrt(), "{case}: BETM");
        assert_eq!(d.xyzref, file.header.xyz_ref, "{case}: XYZREF");

        // LVNC and the no-wake rows.
        let nw = no_wake_rows(&m);
        let mut lvnc = vec![true; n];
        for &(i, _) in &nw {
            lvnc[i] = false;
        }
        assert_eq!(d.lvnc, lvnc, "{case}: LVNC");
        for &(i, first) in &nw {
            assert_eq!(
                d.row_sums[i],
                (i + 1 - first) as f64,
                "{case}: row {}",
                i + 1
            );
            assert_eq!(d.diagonal[i], 1.0, "{case}: row {}", i + 1);
        }
        no_wake_total += nw.len();

        // The printed rows.
        assert_eq!(
            d.rows.iter().map(|r| r.0).collect::<Vec<_>>(),
            solver_rows(n),
            "{case}"
        );
        for (i1, row) in &d.rows {
            let i = i1 - 1;
            let sum = row.iter().fold(0.0, |s, a| s + a);
            assert_eq!(
                sum.to_bits(),
                d.row_sums[i].to_bits(),
                "{case}: row {i1} sum"
            );
            assert_eq!(
                row[i].to_bits(),
                d.diagonal[i].to_bits(),
                "{case}: row {i1}"
            );
            if let Some(&(_, first)) = nw.iter().find(|r| r.0 == i) {
                for (j, a) in row.iter().enumerate() {
                    let want = if (first..=i).contains(&j) { 1.0 } else { 0.0 };
                    assert_eq!(*a, want, "{case}: no-wake row {i1}, column {}", j + 1);
                }
            }
            if d.nbody > 0 {
                continue;
            }
            for u in 0..6 {
                let b = rhs(&m, d.lvnc[i], i, u, d.xyzref);
                let (mut ax, mut size) = (0.0, b.abs());
                for (a, g) in row.iter().zip(&d.gam) {
                    ax += a * g[u];
                    size += (a * g[u]).abs();
                }
                assert!(
                    (ax - b).abs() <= 1e-12 * size.max(1e-300),
                    "{case}: row {i1}, unit solution {u}: {ax:e} vs {b:e}"
                );
                residuals += 1;
            }
        }
        assert!(d.gam.iter().flatten().all(|g| g.is_finite()), "{case}: GAM");
        assert!(d.gam.iter().any(|g| g[2] != 0.0), "{case}: GAM w");
    }
    // b737's fuselage-like surfaces shed no wake; the other samples all do.
    assert_eq!(no_wake_total, 5);
    // 56 rows of plane, 38 of vanilla, 41 of b737 and 33 of testdes, six
    // unit solutions each (bd and supra have bodies).
    assert_eq!(residuals, (56 + 38 + 41 + 33) * 6);
}

/// A changed AIC entry, row sum or circulation fails the checks above
/// (mutation check of the test itself, on plane's full matrix).
#[test]
fn the_checks_catch_a_changed_value() {
    let d = reference_solver("plane").unwrap();
    let (_, m) = file_and_mesh("plane");
    let solves = |rows: &[(usize, Vec<f64>)], gam: &[[f64; 6]]| {
        rows.iter().all(|(i1, row)| {
            (0..6).all(|u| {
                let b = rhs(&m, true, i1 - 1, u, d.xyzref);
                let (mut ax, mut size) = (0.0, b.abs());
                for (a, g) in row.iter().zip(gam) {
                    ax += a * g[u];
                    size += (a * g[u]).abs();
                }
                (ax - b).abs() <= 1e-12 * size.max(1e-300)
            })
        })
    };
    assert!(solves(&d.rows, &d.gam));
    let mut rows = d.rows.clone();
    rows[7].1[11] *= 1.0 + 1e-9;
    assert!(!solves(&rows, &d.gam));
    let mut gam = d.gam.clone();
    gam[20][4] *= 1.0 + 1e-9;
    assert!(!solves(&d.rows, &gam));
}

/// T317: AERO's force rows. Every dump has one `FSTRIP` row per strip and
/// one `FSURF` row per surface of VOLAR's mesh (images included), all
/// finite, and each strip's stability-axis values are SFFORC's rotation of
/// its body-axis force by the state's alpha: `CDSTRP = CFX cos a + CFZ sin
/// a`, `CYSTRP = CFY`, `CLSTRP = -CFX sin a + CFZ cos a` (bit for bit on
/// Linux; none of the six samples has viscous polars).
#[test]
fn force_rows_have_one_row_per_strip_and_surface() {
    let mut strips = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (_, m) = file_and_mesh(case);
        assert_eq!(d.strip_forces.len(), m.strips.len(), "{case}: strips");
        assert_eq!(d.surface_forces.len(), m.surfaces.len(), "{case}: surfaces");
        let alpha = d.state.unwrap().alpha;
        let (sina, cosa) = (alpha.sin(), alpha.cos());
        for (j, f) in d.strip_forces.iter().chain(&d.surface_forces).enumerate() {
            let all = f.cf.iter().chain(&f.cm).chain([&f.cl, &f.cd, &f.cy]);
            assert!(all.into_iter().all(|x| x.is_finite()), "{case}: row {j}");
        }
        for (j, f) in d.strip_forces.iter().enumerate() {
            let [cfx, cfy, cfz] = f.cf;
            let pairs = [
                ("CD", f.cd, cfx * cosa + cfz * sina),
                ("CY", f.cy, cfy),
                ("CL", f.cl, -cfx * sina + cfz * cosa),
            ];
            for (what, avl, ours) in pairs {
                let ok = if volar_testdata::GLIBC_MATH {
                    avl.to_bits() == ours.to_bits()
                } else {
                    (avl - ours).abs() <= 1e-15 * (cfx.abs() + cfz.abs())
                };
                assert!(ok, "{case}: strip {}: {what} {avl:e} vs {ours:e}", j + 1);
            }
            strips += 1;
        }
        // Lift is not zero everywhere.
        assert!(d.surface_forces.iter().any(|f| f.cl.abs() > 1e-3), "{case}");
    }
    // vanilla 41, plane 56, bd 83, b737 137, testdes 16, supra 88 strips.
    assert_eq!(strips, 41 + 56 + 83 + 137 + 16 + 88);
}

/// The samples with no image plane and no reference drag.
const EXACT_TOTALS: [&str; 3] = ["vanilla", "plane", "b737"];

/// T324: BDFORC's and AERO's rows. One FBODY row per body and a DCPB row
/// for the first node of every body segment; the totals have one row per
/// unit, control and design variable; BTOTU only with bodies. Without
/// bodies, image planes or a reference drag, AERO's totals are the
/// surfaces' sums in surface order, bit for bit (the samples with bodies
/// all have an image plane or a reference drag).
#[test]
fn body_and_total_rows() {
    let mut exact = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = file_and_mesh(case);
        assert_eq!(d.body_forces.len(), m.bodies.len(), "{case}");
        let segments: usize = m.bodies.iter().map(|b| b.n_nodes - 1).sum();
        assert_eq!(d.body_dcp.len(), segments, "{case}");
        for (b, body) in m.bodies.iter().enumerate() {
            let rows: Vec<_> = d.body_dcp.iter().filter(|r| r.0 == b + 1).collect();
            let want: Vec<_> = (0..body.n_nodes - 1)
                .map(|i| body.first_node + i + 1)
                .collect();
            assert_eq!(rows.iter().map(|r| r.1).collect::<Vec<_>>(), want, "{case}");
        }
        let t = d.total.unwrap();
        assert_eq!(
            (d.total_u.len(), d.total_d.len(), d.total_g.len()),
            (6, d.ncontrol, d.ndesign),
            "{case}"
        );
        let b6 = if m.bodies.is_empty() { 0 } else { 6 };
        assert_eq!(d.body_total_u.len(), b6, "{case}");
        assert_eq!(t.cdv, 0.0, "{case}: no viscous drag");
        let plain = file.header.iysym == 0 && file.header.cdp_used() == 0.0;
        if !plain {
            continue;
        }
        let rows = d.surface_forces.iter().chain(&d.body_forces);
        let mut sum = [0.0f64; 9];
        for r in rows {
            let v = [
                r.cf[0], r.cf[1], r.cf[2], r.cm[0], r.cm[1], r.cm[2], r.cl, r.cd, r.cy,
            ];
            for (a, b) in sum.iter_mut().zip(v) {
                *a += b;
            }
        }
        let f = t.force;
        let got = [
            f.cf[0], f.cf[1], f.cf[2], f.cm[0], f.cm[1], f.cm[2], f.cl, f.cd, f.cy,
        ];
        assert_eq!(got.map(f64::to_bits), sum.map(f64::to_bits), "{case}");
        assert!(EXACT_TOTALS.contains(&case), "{case}");
        exact += 1;
    }
    assert_eq!(exact, EXACT_TOTALS.len());
}
