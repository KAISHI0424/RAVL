//! T636: `volar stl --scale K|m`.
//!
//! - A power-of-two factor scales every corner bit for bit, on every
//!   sample (read back from the ASCII output, whose numbers are exact).
//! - Any factor gives the library's `CaseSolids::scaled` byte for byte
//!   (one rounding per coordinate).
//! - `m` uses the Lunit of FILE.mass: on each of the 10 samples with a
//!   `.mass` file the factor is exact (0.0254, 0.3048) and the output
//!   equals the library's; stderr is exact.
//! - A bad factor is a usage error (exit 2); a missing `.mass` file, one
//!   with no Lunit unit and one with an unknown unit give the exact error,
//!   exit 1 and no file.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_geom::solids::{CaseSolids, case_solids, mass_file_metres};
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-stlscale-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn samples() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    names
}

fn expected(name: &str) -> CaseSolids {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    case_solids(&file, &dir, latin1, 24)
        .unwrap()
        .with_touching_pairs_merged(&file)
}

/// `volar stl NAME ARGS -o OUT` in `dir`: (written bytes, stderr, exit code).
fn run_stl(dir: &Path, name: &str, args: &[&str], out: &Path) -> (Option<Vec<u8>>, String, i32) {
    let _ = std::fs::remove_file(out);
    let o = out.display().to_string();
    let mut all = vec!["stl", name];
    all.extend_from_slice(args);
    all.extend_from_slice(&["-o", &o]);
    let r = volar(dir, &all);
    assert!(r.stdout.is_empty());
    (
        std::fs::read(out).ok(),
        text(&r.stderr),
        r.status.code().unwrap(),
    )
}

/// Every corner of an ASCII STL, in file order.
fn corners(bytes: &[u8]) -> Vec<[[f64; 3]; 3]> {
    volar_io::stl::read_ascii(&text(bytes))
        .unwrap()
        .into_iter()
        .flat_map(|s| s.facets.into_iter().map(|f| f.triangle.vertices))
        .collect()
}

#[test]
fn powers_of_two_are_exact() {
    let dir = scratch("pow2");
    let out = dir.join("p.stl");
    let mut checked = 0;
    for name in samples() {
        let (base, base_err, code) = run_stl(&runs_dir(), &name, &["--ascii"], &out);
        if code != 0 {
            continue;
        }
        let base = corners(&base.unwrap());
        for (arg, k) in [
            ("2", 2.0),
            ("0.5", 0.5),
            ("1024", 1024.0),
            ("0.0009765625", 1.0 / 1024.0),
            ("1", 1.0),
        ] {
            let (bytes, err, code) =
                run_stl(&runs_dir(), &name, &["--ascii", "--scale", arg], &out);
            assert_eq!(code, 0, "{name} {arg}");
            // No note for a plain factor; the summary is the same.
            assert_eq!(err, base_err, "{name} {arg}");
            let got = corners(&bytes.unwrap());
            let want: Vec<_> = base.iter().map(|t| t.map(|p| p.map(|x| x * k))).collect();
            // Bit for bit (also the sign of zero).
            let bits = |v: &[[[f64; 3]; 3]]| -> Vec<u64> {
                v.iter().flatten().flatten().map(|x| x.to_bits()).collect()
            };
            assert_eq!(bits(&got), bits(&want), "{name} {arg}");
        }
        checked += 1;
    }
    assert_eq!(checked, 24);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn any_factor_is_the_librarys() {
    let dir = scratch("any");
    let out = dir.join("a.stl");
    for name in ["vanilla.avl", "bd.avl", "b737.avl", "sub.avl"] {
        for (arg, k) in [
            ("0.0254", 0.0254),
            ("3", 3.0),
            ("1e-3", 1e-3),
            ("7.5e2", 750.0),
        ] {
            let (bytes, _, code) = run_stl(&runs_dir(), name, &["--scale", arg], &out);
            assert_eq!(code, 0, "{name} {arg}");
            let want = expected(name).scaled(k).unwrap();
            assert_eq!(bytes.unwrap(), want.binary_stl().unwrap(), "{name} {arg}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn metres_from_the_mass_file() {
    let dir = scratch("metres");
    let out = dir.join("m.stl");
    let mut with_mass = Vec::new();
    for name in samples() {
        let mass = runs_dir().join(name.replace(".avl", ".mass"));
        if !mass.exists() {
            continue;
        }
        let k = mass_file_metres(&mass).unwrap();
        let want_k = if name == "b737.avl" || name == "plane.avl" {
            0.3048
        } else {
            0.0254
        };
        assert_eq!(k, want_k, "{name}");
        let c = expected(&name);
        let (plain_bytes, plain_err, plain_code) = run_stl(&runs_dir(), &name, &[], &out);
        let (bytes, err, code) = run_stl(&runs_dir(), &name, &["--scale", "m"], &out);
        let mass_name = name.replace(".avl", ".mass");
        assert_eq!(
            err,
            format!("volar stl: scaling by {k} to metres (Lunit of {mass_name})\n") + &plain_err,
            "{name}"
        );
        assert_eq!(code, plain_code, "{name}");
        match plain_bytes {
            None => assert_eq!(bytes, None, "{name}"),
            Some(_) => assert_eq!(
                bytes.unwrap(),
                c.scaled(k).unwrap().binary_stl().unwrap(),
                "{name}"
            ),
        }
        with_mass.push(name);
    }
    assert_eq!(
        with_mass,
        [
            "allegro.avl",
            "b737.avl",
            "bd.avl",
            "bd2.avl",
            "bdc.avl",
            "plane.avl",
            "supergee.avl",
            "supra.avl",
            "supra0.avl",
            "suprad.avl"
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bad_factors_are_usage_errors() {
    let dir = scratch("bad");
    let out = dir.join("x.stl");
    for value in [
        "0", "-1", "-0", "nan", "NaN", "inf", "-inf", "1e400", "x", "M", "", "2 m",
    ] {
        let arg = format!("--scale={value}");
        let (bytes, err, code) = run_stl(&runs_dir(), "vanilla.avl", &[&arg], &out);
        assert_eq!((bytes, code), (None, 2), "{value}");
        assert_eq!(
            err,
            format!(
                "error: invalid value '{value}' for '--scale <K|m>': must be a positive number, \
                 or m for metres from the .mass file's Lunit\n\nFor more information, try '--help'.\n"
            ),
            "{value}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn mass_file_errors() {
    let dir = scratch("mass");
    for f in ["vanilla.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    let out = dir.join("v.stl");
    let skips = "volar stl: skipped surface H-stab: section at line 72: section has no thickness\n\
                 volar stl: skipped surface V-stab: section at line 96: section has no thickness\n";
    // No .mass file.
    let os = std::fs::read(dir.join("vanilla.mass"))
        .unwrap_err()
        .to_string();
    let (bytes, err, code) = run_stl(&dir, "vanilla.avl", &["--scale", "m"], &out);
    assert_eq!((bytes, code), (None, 1));
    assert_eq!(
        err,
        format!(
            "volar stl: can't scale vanilla.avl: cannot read the mass file vanilla.mass: {os}\n"
        )
    );
    // A .mass file whose Lunit gives no unit, or no Lunit at all.
    for body in ["Lunit = 0.0254\nMunit = 1 kg\n", "Munit = 1 kg\n"] {
        std::fs::write(dir.join("vanilla.mass"), body).unwrap();
        let (bytes, err, code) = run_stl(&dir, "vanilla.avl", &["--scale", "m"], &out);
        assert_eq!((bytes, code), (None, 1), "{body}");
        assert_eq!(
            err,
            "volar stl: can't scale vanilla.avl: vanilla.mass: Lunit names no length unit \
             (write it like `Lunit = 0.0254 m`)\n",
            "{body}"
        );
    }
    // Units are matched as written.
    for unit in ["M", "furlong", "Ft"] {
        std::fs::write(dir.join("vanilla.mass"), format!("Lunit = 1 {unit}\n")).unwrap();
        let (bytes, err, code) = run_stl(&dir, "vanilla.avl", &["--scale", "m"], &out);
        assert_eq!((bytes, code), (None, 1), "{unit}");
        assert_eq!(
            err,
            format!(
                "volar stl: can't scale vanilla.avl: vanilla.mass: unknown Lunit unit \"{unit}\" \
                 (known units: m, cm, mm, ft, in)\n"
            ),
            "{unit}"
        );
    }
    // Each known unit, exactly.
    for (unit, k) in [
        ("m", 1.0),
        ("cm", 0.01),
        ("mm", 0.001),
        ("ft", 0.3048),
        ("in", 0.0254),
    ] {
        std::fs::write(dir.join("vanilla.mass"), format!("Lunit = 2 {unit}\n")).unwrap();
        let (bytes, err, code) = run_stl(&dir, "vanilla.avl", &["--scale", "m"], &out);
        assert_eq!(code, 0, "{unit}");
        let k2 = 2.0 * k;
        let o = out.display();
        assert_eq!(
            err,
            format!(
                "volar stl: scaling by {k2} to metres (Lunit of vanilla.mass)\n{skips}\
                 volar stl: wrote {o}: 1 solid, 590 triangles\n"
            ),
            "{unit}"
        );
        assert_eq!(
            bytes.unwrap(),
            expected("vanilla.avl")
                .scaled(k2)
                .unwrap()
                .binary_stl()
                .unwrap(),
            "{unit}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
