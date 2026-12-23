//! T296: `volar mass --json` prints the mass summary as one JSON object
//! (schema in `docs/cli-json.md`). Exact output for plane, b737 and three
//! scenario files (a Latin-1 one, one with a warning, one whose masses add
//! up to zero) in `tests/data/mass-json/` (`VOLAR_UPDATE_SNAPSHOTS=1`
//! rewrites them); for every sample mass file the numbers read back as the
//! same `f64` VOLAR computes and agree with AVL's printed summary; errors as
//! JSON; the page's example equals the output.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::{outputs_dir, sample_cases, sample_path, workspace_root};

fn volar() -> Command {
    Command::cargo_bin("volar").unwrap()
}

fn samples() -> PathBuf {
    sample_path("vanilla.avl").parent().unwrap().to_path_buf()
}

fn quirks() -> PathBuf {
    workspace_root().join("tests/data/avl-quirks")
}

/// `volar mass --json` in `dir` with `args`: (exit code, stdout, stderr).
fn run(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let mut all = vec!["mass", "--json"];
    all.extend_from_slice(args);
    let out = volar().current_dir(dir).args(&all).output().unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The snapshot cases: (snapshot name, folder, mass file, `--avl` file).
fn cases() -> Vec<(&'static str, PathBuf, &'static str, Option<&'static str>)> {
    vec![
        ("plane", samples(), "plane.mass", None),
        ("b737", samples(), "b737.mass", None),
        (
            "m01_labels_latin1",
            quirks().join("latin1-mass"),
            "m01_labels.mass",
            Some("c01_latin1.avl"),
        ),
        (
            "v07_row_split",
            quirks().join("utf8-mass"),
            "v07_row_split.mass",
            Some("../latin1-mass/c02_ascii.avl"),
        ),
        (
            "z01_zero_mass",
            workspace_root().join("tests/data/mass-json"),
            "z01_zero_mass.mass",
            None,
        ),
    ]
}

#[test]
fn snapshots_are_exact() {
    let snaps = workspace_root().join("tests/data/mass-json");
    let update = std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some();
    for (snap, dir, mass, avl) in cases() {
        let mut args = vec![mass];
        if let Some(a) = avl {
            args.extend(["--avl", a]);
        }
        let (code, out, err) = run(&dir, &args);
        assert_eq!((code, err.as_str()), (0, ""), "{snap}");
        assert!(out.ends_with('\n') && out.lines().count() == 1, "{snap}");
        let path = snaps.join(format!("{snap}.json"));
        if update {
            std::fs::write(&path, &out).unwrap();
        }
        let want = std::fs::read_to_string(&path)
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(out, want, "{snap}");
        // Every key, the right values.
        let v: Value = serde_json::from_str(&out).unwrap();
        let file = volar_io::mass::read_mass_file(&dir.join(mass)).unwrap();
        assert_eq!(v["file"], mass);
        assert_eq!(v["status"], "loaded");
        assert_eq!(v["latin1"], file.latin1, "{snap}");
        let avl_name = avl.map(str::to_string).or_else(|| {
            dir.join(mass)
                .with_extension("avl")
                .is_file()
                .then(|| mass.replace(".mass", ".avl"))
        });
        assert_eq!(v["avl"].as_str(), avl_name.as_deref(), "{snap}");
        let warnings: Vec<(u64, String)> = v["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| {
                (
                    w["line"].as_u64().unwrap(),
                    w["message"].as_str().unwrap().into(),
                )
            })
            .collect();
        let want_w: Vec<(u64, String)> = file
            .warnings
            .iter()
            .map(|w| (w.line as u64, w.message.clone()))
            .collect();
        assert_eq!(warnings, want_w, "{snap}");
        // Unit names: text plus the file's bytes.
        for (key, q) in [
            ("length", &file.length_unit),
            ("mass", &file.mass_unit),
            ("time", &file.time_unit),
            ("gravity", &file.gravity),
            ("density", &file.density),
        ] {
            let u = &v["units"][key];
            assert_eq!(u["name"], q.unit.as_str(), "{snap} {key}");
            assert_eq!(u["value"].as_f64().unwrap().to_bits(), q.value.to_bits());
            let bytes: Vec<u8> = u["name_bytes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| u8::try_from(b.as_u64().unwrap()).unwrap())
                .collect();
            let want = if file.latin1 {
                volar_io::text::latin1_bytes(&q.unit).unwrap()
            } else {
                q.unit.as_bytes().to_vec()
            };
            assert_eq!(bytes, want, "{snap} {key}");
        }
    }
    // The snapshots hold the cases they are for.
    let latin1: Value = serde_json::from_str(
        &std::fs::read_to_string(snaps.join("m01_labels_latin1.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(latin1["latin1"], true);
    let names = latin1["units"].to_string() + &latin1["derived_units"].to_string();
    assert!(!names.is_ascii(), "{names}");
    let warn: Value =
        serde_json::from_str(&std::fs::read_to_string(snaps.join("v07_row_split.json")).unwrap())
            .unwrap();
    assert_eq!(warn["warnings"].as_array().unwrap().len(), 1);
    let zero: Value =
        serde_json::from_str(&std::fs::read_to_string(snaps.join("z01_zero_mass.json")).unwrap())
            .unwrap();
    assert_eq!(zero["mass"], 0.0);
    assert_eq!(zero["cg"], serde_json::json!([null, null, null]));
    assert!(
        zero["inertia"]
            .as_object()
            .unwrap()
            .values()
            .all(Value::is_null)
    );
    assert_eq!(zero["avl"], Value::Null);
}

/// Mass, CG, reference point and Ixx, Iyy, Izz, Ixy, Ixz, Iyz.
type AvlNumbers = (f64, [f64; 3], [f64; 3], [f64; 6]);

/// The numbers AVL's `MASSHO` printed after loading `<case>.mass`: the mass
/// and CG in the named units, the inertia tensor (`RINER0`), and the
/// reference point.
fn avl_numbers(case: &str) -> Option<AvlNumbers> {
    let log = std::fs::read_to_string(outputs_dir().join(case).join("avl.log"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = log.find(" Mass distribution read ...\n")?;
    let block = &log[start..];
    let block = &block[..block.find(" - - - -").unwrap()];
    let nums = |line: &str| -> Vec<f64> {
        line.split(['=', '|'])
            .skip(1)
            .flat_map(str::split_whitespace)
            .filter_map(|w| w.parse().ok())
            .collect()
    };
    let last = |prefix: &str| block.lines().rfind(|l| l.starts_with(prefix)).unwrap();
    let mass = nums(last(" Mass        ="))[0];
    let cg = nums(last(" C.G. x,y,z  ="));
    let rf = nums(last(" Ref. x,y,z  ="));
    let r0 = nums(last(" Ixx -Ixy -Ixz"));
    let r1 = nums(last("      Iyy -Iyz"));
    let r2 = nums(last("           Izz"));
    Some((
        mass,
        [cg[0], cg[1], cg[2]],
        [rf[0], rf[1], rf[2]],
        // Ixx, Iyy, Izz, Ixy, Ixz, Iyz (products un-negated).
        [r0[0], r1[0], r2[0], -r0[1], -r0[2], -r1[1]],
    ))
}

/// Equal to `G12.4`'s 4 significant digits.
fn four_digits(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 5e-4 * a.abs().max(b.abs())
}

#[test]
fn every_sample_reads_back_bit_for_bit_and_agrees_with_avl() {
    let mut checked = Vec::new();
    for case in sample_cases() {
        let mass = format!("{case}.mass");
        if !samples().join(&mass).is_file() {
            continue;
        }
        let (code, out, err) = run(&samples(), &[&mass]);
        assert_eq!((code, err.as_str()), (0, ""), "{case}");
        let v: Value = serde_json::from_str(&out).unwrap();
        let file = volar_io::mass::read_mass_file(&samples().join(&mass)).unwrap();
        let p = file.properties().unwrap();
        let f = |x: &Value| x.as_f64().unwrap();
        assert_eq!(f(&v["mass"]).to_bits(), p.mass.to_bits(), "{case}");
        for k in 0..3 {
            assert_eq!(f(&v["cg"][k]).to_bits(), p.cg[k].to_bits(), "{case}");
        }
        let keys = ["ixx", "iyy", "izz", "ixy", "ixz", "iyz"];
        for (key, want) in keys.iter().zip(p.inertia) {
            assert_eq!(
                f(&v["inertia"][key]).to_bits(),
                want.to_bits(),
                "{case} {key}"
            );
        }
        let d = file.derived_units();
        for (key, q) in [
            ("acceleration", &d.acceleration),
            ("area", &d.area),
            ("density", &d.density),
            ("force", &d.force),
            ("inertia", &d.inertia),
            ("velocity", &d.velocity),
        ] {
            assert_eq!(v["derived_units"][key]["name"], q.unit.as_str(), "{case}");
            assert_eq!(
                f(&v["derived_units"][key]["value"]).to_bits(),
                q.value.to_bits()
            );
        }
        // AVL's printed summary, to its 4 digits.
        let (am, acg, aref, ai) = avl_numbers(&case).unwrap();
        assert!(four_digits(f(&v["mass"]), am), "{case}: mass");
        for k in 0..3 {
            assert!(four_digits(f(&v["cg"][k]), acg[k]), "{case}: cg");
            assert!(
                four_digits(f(&v["reference_point"][k]), aref[k]),
                "{case}: ref"
            );
        }
        for (key, a) in keys.iter().zip(ai) {
            assert!(four_digits(f(&v["inertia"][key]), a), "{case}: {key}");
        }
        checked.push(case);
    }
    assert_eq!(checked.len(), 10, "{checked:?}");
}

#[test]
fn errors_are_json_with_exit_code_1() {
    let dir = workspace_root().join("tests/data/mass-json");
    let (code, out, err) = run(&dir, &["missing.mass"]);
    assert_eq!((code, err.as_str()), (1, ""));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["status"], "error");
    assert_eq!(v["file"], "missing.mass");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("can't read missing.mass: "),
        "{v}"
    );
    assert_eq!(v.as_object().unwrap().len(), 3);
    let (code, out, err) = run(&dir, &["z01_zero_mass.mass", "--avl", "missing.avl"]);
    assert_eq!((code, err.as_str()), (1, ""));
    let v: Value = serde_json::from_str(&out).unwrap();
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("can't read missing.avl: ")
    );
    // The text form keeps its stderr messages.
    let out = volar()
        .current_dir(&dir)
        .args(["mass", "missing.mass"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .starts_with("volar mass: can't read missing.mass: ")
    );
}

#[test]
fn the_pages_example_equals_the_output() {
    // Windows CI checks docs out with CRLF line ends.
    let page = std::fs::read_to_string(workspace_root().join("docs/cli-json.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let section = &page[page.find("## `volar mass --json").unwrap()..];
    let start = section.find("```json\n").unwrap() + 8;
    let example = &section[start..start + section[start..].find("```").unwrap()];
    let (_, out, _) = run(&samples(), &["plane.mass"]);
    assert_eq!(example, out);
}
