//! T2582: `volar check --airfoils` lists each section's airfoil with its
//! largest thickness and camber.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::{Value, json};
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    (out.status.code(), String::from_utf8(out.stdout).unwrap())
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-check-foils-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The airfoil lines, without the `FILE: airfoil: ` before each.
fn lines(dir: &Path, file: &str) -> Vec<String> {
    let (code, out) = volar(dir, &["check", file, "--airfoils"]);
    assert_eq!(code, Some(0), "{out}");
    let (_, plain) = volar(dir, &["check", file]);
    let head = format!("{file}: airfoil: ");
    let (foils, rest): (Vec<&str>, Vec<&str>) = out.lines().partition(|l| l.starts_with(&head));
    assert_eq!(
        rest,
        plain.lines().collect::<Vec<_>>(),
        "nothing else changes"
    );
    foils.iter().map(|l| l[head.len()..].to_string()).collect()
}

fn list(dir: &Path, file: &str) -> Vec<Value> {
    let (_, out) = volar(dir, &["check", file, "--airfoils", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    v["airfoils"].as_array().unwrap().clone()
}

#[test]
fn samples() {
    let sd = "AFILE sd7037.dat: thickness 9.24 % at 28 % of the chord, camber 3.03 % at 42 % of the chord";
    let naca =
        "NACA 2412: thickness 12.00 % at 30 % of the chord, camber 2.00 % at 40 % of the chord";
    let flat = "no airfoil: flat";
    let section = |s: usize, name: &str, k: usize, what: &str| {
        format!("surface {s} ({name}), section {k}: {what}")
    };
    assert_eq!(
        lines(&runs_dir(), "vanilla.avl"),
        [
            section(1, "Wing", 1, sd),
            section(1, "Wing", 2, sd),
            section(2, "H-stab", 1, flat),
            section(2, "H-stab", 2, flat),
            section(3, "V-stab", 1, flat),
            section(3, "V-stab", 2, flat),
        ]
    );
    let got = lines(&runs_dir(), "asondnaca.avl");
    assert_eq!(got.iter().filter(|l| l.ends_with(sd)).count(), 3);
    assert_eq!(
        got[3..5],
        [section(2, "Tail", 1, naca), section(2, "Tail", 2, naca)]
    );
    let ag = |k: usize| lines(&runs_dir(), "bd.avl")[k - 1].clone();
    let want = |f: &str, t: &str, x: u32, c: &str, y: u32| {
        format!(
            "AFILE {f}: thickness {t} % at {x} % of the chord, camber {c} % at {y} % of the chord"
        )
    };
    assert_eq!(
        ag(1),
        section(1, "WING", 1, &want("ag35.dat", "8.72", 28, "2.40", 37))
    );
    assert_eq!(
        ag(4),
        section(1, "WING", 4, &want("ag37.dat", "7.74", 27, "2.20", 35))
    );
}

/// Height of the outline part `side` (ordered in x) at `x`.
fn height(side: &[[f64; 2]], x: f64) -> f64 {
    let w = side
        .windows(2)
        .find(|w| (w[0][0] - x) * (w[1][0] - x) <= 0.0)
        .unwrap();
    w[0][1] + (w[1][1] - w[0][1]) * (x - w[0][0]) / (w[1][0] - w[0][0])
}

/// The samples' files: the largest thickness and camber against a direct
/// search over the file's points, the outline cut at its foremost point.
#[test]
fn files_agree_with_their_points() {
    let mut seen = std::collections::BTreeSet::new();
    for file in ["vanilla.avl", "bd.avl", "b737.avl", "supra.avl"] {
        for u in list(&runs_dir(), file) {
            let Some(name) = u["name"].as_str().filter(|_| u["keyword"] == "AFILE") else {
                continue;
            };
            if !seen.insert(name.to_string()) {
                continue;
            }
            let text = volar_io::text::read_text(&runs_dir().join(name)).unwrap();
            let p = volar_io::coords::read_coordinates(&text).unwrap().points;
            let nose = (0..p.len())
                .min_by(|&a, &b| p[a][0].total_cmp(&p[b][0]))
                .unwrap();
            let (upper, lower) = (&p[..=nose], &p[nose..]);
            // The camber is measured from the line nose to trailing edge,
            // which is not level in every file (ag35).
            let tail = 0.5 * (p[0][1] + p[p.len() - 1][1]);
            let chord = |x: f64| p[nose][1] + (tail - p[nose][1]) * x;
            let (mut thick, mut camber) = ([0.0, 0.0], [0.0, 0.0]);
            for i in 1..1000 {
                let x = f64::from(i) / 1000.0;
                let (u, l) = (height(upper, x), height(lower, x));
                if u - l > thick[1] {
                    thick = [x, u - l];
                }
                let c = 0.5 * (u + l) - chord(x);
                if c > camber[1] {
                    camber = [x, c];
                }
            }
            for (key, [x, value]) in [("thickness", thick), ("camber", camber)] {
                let got = |k: &str| u[key][k].as_f64().unwrap();
                assert!(
                    (got("value") - value).abs() < 4e-4,
                    "{name} {key}: {} {value}",
                    got("value")
                );
                assert!(
                    (got("x") - x).abs() < 0.02,
                    "{name} {key}: {} {x}",
                    got("x")
                );
            }
        }
    }
    assert!(seen.len() >= 5, "{seen:?}");
}

/// The digits of NACA sections come back; the other sources; the parts of
/// an airfoil; a file that is not there (flat, with a warning); JSON and text say the same.
#[test]
fn every_kind_of_section() {
    let dir = scratch("kinds");
    let model = |sections: &[String]| {
        let mut t = String::from("T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1 40 1\n");
        for (k, s) in sections.iter().enumerate() {
            t.push_str(&format!("SECTION\n0 {k} 0 1 0\n{s}"));
        }
        std::fs::write(dir.join("m.avl"), t).unwrap();
    };
    let mut digits = Vec::new();
    for c in 1..=6 {
        for p in 2..=7 {
            digits.push((c, p, 6 + 3 * (c + p) / 2));
        }
    }
    for part in digits.chunks(12) {
        let sections: Vec<String> = part
            .iter()
            .map(|(c, p, t)| format!("NACA\n{c}{p}{t:02}\n"))
            .collect();
        model(&sections);
        let got = list(&dir, "m.avl");
        assert_eq!(got.len(), part.len());
        for (u, (c, p, t)) in got.iter().zip(part) {
            let near = |key: &str, k: &str, want: i32, scale: f64, tol: f64| {
                let v = u[key][k].as_f64().unwrap();
                assert!((v - f64::from(want) / scale).abs() < tol, "{u}");
            };
            near("thickness", "value", *t, 100.0, 1.5e-4);
            near("thickness", "x", 30, 100.0, 0.005);
            near("camber", "value", *c, 100.0, 1e-4);
            // AVL's stations are 1/49 of the chord apart.
            near("camber", "x", *p, 10.0, 1.0 / 49.0);
        }
    }
    let points = "1 0\n0.5 -0.01\n0 0\n0.5 -0.09\n1 0\n";
    model(&[
        "NACA\n0009\n".into(),
        format!("AIRFOIL\n{points}"),
        "AFILE\nnone.dat\n".into(),
        "NACA 0.0 0.5\n0012\n".into(),
        "NACA\n2400\n".into(),
        String::new(),
    ]);
    let text = lines(&dir, "m.avl");
    let start = |k: usize| format!("surface 1 (W), section {k}: ");
    assert_eq!(
        text[0],
        start(1) + "NACA 0009: thickness 9.00 % at 30 % of the chord, no camber"
    );
    let own = text[1]
        .strip_prefix(&(start(2) + "AIRFOIL points: thickness "))
        .unwrap();
    assert!(own.contains("camber -"), "{own}");
    assert_eq!(text[2], start(3) + "no airfoil: flat");
    // Half of the airfoil is stretched to the whole chord.
    assert_eq!(
        text[3],
        start(4) + "NACA 0012 from x/c 0 to 0.5: thickness 12.00 % at 60 % of the chord, no camber"
    );
    assert_eq!(
        text[4],
        start(5) + "NACA 2400: no thickness, camber 2.00 % at 40 % of the chord"
    );
    assert_eq!(text[5], start(6) + "no airfoil: flat");
    let v = list(&dir, "m.avl");
    assert_eq!(
        v[2],
        json!({"surface": 1, "surface_name": "W", "section": 3, "keyword": null,
               "name": null, "x_range": [0.0, 1.0],
               "thickness": null, "camber": null})
    );
    assert_eq!(
        (&v[1]["keyword"], &v[1]["name"]),
        (&json!("AIRFOIL"), &Value::Null)
    );
    assert!(v[1]["camber"]["value"].as_f64().unwrap() < -0.03);
    assert_eq!(v[3]["x_range"], json!([0.0, 0.5]));
    assert_eq!(v[5]["keyword"], Value::Null);
    // Without the option, no list.
    let (_, out) = volar(&dir, &["check", "m.avl", "--json"]);
    let plain: Value = serde_json::from_str(&out).unwrap();
    assert!(plain.get("airfoils").is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}
