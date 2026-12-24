//! T2791: OPER's `OB` menu where AVL has no text to compare with (the
//! recorded sessions of tests/data/offbody are replayed by
//! `crates/volar-cli/tests/replay.rs`).

mod common;

use std::path::{Path, PathBuf};

use proptest::prelude::*;
use volar_aero::obmenu::survey_menu;
use volar_aero::oper::OperStop;
use volar_aero::operx::{OperSolver, execute_all};
use volar_aero::options::OperOptions;
use volar_aero::{
    AxisOptions, MAX_POINTS, OffBodyVelocity, References, SurveyState, off_body_listing,
};
use volar_geom::Vec3;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("volar-ob-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn solver() -> OperSolver {
    let (case, mesh) = common::load_case("plane");
    OperSolver::for_case(case, mesh).0
}

fn solved() -> OperSolver {
    let (case, mesh) = common::load_case("plane");
    let (mut s, mut tables) = OperSolver::for_case(case, mesh);
    let o = OperOptions::new(&s.case.avl);
    execute_all(&mut s, &mut tables, 1, Some(&o), None, &mut Vec::new()).unwrap();
    s
}

fn menu(s: &mut OperSolver, dir: Option<&Path>, keys: &str) -> (String, Result<(), OperStop>) {
    let mut out = Vec::new();
    let end = survey_menu(s, dir, &mut keys.lines(), &mut out);
    (String::from_utf8(out).unwrap(), end)
}

fn unsupported(c: &str) -> Result<(), OperStop> {
    Err(OperStop::Unsupported(format!("OB {c}")))
}

/// `OUTOB`'s text without a solver: its lines are those of AVL's recorded
/// listings, with values a reader can check by hand.
#[test]
fn the_listing_by_hand() {
    let v = |x: f64, y: f64, z: f64| OffBodyVelocity {
        horseshoes: Vec3::ZERO,
        bodies: Vec3::ZERO,
        total: Vec3::new(x, y, z),
    };
    let state = SurveyState {
        refs: References {
            sref: 1000.0,
            cref: 10.0,
            bref: 116.6,
        },
        xyz_ref: [3.4, 0.0, 0.5],
        axes: AxisOptions::default(),
        alpha: std::f64::consts::PI / 6.0,
        beta: -std::f64::consts::PI / 180.0,
        mach: 0.5,
    };
    let points = [
        Vec3::ZERO,
        Vec3::new(1e6, -1.5, 0.25),
        Vec3::new(f64::NAN, 0.0, 0.0),
    ];
    let at = [v(1.0, 0.0, 0.0), v(3.0, -3.0, 4.0), v(f64::NAN, 0.0, 0.0)];
    let rule = " ---------------------------------------------------------------\n";
    let nan = format!(" {:>12}", "NaN");
    let rows = [
        format!(
            "   1     0.000000     0.000000     0.000000     1.000000     0.000000     0.000000     1.000000     0.500000     0.000000     0.000000{:>13}\n",
            "0.000000"
        ),
        format!(
            "   2 ************    -1.500000     0.250000     3.000000    -3.000000     4.000000     5.830952     2.915476    53.130102   -45.000000{:>13}\n",
            "-33.000000"
        ),
        format!(
            "   3{nan}     0.000000     0.000000{nan}     0.000000     0.000000{}\n",
            nan.repeat(5)
        ),
    ];
    let want = format!(
        "{rule}
**** AVL Off-Body Flow Survey ****
     Standard axis orientation,  X fwd, Z down\u{20}\u{20}\u{20}\u{20}\u{20}\u{20}\u{20}\u{20}\u{20}
     Sref =   1000.     Cref =     10.0000 Bref =    116.6000
     Xref =      3.4000 Yref =      0.0000 Zref =      0.5000

  Alpha =   30.0000     Beta =   -1.0000     Minf =    0.5000

   I            X            Y          Z           Vx           Vy           Vz         Vmag         Mach         Alfa         Beta          Cp0
{}{rule}",
        rows.concat()
    );
    assert_eq!(off_body_listing(&state, &points, &at), want);
    // The heading is AVL's own.
    let log = std::fs::read_to_string(
        volar_testdata::workspace_root().join("tests/data/offbody/bd-moves.log"),
    )
    .unwrap();
    let heading: String = want
        .lines()
        .skip(1)
        .take(5)
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(log.contains(&heading));
}

/// AVL writes past its arrays from the 1001st typed point on; ours says so
/// and keeps 1000.
#[test]
fn no_more_than_the_limit() {
    let mut s = solver();
    // 1000 - 0 - 1 is the most a line may add.
    let (_, end) = menu(&mut s, None, "l\n0 0 0\n1 1 1\n1000\nl\n\n\n");
    assert_eq!((end, s.survey.points.len()), (Ok(()), 0));
    let (_, end) = menu(&mut s, None, "l\n0 0 0\n1 1 1\n999\n\n");
    assert_eq!((end, s.survey.points.len()), (Ok(()), MAX_POINTS - 1));
    let (text, end) = menu(&mut s, None, "i\n1 2 3\n4 5 6\ns\n\n");
    assert_eq!((end, s.survey.points.len()), (Ok(()), MAX_POINTS));
    assert_eq!(
        text.matches(" VOLAR note: at most 1000 points\n").count(),
        1
    );
    assert_eq!(s.survey.points[MAX_POINTS - 1], Vec3::new(1.0, 2.0, 3.0));
    assert!(text.contains("# off-body points: 1000 max: 1000\n"));
    assert!(text.contains("\n1000      1.00000       2.00000       3.00000    \n"));
}

/// `R` reads `NOBMAX - NOB + 1` lines, good or not, and never more points
/// than fit.
#[test]
fn a_long_file_stops_where_avl_stops() {
    let dir = scratch("long");
    let many: String = (0..1200).map(|i| format!("{i} 0 0\n")).collect();
    std::fs::write(dir.join("many.txt"), many).unwrap();
    let comments: String = "none here\n".repeat(995) + &"7 8 9\n".repeat(20);
    std::fs::write(dir.join("late.txt"), comments).unwrap();
    std::fs::write(dir.join("empty.txt"), "").unwrap();

    let mut s = solver();
    assert_eq!(menu(&mut s, Some(&dir), "r late.txt\n\n").1, Ok(()));
    assert_eq!(s.survey.points.len(), 6, "lines 996 to 1001");
    assert_eq!(menu(&mut s, Some(&dir), "r empty.txt\n\n").1, Ok(()));
    assert_eq!(s.survey.points.len(), 6);
    assert_eq!(menu(&mut s, Some(&dir), "r many.txt\n\n").1, Ok(()));
    assert_eq!(s.survey.points.len(), MAX_POINTS);
    assert_eq!(s.survey.points[6], Vec3::ZERO);
    assert_eq!(s.survey.points[MAX_POINTS - 1], Vec3::new(993.0, 0.0, 0.0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// What stops a session: the plot, files without a folder, the input's end
/// at each question, and a line AVL stops at with a runtime error.
#[test]
fn what_stops_the_session() {
    let mut s = solver();
    let (text, end) = menu(&mut s, None, "p\n\n");
    assert_eq!(end, Ok(()));
    assert!(text.contains(" * Execute flow solution first!\n"));
    let mut s = solved();
    let (text, end) = menu(&mut s, None, "p\n\n");
    assert_eq!(end, Ok(()));
    assert!(text.contains(" * No off-body points!\n"));
    let (text, end) = menu(&mut s, None, "i\n1 2 3\n\np\n\n");
    assert_eq!(end, unsupported("P   "));
    assert!(text.ends_with("  Summing off-body velocities...\n"));

    assert_eq!(menu(&mut s, None, "r a\n").1, unsupported("R   "));
    assert_eq!(menu(&mut s, None, "w\nb\n").1, unsupported("W   "));
    assert_eq!(menu(&mut s, None, "f c\n").1, unsupported("F   "));
    // Without a name neither needs a folder.
    assert_eq!(menu(&mut s, None, "r\n\nw\n\nf\n\n\n").1, Ok(()));

    let grid = "g\n1 1 1\n1 2 1\n2 2 1\n2 1 1\n2\n3\n";
    for keys in [
        "",
        "i\n",
        "i\n1 2 3\n",
        "t\n",
        "l\n1 2 3\n",
        "r\n",
        "w\n",
        "f\n",
    ] {
        assert_eq!(
            menu(&mut s, None, keys).1,
            Err(OperStop::InputEnded),
            "{keys:?}"
        );
    }
    for n in 1..=grid.lines().count() {
        let part: String = grid.lines().take(n).map(|l| format!("{l}\n")).collect();
        assert_eq!(
            menu(&mut s, None, &part).1,
            Err(OperStop::InputEnded),
            "{n}"
        );
    }
    // `1 ,2` counts three fields and holds two.
    let end = menu(&mut s, None, "i\n1 ,2\n").1;
    assert_eq!(end, Err(OperStop::Unsupported("OB".into())));
}

/// `W`'s name must be free and its folder there; `F` appends and says when
/// it can't write.
#[test]
fn files_that_cannot_be_written() {
    let dir = scratch("write");
    let mut s = solved();
    let keys = "i\n1 2 3\n\nx\nw none/p.txt\nf none/f.txt\nw p.txt\nw p.txt\n\n";
    let (text, end) = menu(&mut s, Some(&dir), keys);
    assert_eq!(end, Ok(()));
    assert!(text.contains("\n ** Open error on file: none/p.txt\n"));
    assert!(text.contains(" * Filename error *\n"));
    assert_eq!(text.matches("\n ** Open error on file: p.txt\n").count(), 1);
    assert_eq!(
        std::fs::read_to_string(dir.join("p.txt")).unwrap(),
        "     1.00000       2.00000       3.00000    \n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// `W` then `R` gives the points back to the six digits written, and
    /// writing those again gives the same file.
    #[test]
    fn written_points_read_back(
        points in prop::collection::vec(
            (-1e6..1e6_f64, -10.0..10.0_f64, -1e-3..1e-3_f64), 1..20),
    ) {
        let dir = scratch("round");
        let mut s = solver();
        s.survey.points = points.iter().map(|&(x, y, z)| Vec3::new(x, y, z)).collect();
        let keys = "w a.txt\nc\nr a.txt\nw b.txt\n\n";
        prop_assert_eq!(menu(&mut s, Some(&dir), keys).1, Ok(()));
        prop_assert_eq!(s.survey.points.len(), points.len());
        for (p, &(x, y, z)) in s.survey.points.iter().zip(&points) {
            for (got, want) in [(p.x, x), (p.y, y), (p.z, z)] {
                prop_assert!((got - want).abs() <= 5.1e-6 * want.abs(), "{} {}", got, want);
            }
        }
        let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
        prop_assert_eq!(read("a.txt"), read("b.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The ends of a line and the corners of a grid are the points given.
    #[test]
    fn lines_and_grids_end_where_told(
        c in prop::collection::vec(-50.0..50.0_f64, 12),
        ni in 2..8_usize,
        nj in 2..8_usize,
    ) {
        let at = |k: usize| Vec3::new(c[3 * k], c[3 * k + 1], c[3 * k + 2]);
        let text = |k: usize| format!("{} {} {}\n", c[3 * k], c[3 * k + 1], c[3 * k + 2]);
        let mut s = solver();
        let line = format!("l\n{}{}{ni}\n\n", text(0), text(1));
        prop_assert_eq!(menu(&mut s, None, &line).1, Ok(()));
        prop_assert_eq!(s.survey.points.len(), ni);
        prop_assert_eq!((s.survey.points[0], s.survey.points[ni - 1]), (at(0), at(1)));

        let grid = format!("c\ng\n{}{}{}{}{ni}\n{nj}\n\n", text(0), text(1), text(2), text(3));
        prop_assert_eq!(menu(&mut s, None, &grid).1, Ok(()));
        let p = &s.survey.points;
        prop_assert_eq!(p.len(), ni * nj);
        let ends = [p[0], p[(ni - 1) * nj], p[ni * nj - 1], p[nj - 1]];
        for (k, e) in ends.iter().enumerate() {
            let w = at(k);
            for (a, b) in [(e.x, w.x), (e.y, w.y), (e.z, w.z)] {
                prop_assert!((a - b).abs() < 1e-13 * 200.0, "{} {}", a, b);
            }
        }
    }
}
