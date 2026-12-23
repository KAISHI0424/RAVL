//! T786: OPER's `O` menu `S` item. AVL stores the typed chordwise fraction
//! of the strips' spanwise axis (`SAXFR`, clamped to [0, 1]), runs `ENCALC`
//! again and resets nothing, so the next `X` keeps the influence matrices
//! and unit solutions built for the old axes. Recorded sessions (plain AVL
//! 3.52, `tests/data/spanaxis/`, see its README):
//!
//! - `supra-s.log` and `b737-s.log` (`swept-s.keys`): run case 1 executed,
//!   `FT` and `FS` printed, then `o`, `s 0.5`, and run case 1 executed and
//!   printed again. The totals print the same digits (the axis enters no
//!   total of these samples); the strips' `cl_norm` column moves on the
//!   swept or tapered strips (62 of supra's 88, 92 of b737's 137), since
//!   `VPERP` is taken normal to the moved axis.
//! - `vanilla-clamp.log` (`clamp-s.keys`): the menu after `s` with -1, 2,
//!   NaN of each sign, the infinities and 0.75.
//!
//! VOLAR builds the mesh with the axis moved
//! (`Mesh::from_avl_with_span_axis`) and keeps the session's setup for it
//! (`Session::keep_setup_for`): every number of both `FS` listings but the
//! centre of pressure (noise over noise on some strips, see
//! `outstrp_text.rs`) and every line of both `FT` listings equal AVL's
//! printed digits, apart from the sign of a printed zero.

mod common;

use std::sync::Arc;

use common::{load_case, unsigned_zeros};
use volar_aero::listings::{Listing, SolvedState};
use volar_aero::{
    AxisOptions, RunConstraints, Session, TRIM_ITERATIONS, Trimmed, case_constraints,
};
use volar_geom::mesh::Mesh;
use volar_geom::normals::{SAXFR, clamp_span_axis};
use volar_io::case::Case;
use volar_testdata::{runs_dir, workspace_root};

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join(format!("tests/data/spanaxis/{name}")))
        .unwrap()
        .replace("\r\n", "\n")
}

fn run_case(case: &Case, mesh: &Mesh) -> RunConstraints {
    case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap()
}

fn exec(session: &mut Session, case: &Case, mesh: &Mesh, run: &RunConstraints) -> Trimmed {
    session
        .exec(
            &case.avl,
            mesh,
            run,
            &vec![0.0; mesh.n_designs],
            TRIM_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap()
}

fn text(case: &Case, mesh: &Mesh, t: &Trimmed, which: Listing) -> String {
    SolvedState {
        case,
        mesh,
        point: &t.point,
        solution: &t.solution,
        run_case: 0,
        axes: AxisOptions::default(),
    }
    .text(which)
}

/// The log's blocks that start with `head`, each up to the next prompt.
fn blocks(log: &str, head: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = log.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.contains(head) {
            out.push(
                lines[i..]
                    .iter()
                    .skip(1)
                    .take_while(|l| {
                        !l.contains("OPER (case")
                            && !l.contains("Enter filename")
                            && !l.starts_with(" -----------")
                    })
                    .map(|l| l.trim_end().to_string())
                    .collect(),
            );
        }
    }
    out
}

/// The strip rows of an `FS` listing: their 14 numbers before the
/// centre of pressure, as printed (zeros unsigned).
fn strip_rows(lines: &[String]) -> Vec<Vec<String>> {
    lines
        .iter()
        .map(|l| l.split_whitespace().collect::<Vec<_>>())
        .filter(|t| t.len() == 15 && t[0].parse::<usize>().is_ok())
        .map(|t| {
            t[..14]
                .iter()
                .map(|x| unsigned_zeros(x).trim().to_string())
                .collect()
        })
        .collect()
}

const FS_HEAD: &str = "Surface and Strip Forces by surface";
const FT_HEAD: &str = "Vortex Lattice Output -- Total Forces";

/// Column of `cl_norm` in a strip row.
const CL_NORM: usize = 8;

/// VOLAR against one recorded session; returns (strip rows compared, rows
/// whose `cl_norm` the axis moved).
fn replay(sample: &str) -> (usize, usize) {
    let log = read(&format!("{sample}-s.log"));
    let (avl_fs, avl_ft) = (blocks(&log, FS_HEAD), blocks(&log, FT_HEAD));
    // FT is printed by each X and by each FT command.
    assert_eq!((avl_fs.len(), avl_ft.len()), (2, 4), "{sample}");
    assert_eq!(
        (&avl_ft[0], &avl_ft[2]),
        (&avl_ft[1], &avl_ft[3]),
        "{sample}"
    );
    let (case, mesh) = load_case(sample);
    let latin1 = false;
    let moved = Mesh::from_avl_with_span_axis(&case.avl, &runs_dir(), latin1, 0.5).unwrap();
    assert_eq!(
        Mesh::from_avl_with_span_axis(&case.avl, &runs_dir(), latin1, SAXFR).unwrap(),
        mesh
    );
    let run = run_case(&case, &mesh);
    let mut session = Session::new();
    let t1 = exec(&mut session, &case, &mesh, &run);
    // The setup is kept, not rebuilt: no other handle holds it, so it is
    // the same allocation before and after.
    let before = Arc::as_ptr(&session.kept_setup().unwrap());
    session.keep_setup_for(&moved);
    let t2 = exec(&mut session, &case, &moved, &run);
    assert_eq!(
        Arc::as_ptr(&session.kept_setup().unwrap()),
        before,
        "{sample}"
    );

    let mut moved_rows = 0;
    let mut rows = 0;
    for (k, (m, t)) in [(&mesh, &t1), (&moved, &t2)].into_iter().enumerate() {
        let ours_ft: Vec<String> = text(&case, m, t, Listing::Ft)
            .lines()
            .map(|l| unsigned_zeros(l.trim_end()))
            .collect();
        let avl_ft: Vec<String> = avl_ft[2 * k].iter().map(|l| unsigned_zeros(l)).collect();
        for l in &avl_ft {
            // The numbers (the run case's title line is the session's).
            if l.contains(" = ") && !l.contains("Operation of run case") {
                assert!(ours_ft.contains(l), "{sample} FT {}: {l:?} missing", k + 1);
            }
        }
        let ours = strip_rows(
            &text(&case, m, t, Listing::Fs)
                .lines()
                .map(str::to_string)
                .collect::<Vec<_>>(),
        );
        let theirs = strip_rows(&avl_fs[k]);
        assert_eq!(ours.len(), theirs.len(), "{sample} FS {}", k + 1);
        for (o, a) in ours.iter().zip(&theirs) {
            assert_eq!(o, a, "{sample} FS {}", k + 1);
        }
        rows += ours.len();
    }
    let (first, second) = (strip_rows(&avl_fs[0]), strip_rows(&avl_fs[1]));
    for (a, b) in first.iter().zip(&second) {
        for (c, (x, y)) in a.iter().zip(b).enumerate() {
            if x != y {
                assert_eq!(c, CL_NORM, "{sample}: the axis moved column {c}");
            }
        }
        moved_rows += usize::from(a[CL_NORM] != b[CL_NORM]);
    }
    (rows, moved_rows)
}

#[test]
fn the_recorded_sessions_move_the_axis() {
    assert_eq!(
        read("swept-s.keys"),
        "oper\nx\nft\n\nfs\n\no\ns 0.5\n\nx\nft\n\nfs\n\n\nquit\n"
    );
    for sample in ["supra", "b737"] {
        let axes: Vec<String> = read(&format!("{sample}-s.log"))
            .lines()
            .filter(|l| l.contains("S pan axis x/c:"))
            .map(|l| l.trim().to_string())
            .collect();
        assert_eq!(
            axes,
            ["S pan axis x/c:      0.2500", "S pan axis x/c:      0.5000"],
            "{sample}"
        );
    }
}

#[test]
fn supra_strips_follow_avl_after_the_s_item() {
    assert_eq!(replay("supra"), (176, 62));
}

#[test]
fn b737_strips_follow_avl_after_the_s_item() {
    assert_eq!(replay("b737"), (274, 92));
}

#[test]
fn a_fresh_setup_would_give_the_same_strips() {
    // AVL keeps the setup; on these samples every strip's bound legs are
    // parallel in the y-z plane, so the normals and with them the
    // influence matrices do not move, and a fresh setup agrees.
    let (case, _) = load_case("supra");
    let moved = Mesh::from_avl_with_span_axis(&case.avl, &runs_dir(), false, 0.5).unwrap();
    let run = run_case(&case, &moved);
    let mut kept = Session::new();
    let (_, mesh) = load_case("supra");
    exec(&mut kept, &case, &mesh, &run);
    kept.keep_setup_for(&moved);
    let a = exec(&mut kept, &case, &moved, &run);
    let mut fresh = Session::new();
    exec(&mut fresh, &case, &mesh, &run);
    let b = exec(&mut fresh, &case, &moved, &run);
    for (v, w) in moved.vortices.iter().zip(&mesh.vortices) {
        assert_eq!(v.normal_control, w.normal_control);
    }
    assert!(a.solution == b.solution);
}

#[test]
fn the_axis_is_clamped_as_avl_does() {
    assert_eq!(
        read("clamp-s.keys"),
        "oper\no\ns -1\ns 2\ns nan\ns -nan\ns inf\ns -inf\ns 0.75\n\n\nquit\n"
    );
    let printed: Vec<f64> = read("vanilla-clamp.log")
        .lines()
        .filter_map(|l| l.trim().strip_prefix("S pan axis x/c:"))
        .map(|v| v.trim().parse().unwrap())
        .collect();
    let typed = [
        -1.0,
        2.0,
        f64::NAN,
        -f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.75,
    ];
    let mut want = vec![SAXFR];
    want.extend(typed.iter().map(|&x| clamp_span_axis(x)));
    assert_eq!(printed, want);
    // Every value stays in [0, 1].
    for x in [-1e300, -0.0, 1e-300, 0.5, 1.0 - 1e-16, 7.0] {
        let c = clamp_span_axis(x);
        assert!((0.0..=1.0).contains(&c), "{x}: {c}");
    }
    assert_eq!(clamp_span_axis(0.3).to_bits(), 0.3f64.to_bits());
}

#[test]
fn the_axis_changes_the_strip_axes_only() {
    // Moving the axis changes each strip's ESS and reference point where
    // its leading and trailing bound legs differ, and nothing else of the
    // mesh on a sample whose strips are flat in y-z.
    let (case, mesh) = load_case("b737");
    let moved = Mesh::from_avl_with_span_axis(&case.avl, &runs_dir(), false, 0.5).unwrap();
    assert_eq!(moved.vortices, mesh.vortices);
    let changed = moved
        .strips
        .iter()
        .zip(&mesh.strips)
        .filter(|(a, b)| a != b)
        .count();
    assert!(changed > 0);
    // At 0 the axis is the leading vortex's own bound leg.
    let le = Mesh::from_avl_with_span_axis(&case.avl, &runs_dir(), false, 0.0).unwrap();
    for s in &le.strips {
        let v = &le.vortices[s.first_vortex];
        let d = v.right - v.left;
        let n = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
        let e = s.spanwise;
        assert!(((e.x - d.x / n).abs() + (e.y - d.y / n).abs() + (e.z - d.z / n).abs()) < 1e-15);
    }
}
