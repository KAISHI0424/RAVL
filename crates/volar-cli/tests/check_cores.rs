//! T2675: `volar check` notes a surface that another component's wake passes
//! inside its vortex cores, so that the downwash there depends on the mesh.
//!
//! - T1066's wing and tail, the tail 0.3 over the wake, at its three
//!   densities; not with `CORE 0 0`, nor with the tail 1.0 over the wake on
//!   the finest mesh.
//! - What the note says to do ends it: strips of the width it names, and the
//!   `CORE` line it names on the same mesh; the JSON's own numbers do so
//!   exactly, and a little more brings the note back.
//! - None for a tail in the wake itself, a tail of the same component, a
//!   fin, a tail beside the wake, and a wing without a wake.
//! - Which of AVL's samples have the note, with its numbers.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_geom::mesh::Mesh;
use volar_geom::wake_cores::WakeCore;
use volar_io::avl::parse_avl;
use volar_testdata::runs_dir;

/// T1066's model: the wing of half span 4 with `chordwise` by `strips`
/// elements a side, and the lines `tail` (its sections).
fn model(core: &str, strips: usize, spacing: f64, wing: &str, tail: &str) -> String {
    format!(
        "Wing and tail\n0.0\n0 0 0.0\n8.0 1.0 8.0\n0.25 0.0 0.0\n{core}0.0\n\
         SURFACE\nWing\n4 1.0 {strips} {spacing}\nCOMPONENT\n1\n{wing}YDUPLICATE\n0.0\n\
         SECTION\n0 0 0 1 0\nSECTION\n0 4 0 1 0\n\
         SURFACE\nTail\n3 1.0 4 1.0\n{tail}"
    )
}

/// A tail behind the wing at height `z`.
fn at_height(z: f64) -> String {
    format!("COMPONENT\n2\nYDUPLICATE\n0.0\nSECTION\n4 0 {z} 0.5 0\nSECTION\n4 1.5 {z} 0.5 0\n")
}

fn cores(text: &str) -> Vec<WakeCore> {
    let avl = parse_avl(text).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
    mesh.wake_cores(avl.header.core_used())
}

#[test]
fn the_wing_and_tail_of_the_lag_study() {
    // Cosine spacing puts the widest strips at mid-semispan: `4 sin(pi/2n)`.
    for (strips, radius) in [(8, 1.560_722_576), (16, 0.784_137_123), (32, 0.392_541_292)] {
        let found = cores(&model("", strips, 1.0, "", &at_height(0.3)));
        let [w] = &found[..] else {
            panic!("{strips} strips: {found:?}");
        };
        assert_eq!([&w.upstream[..], &w.downstream], ["Wing", "Tail"]);
        assert!((w.height - 0.3).abs() < 1e-12, "{w:?}");
        // The tail ends at y 1.5, inside the widest strip or beside it.
        assert!(
            w.radius <= radius + 1e-9 && w.radius > 0.85 * radius,
            "{w:?}"
        );
        assert!((w.strip_width.unwrap() - 0.15).abs() < 1e-12, "{w:?}");
        let most = 2.0 * 0.3 / w.radius;
        assert!((w.clear.width_factor - most).abs() < 1e-12, "{w:?}");
        assert_eq!([w.clear.chord_factor, w.clear.source_factor], [0.0, 1.0]);
        // As lines the wake has no cores.
        assert_eq!(
            cores(&model("CORE\n0 0 1\n", strips, 1.0, "", &at_height(0.3))),
            []
        );
        // One chord over the wake, only the coarsest mesh's cores reach it.
        let high = cores(&model("", strips, 1.0, "", &at_height(1.0)));
        assert_eq!(high.len(), usize::from(strips == 8), "{strips}: {high:?}");
        // Under the wake as over it.
        assert_eq!(cores(&model("", strips, 1.0, "", &at_height(-0.3))), found);
    }
}

#[test]
fn what_the_note_says_ends_it() {
    let tail = at_height(0.3);
    // Equal strips of 4 / n: 0.15 needs 27 of them, 26 are too wide.
    for (n, notes) in [(8, 1), (26, 1), (27, 0), (40, 0)] {
        assert_eq!(cores(&model("", n, 0.0, "", &tail)).len(), notes, "{n}");
    }
    let [w] = &cores(&model("", 8, 1.0, "", &tail))[..] else {
        panic!("one pair");
    };
    let with = |width: f64| cores(&model(&format!("CORE\n0 {width} 1\n"), 8, 1.0, "", &tail)).len();
    assert_eq!(with(w.clear.width_factor * (1.0 - 1e-12)), 0);
    assert_eq!(with(w.clear.width_factor * (1.0 + 1e-9)), 1);
    // The text's numbers are cut, not rounded, so they end it too.
    let text = w.to_string();
    let said = text.split("`CORE` 0 ").nth(1).unwrap();
    let said: f64 = said.split(' ').next().unwrap().parse().unwrap();
    assert!(said <= w.clear.width_factor && said > 0.9 * w.clear.width_factor);
    assert_eq!(with(said), 0, "{text}");

    // A core of the chord: no strip width clears it.
    let chord = |c: f64, w: f64| cores(&model(&format!("CORE\n{c} {w} 1\n"), 8, 1.0, "", &tail));
    let [w] = &chord(0.5, 0.1)[..] else {
        panic!("one pair");
    };
    assert_eq!((w.strip_width, w.radius), (None, 0.5));
    assert!((w.clear.chord_factor - 0.3).abs() < 1e-12, "{w:?}");
    assert_eq!(w.clear.width_factor, 0.1);
    let text = w.to_string();
    assert!(
        text.ends_with("on the mesh; `CORE` 0.3 0.1 1 keep them apart")
            || text.ends_with("on the mesh; `CORE` 0.29 0.1 1 keep them apart"),
        "{text}"
    );
    assert_eq!(chord(0.29, 0.1), []);
}

#[test]
fn surfaces_no_core_can_reach() {
    let count = |wing: &str, tail: &str| cores(&model("", 8, 1.0, wing, tail)).len();
    let tail = |component: i32, x: f64, y: f64, z: f64| {
        format!(
            "COMPONENT\n{component}\nSECTION\n{x} {y} {z} 0.5 0\nSECTION\n{x} {} {z} 0.5 0\n",
            y + 1.5
        )
    };
    assert_eq!(count("", &tail(2, 4.0, 0.0, 0.3)), 1);
    assert_eq!(count("", &tail(1, 4.0, 0.0, 0.3)), 0, "the same component");
    assert_eq!(count("", &tail(2, 4.0, 0.0, 0.0)), 0, "in the wake");
    assert_eq!(count("", &tail(2, 4.0, 0.0, 0.05)), 0, "nearly in it");
    assert_eq!(count("", &tail(2, 4.0, 0.0, 0.06)), 1, "just over it");
    // Ahead of the wing it is the canard whose wake passes the wing.
    let canard = cores(&model("", 8, 1.0, "", &tail(2, -4.0, 0.0, 0.3)));
    let names: Vec<_> = canard
        .iter()
        .map(|w| [&w.upstream[..], &w.downstream])
        .collect();
    assert_eq!(names, [["Tail", "Wing"]]);
    assert_eq!(count("", &tail(2, 4.0, 4.5, 0.3)), 0, "beside the wake");
    assert_eq!(count("NOWAKE\n", &tail(2, 4.0, 0.0, 0.3)), 0, "no wake");
    let fin = "COMPONENT\n2\nSECTION\n4 0 0.1 0.5 0\nSECTION\n4 0 1.5 0.5 0\n";
    assert_eq!(count("", fin), 0, "a fin");
}

fn check(dir: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .arg("check")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{args:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn the_samples_with_the_note() {
    let dir = runs_dir();
    let mut names: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "avl"))
        .collect();
    names.sort();
    let mut found = Vec::new();
    for p in &names {
        let Ok(case) = volar_io::case::load(p) else {
            continue;
        };
        let Ok(mesh) = Mesh::from_avl(&case.avl, &dir, false) else {
            continue;
        };
        let name = p.file_stem().unwrap().to_str().unwrap();
        for w in mesh.wake_cores(case.avl.header.core_used()) {
            let line = format!(
                "{name}: {} {} {:.3} {:.2}",
                w.upstream, w.downstream, w.height, w.radius
            );
            found.push(line);
        }
    }
    let want = [
        "al: WING Horizontal tail 1.250 6.15",
        "allegro: WING Horizontal tail 1.250 6.15",
        "asond: Wing Tail 0.103 0.32",
        "asondnaca: Wing Tail 0.103 0.32",
        "bd: WING Horizontal tail 1.375 6.10",
        "bd2: WING Horizontal tail 1.375 6.10",
        "bdc: WING Horizontal tail 1.375 6.09",
        "ow: WING HSTAB 0.500 0.74",
        "plane: WING STAB 0.367 1.47",
        "sample: WING STAB 0.219 1.15",
        "supergee: Wing Stab 1.084 3.24",
        "supra-big: Inner Wing Stab 1.534 4.44",
        "supra: Inner Wing Stab 1.534 8.32",
        "supra0: Inner Wing Stab 2.800 8.32",
        "suprabad: Inner Wing Stab 1.534 8.32",
        "suprad: Inner Wing Stab 1.891 8.34",
        "test: Wing H-stab 0.091 1.06",
        "ttest: Wing H-stab 0.091 1.06",
        "ttest0cam: Wing H-stab 0.091 1.06",
        "vanilla: Wing H-stab 0.091 1.06",
        "vanilla2: Wing H-stab 0.091 2.64",
    ];
    assert_eq!(found, want);

    // The text and the JSON of one of them, and none for b737, whose
    // surfaces share a component.
    let out = check(&dir, &["supra.avl"]);
    let line = "supra.avl: note: the wake of Inner Wing passes 1.53 from Stab, inside its vortex \
                cores (radius up to 8.32), so the downwash there depends on the mesh; strips of \
                Inner Wing no wider than 0.76 or `CORE` 0 0.38 1 keep them apart";
    assert_eq!(out.lines().filter(|l| *l == line).count(), 1, "{out}");
    let v: Value = serde_json::from_str(&check(&dir, &["--json", "supra.avl"])).unwrap();
    let one = &v["wake_cores"].as_array().unwrap()[..];
    assert_eq!(one.len(), 1);
    let number = |k: &str| one[0][k].as_f64().unwrap();
    assert_eq!(one[0]["upstream"], "Inner Wing");
    assert_eq!(one[0]["downstream"], "Stab");
    assert_eq!(number("strip_width"), number("height") / 2.0);
    let width = one[0]["core"][1].as_f64().unwrap();
    assert!(width > 0.38 && width < 0.39, "{width}");
    assert!(!check(&dir, &["b737.avl"]).contains("the wake of"));
    let v: Value = serde_json::from_str(&check(&dir, &["--json", "b737.avl"])).unwrap();
    assert_eq!(v.get("wake_cores"), None);
}
