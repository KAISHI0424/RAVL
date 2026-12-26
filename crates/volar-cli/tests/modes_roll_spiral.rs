//! T3048: a roll mode and a spiral that meet and oscillate are named
//! "roll-spiral", not a second Dutch roll. The model is supra with six times
//! its inner wing's dihedral; its run case 1 is solved with a rising roll
//! inertia, which slows the roll mode until it meets the spiral (between 120
//! and 150 times supra's own Ixx).

use assert_cmd::Command;
use volar_testdata::{runs_dir, test_id};

/// The answer of `volar modes supra.avl --case 1` with `args`, run case 1's
/// Ixx `scale` times supra's.
fn modes(scale: f64, args: &[&str]) -> String {
    let dir = std::env::temp_dir().join(format!("volar-roll-spiral-{}", test_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let read = |f: &str| {
        std::fs::read_to_string(runs_dir().join(f))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let avl = read("supra.avl");
    let line = "1.0  1.0  0.0437 ";
    assert_eq!(avl.matches(line).count(), 1);
    std::fs::write(
        dir.join("supra.avl"),
        avl.replace(line, "1.0  1.0  0.2622 "),
    )
    .unwrap();
    let run = read("supra.run");
    let (first, rest) = run.split_at(run.find("Run case  2").unwrap());
    let own = "Ixx       =  0.474178 ";
    assert_eq!(first.matches(own).count(), 1);
    let first = first.replace(own, &format!("Ixx       =  {} ", 0.474178 * scale));
    std::fs::write(dir.join("supra.run"), first + rest).unwrap();
    for f in std::fs::read_dir(runs_dir()).unwrap() {
        let f = f.unwrap().path();
        if f.extension().is_some_and(|e| e == "dat") || f.ends_with("supra.mass") {
            std::fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
        }
    }
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(&dir)
        .args(["modes", "supra.avl", "--case", "1", "-q"])
        .args(args)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// A lateral mode with im >= 0: its name, eigenvalue and the size of its
/// sideslip velocity over that of its bank angle.
#[derive(Debug)]
struct Lateral {
    name: String,
    re: f64,
    im: f64,
    sideslip: f64,
}

fn lateral(scale: f64) -> Vec<Lateral> {
    let v: serde_json::Value = serde_json::from_str(&modes(scale, &["--json"])).unwrap();
    let size = |m: &serde_json::Value, state: &str| {
        let s = m["vector"].as_array().unwrap();
        let s = s.iter().find(|s| s["state"] == state).unwrap();
        s["re"].as_f64().unwrap().hypot(s["im"].as_f64().unwrap())
    };
    v["cases"][0]["modes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["im"].as_f64().unwrap() >= 0.0 && size(m, "phi") > size(m, "the"))
        .map(|m| Lateral {
            name: m["name"].as_str().unwrap().into(),
            re: m["re"].as_f64().unwrap(),
            im: m["im"].as_f64().unwrap(),
            sideslip: size(m, "v") / size(m, "phi"),
        })
        .collect()
}

#[test]
fn the_roll_mode_and_the_spiral_join_into_one_named_pair() {
    // Apart: the five classical modes.
    let apart = lateral(120.0);
    let names: Vec<&str> = apart.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["dutch_roll", "roll", "spiral"]);
    let (roll, spiral) = (&apart[1], &apart[2]);
    let mut dutch = apart[0].re.hypot(apart[0].im);
    // Joined, near where the two were (their mean, as they met), and the
    // Dutch roll goes on from its own place.
    let mean = 0.5 * (roll.re + spiral.re);
    for scale in [150.0, 200.0, 400.0] {
        let m = lateral(scale);
        let names: Vec<&str> = m.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["dutch_roll", "roll_spiral"], "{scale}");
        if scale == 150.0 {
            assert!((m[1].re / mean - 1.0).abs() < 0.25, "{m:?} {mean}");
        }
        assert!(m[1].re.hypot(m[1].im) < spiral.re.hypot(roll.re), "{m:?}");
        let size = m[0].re.hypot(m[0].im);
        assert!((size / dutch - 1.0).abs() < 0.03, "{m:?} {dutch}");
        dutch = size;
        // By the eigenvectors: a Dutch roll sideslips, a roll mode, a spiral
        // and the two joined bank with little sideslip.
        assert!(m[0].sideslip > 40.0 * m[1].sideslip, "{m:?}");
        assert!((1.5..4.0).contains(&m[1].sideslip), "{m:?}");
    }
    assert!((1.0..3.0).contains(&spiral.sideslip) && (1.0..3.0).contains(&roll.sideslip));
}

#[test]
fn the_table_judges_the_pair_by_its_own_requirement() {
    for (scale, cat, level) in [
        (150.0, "B", "3 (controllable)"),
        (150.0, "C", "3 (controllable)"),
        (150.0, "A", "worse (worse than Level 3)"),
        (200.0, "B", "worse (worse than Level 3)"),
    ] {
        let t = modes(scale, &["--table", "--levels", &format!("{cat},IIL")]);
        let rows = |name: &str| t.lines().filter(|l| l.starts_with(name)).count();
        // Two rows of the pair and its level line; the same of the Dutch roll.
        assert_eq!(rows("   roll-spiral "), 3, "{t}");
        assert_eq!(rows("   Dutch roll "), 3, "{t}");
        // Its spiral is there, joined: no note that one is missing.
        assert!(!t.contains("no mode named"), "{t}");
        let line = t
            .lines()
            .find(|l| l.starts_with("   roll-spiral     level "))
            .unwrap();
        let pair = lateral(scale);
        let product: f64 = line
            .split("damping times frequency ")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        // zeta omega is the decay rate itself.
        assert!((product / -pair[1].re - 1.0).abs() < 1e-4, "{line}");
        assert_eq!(
            line,
            format!(
                "   roll-spiral     level {level}; damping times frequency {product:.4e} rad/s (level by MIL-F-8785C 3.3.1.4: coupled roll-spiral damping times frequency (none in Category A))"
            )
        );
    }
}
