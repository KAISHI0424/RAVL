//! T2792: `volar survey`, the off-body flow survey as a command.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn scratch(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("volar-survey-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn survey(dir: &Path, sample: &str, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .arg("survey")
        .arg(runs_dir().join(sample))
        .arg("--quiet")
        .args(args)
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout.clone()).unwrap()
}

/// The CSV's numbers, row by row.
fn rows(csv: &str) -> Vec<Vec<f64>> {
    let mut lines = csv.lines();
    assert_eq!(
        lines.next(),
        Some("x,y,z,vx,vy,vz,v,mach,alpha_deg,beta_deg,cp0")
    );
    lines
        .map(|l| l.split(',').map(|n| n.parse().unwrap()).collect())
        .collect()
}

/// The listing is the one AVL recorded in `OB` for the same points, with
/// the points from a file, a line and a grid.
#[test]
fn it_is_the_listing_of_ob() {
    let dir = scratch("ob");
    let data = workspace_root().join("tests/data/offbody");
    let recorded = |name: &str| -> String {
        let log = std::fs::read_to_string(data.join(name)).unwrap();
        let rule = " ---------------------------------------------------------------\n";
        let at = log.find("\n**** AVL Off-Body Flow Survey ****\n").unwrap();
        let end = at + log[at..].find(rule).unwrap() + rule.len();
        format!("{rule}{}", &log[at..end])
    };
    std::fs::write(dir.join("bd.txt"), "0 0 5\n10 -20 3\n-20.0,0.0,0.0\n").unwrap();
    std::fs::write(
        dir.join("three.txt"),
        "1.1 .5 .2\n2.6\t-1 .05 ! aft\n\n.1 3 -5e-2\n",
    )
    .unwrap();
    let bd = text(&survey(&dir, "bd.avl", &["--points", "bd.txt"]));
    // `T` moved AVL's points by (0.1, 0, -0.05) after they were made.
    let vanilla = text(&survey(
        &dir,
        "vanilla.avl",
        &[
            "--points",
            "three.txt",
            "--line=-0.9,0,0.45:3.1,0,0.45:5",
            "--grid=1.1,-2,-0.55:1.1,2,-0.55:1.1,2,0.45:1.1,-2,0.45:3:2",
        ],
    ));
    let plain = |s: &str| {
        s.replace("-0.000000", " 0.000000")
            .replace("-0.0000 ", " 0.0000 ")
    };
    for (ours, log) in [(bd, "bd-moves.log"), (vanilla, "vanilla-survey.log")] {
        let avl = recorded(log);
        assert_eq!(ours.lines().count(), avl.lines().count(), "{log}");
        if volar_testdata::GLIBC_MATH {
            assert_eq!(plain(&ours), plain(&avl), "{log}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The CSV holds the listing's numbers with every digit, reads back as a
/// points file, and goes to `--output`.
#[test]
fn the_csv_has_the_listings_numbers() {
    let dir = scratch("csv");
    let args = ["--case", "2", "--mach", "0.3", "--line=-2,1,1:6,1,1:9"];
    let listing = text(&survey(&dir, "vanilla.avl", &args));
    let csv = text(&survey(
        &dir,
        "vanilla.avl",
        &[&args[..], &["--csv"]].concat(),
    ));
    let numbers = rows(&csv);
    let listed: Vec<Vec<f64>> = listing
        .lines()
        .filter(|l| l.len() > 100 && !l.contains("Vx"))
        .map(|l| {
            let mut n = l.split_whitespace().map(|n| n.parse().unwrap());
            n.next();
            n.collect()
        })
        .collect();
    assert_eq!((numbers.len(), listed.len()), (9, 9));
    for (a, b) in numbers.iter().flatten().zip(listed.iter().flatten()) {
        assert!((a - b).abs() <= 0.500_001e-6, "{a} {b}");
    }
    for r in &numbers {
        let v = (r[3] * r[3] + r[4] * r[4] + r[5] * r[5]).sqrt();
        assert!((r[6] - v).abs() < 1e-15 && (r[7] - 0.3 * v).abs() < 1e-15);
        assert!((r[10] - (1.0 - v * v)).abs() < 1e-15);
    }
    let o = survey(
        &dir,
        "vanilla.avl",
        &[&args[..], &["--csv", "-o", "s.csv"]].concat(),
    );
    assert_eq!(text(&o), "");
    assert_eq!(std::fs::read_to_string(dir.join("s.csv")).unwrap(), csv);
    let again = ["--case", "2", "--mach", "0.3", "--csv", "--points", "s.csv"];
    assert_eq!(text(&survey(&dir, "vanilla.avl", &again)), csv);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A point's velocity does not depend on how many others there are, also
/// for as many points as the sample has vortices (294), where AVL's `OB`
/// uses the cores meant for control points, and past a thousand.
#[test]
fn a_point_stands_for_itself() {
    let dir = scratch("alone");
    let of = |spec: &str| rows(&text(&survey(&dir, "vanilla.avl", &["--csv", spec])));
    let all = of("--grid=0.6,-3,0.02:0.6,3,0.02:1.2,3,0.02:1.2,-3,0.02:49:6");
    assert_eq!(all.len(), 294);
    let more = of("--grid=0.6,-3,0.02:0.6,3,0.02:1.2,3,0.02:1.2,-3,0.02:241:6");
    assert_eq!(more.len(), 1446);
    for (i, row) in all.iter().enumerate() {
        let same = &more[(i / 6) * 5 * 6 + i % 6];
        for (a, b) in row.iter().zip(same) {
            assert!((a - b).abs() < 1e-9 * (1.0 + a.abs()), "{i}: {a} {b}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// What is refused, and that a bad line of a file is named.
#[test]
fn refusals() {
    let dir = scratch("bad");
    for (name, body, why) in [
        (
            "two.txt",
            "x,y,z\n1 2 3\n4 5\n",
            "two.txt:3: a point needs three numbers x y z, not 2",
        ),
        (
            "word.txt",
            "1 2 3\n1 b 3\n",
            "word.txt:2: 'b' is not a number",
        ),
        (
            "head.txt",
            "1 2 3\nx y z\n",
            "head.txt:2: 'x' is not a number",
        ),
        (
            "inf.txt",
            "\n# far\n1 2 inf\n",
            "inf.txt:3: 'inf' is not finite",
        ),
        ("none.txt", "# nothing\n\n", "none.txt holds no points"),
    ] {
        std::fs::write(dir.join(name), body).unwrap();
        let out = survey(&dir, "vanilla.avl", &["--points", name]);
        assert_eq!(out.status.code(), Some(1), "{name}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!("volar survey: {why}\n")
        );
        assert!(out.stdout.is_empty());
    }
    let out = survey(&dir, "vanilla.avl", &["--points", "missing.txt"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("can't read missing.txt: "));
    for args in [
        &[][..],
        &["--line=0,0,0:1,1,1:1"],
        &["--grid=0,0,0:1,1,1:3"],
    ] {
        assert_eq!(
            survey(&dir, "vanilla.avl", args).status.code(),
            Some(2),
            "{args:?}"
        );
    }
    let out = survey(
        &dir,
        "vanilla.avl",
        &["--case", "9", "--line=0,0,0:1,1,1:2"],
    );
    assert_eq!(out.status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}
