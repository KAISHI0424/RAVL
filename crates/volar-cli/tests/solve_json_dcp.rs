//! T1690: `volar solve --json --elements` gives each strip its vortices'
//! Delta Cp (AVL's FE `dCp`) as `"dcp"`, front to back.
//!
//! - vanilla, bd, plane and b737 at AVL's trimmed state (as
//!   `solve_json.rs` sets it) and testdes: every vortex's value rounds to
//!   the `dCp` AVL's own FE listing prints (`reference/outputs/<case>/
//!   text/fe-1.txt`), in the listing's order, one value per vortex.
//! - Every run case of every sample: the values round to the FE listing
//!   `volar solve --case all --elements` prints, and with the `"dcp"` keys
//!   taken out the JSON equals the one without `--elements` exactly.
//! - Without `--elements` no strip has a `"dcp"` key.
//! - T1698: each strip's `"x_c"` (its vortices' chordwise places) gives
//!   `Xle + x_c * chord` rounding to the FE listing's `X`, rising, one
//!   per `dcp` value.
//! - T2854: each body's `"dcp"`, only with `--elements`.
//! - T1692: `volar trim --elements` the same way, and its text (as
//!   `volar solve --elements`'s) is the plain text with an FE block after
//!   each case.

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_geom::mesh::Mesh;
use volar_testdata::{outputs_dir, runs_dir};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The `dCp` column of an FE listing, with each value's decimals, in
/// vortex order: the lines of seven numbers whose first is a vortex
/// number.
fn printed_dcp(listing: &str) -> Vec<(f64, usize)> {
    listing
        .lines()
        .filter_map(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            if t.len() != 7 || t[0].parse::<usize>().is_err() {
                return None;
            }
            if t[1..].iter().any(|x| x.parse::<f64>().is_err()) {
                return None;
            }
            let decimals = t[6].split('.').nth(1).map_or(0, str::len);
            Some((t[6].parse().unwrap(), decimals))
        })
        .collect()
}

/// The `X` column of an FE listing (each vortex's bound leg midpoint), with
/// each value's decimals, in vortex order.
fn printed_x(listing: &str) -> Vec<(f64, usize)> {
    listing
        .lines()
        .filter_map(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            if t.len() != 7 || t[0].parse::<usize>().is_err() {
                return None;
            }
            if t[1..].iter().any(|x| x.parse::<f64>().is_err()) {
                return None;
            }
            let decimals = t[1].split('.').nth(1).map_or(0, str::len);
            Some((t[1].parse().unwrap(), decimals))
        })
        .collect()
}

/// T1698: each vortex's `Xle + x_c * chord` of one case (its FE `X`), in
/// surface and strip order; every strip has as many `x_c` as `dcp`, rising
/// (a strip's bound legs need not lie within its own chord: a swept or
/// tapered strip's first one may sit just ahead of its `Xle`).
fn json_x(case: &Value) -> Vec<f64> {
    let mut all = Vec::new();
    for s in case["surfaces"].as_array().unwrap() {
        for t in s["strips"].as_array().unwrap() {
            let xc: Vec<f64> = t["x_c"]
                .as_array()
                .unwrap_or_else(|| panic!("no x_c in strip {}", t["number"]))
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            assert_eq!(xc.len(), t["dcp"].as_array().unwrap().len());
            assert!(xc.windows(2).all(|w| w[0] < w[1]), "{xc:?}");
            let (xle, chord) = (t["Xle"].as_f64().unwrap(), t["chord"].as_f64().unwrap());
            all.extend(xc.iter().map(|x| xle + x * chord));
        }
    }
    all
}

/// Every strip's `"dcp"` of one case, in surface and strip order.
fn json_dcp(case: &Value) -> Vec<f64> {
    let mut all = Vec::new();
    for s in case["surfaces"].as_array().unwrap() {
        for t in s["strips"].as_array().unwrap() {
            let d = t["dcp"]
                .as_array()
                .unwrap_or_else(|| panic!("no dcp in strip {}", t["number"]));
            all.extend(d.iter().map(|x| x.as_f64().unwrap()));
        }
    }
    all
}

/// `got` rounds to each printed value; the counts agree.
fn rounds(what: &str, got: &[f64], printed: &[(f64, usize)]) -> usize {
    assert_eq!(got.len(), printed.len(), "{what}: vortex count");
    for (i, (g, (p, d))) in got.iter().zip(printed).enumerate() {
        let half = 0.5 * 10f64.powi(-(*d as i32));
        assert!(
            (g - p).abs() <= half * (1.0 + 1e-9) + 1e-12 * g.abs(),
            "{what}: vortex {}: {g:e} printed {p}",
            i + 1
        );
    }
    got.len()
}

/// The overrides that put run case 1 of `name` at AVL's trimmed state.
fn avl_state(name: &str) -> Vec<String> {
    let ft = &volar_testdata::reference_case(name).unwrap().forces[0];
    let mut args = vec![
        format!("--alpha={:e}", ft.scalar("Alpha").unwrap()),
        format!("--beta={:e}", ft.scalar("Beta").unwrap()),
    ];
    for (c, v) in &ft.controls {
        args.push(format!("--control={c}={v:e}"));
    }
    args
}

#[test]
fn dcp_rounds_to_avls_fe_listing() {
    let dir = runs_dir();
    let mut n = 0;
    for name in ["vanilla", "bd", "plane", "b737", "testdes"] {
        let file = format!("{name}.avl");
        let state = if name == "testdes" {
            Vec::new()
        } else {
            avl_state(name)
        };
        let mut args = vec!["solve", &file, "--json", "--elements"];
        args.extend(state.iter().map(String::as_str));
        let out = volar(&dir, &args);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let c = &v["cases"][0];
        let fe = std::fs::read_to_string(outputs_dir().join(format!("{name}/text/fe-1.txt")))
            .unwrap()
            .replace("\r\n", "\n");
        let got = json_dcp(c);
        assert_eq!(got.len() as u64, c["counts"]["vortices"].as_u64().unwrap());
        n += rounds(name, &got, &printed_dcp(&fe));
    }
    assert_eq!(n, 2467);
}

/// `v` with every strip's `"dcp"` and `"x_c"` and the `"bodies"` taken out.
fn without_dcp(mut v: Value) -> Value {
    for c in v["cases"].as_array_mut().unwrap() {
        for s in c["surfaces"].as_array_mut().unwrap() {
            for t in s["strips"].as_array_mut().unwrap() {
                t.as_object_mut().unwrap().remove("dcp");
                t.as_object_mut().unwrap().remove("x_c");
            }
        }
        c.as_object_mut().unwrap().remove("bodies");
    }
    v
}

/// The FE blocks of a listing (from the rule above "Vortex Strengths" to
/// the rule after the last vortex), and the listing without them.
fn fe_blocks(listing: &str) -> (Vec<&str>, String) {
    const RULE: &str = " ---------------------------------------------------------------\n";
    let (mut blocks, mut rest, mut at) = (Vec::new(), String::new(), 0);
    while let Some(i) = listing[at..].find(FE_HEAD) {
        let start = at + i;
        let body = start + RULE.len();
        let end = body + listing[body..].find(RULE).expect("FE's closing rule") + RULE.len();
        rest += &listing[at..start];
        blocks.push(&listing[start..end]);
        at = end;
    }
    rest += &listing[at..];
    (blocks, rest)
}

#[test]
fn every_case_matches_its_fe_listing() {
    assert_eq!(every_case("solve"), (51, 0, 26091));
}

/// T1692: `volar trim --elements` prints the FE listing after each trimmed
/// case, and its JSON gains `dcp` the same way.
#[test]
fn trim_prints_and_gives_elements() {
    assert_eq!(every_case("trim"), (51, 0, 26091));
}

/// Every run case of every sample through `volar COMMAND`: the JSON's
/// `dcp` against the `--elements` text, the JSON without `dcp` against the
/// plain JSON, the text without its FE blocks against the plain text.
/// Returns the cases, the skipped cases and the vortices checked.
fn every_case(command: &str) -> (usize, usize, usize) {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|f| f.strip_suffix(".run").map(str::to_string))
        .filter(|n| dir.join(format!("{n}.avl")).is_file())
        .collect();
    names.sort();
    names.push("testdes".into());
    let (mut cases, mut skipped, mut vortices) = (0, 0, 0);
    for name in &names {
        let file = format!("{name}.avl");
        let run = |extra: &[&str]| {
            let mut a = vec![command, file.as_str(), "--case", "all", "-q"];
            a.extend(extra);
            volar(&dir, &a)
        };
        let with = run(&["--json", "--elements"]);
        let plain = run(&["--json"]);
        assert_eq!(with.status.code(), plain.status.code(), "{name}");
        let with: Value = serde_json::from_slice(&with.stdout).unwrap();
        let plain: Value = serde_json::from_slice(&plain.stdout).unwrap();
        for c in plain["cases"].as_array().unwrap() {
            for s in c["surfaces"].as_array().unwrap() {
                for t in s["strips"].as_array().unwrap() {
                    assert!(t.get("dcp").is_none(), "{name}: dcp without --elements");
                    assert!(t.get("x_c").is_none(), "{name}: x_c without --elements");
                }
            }
        }
        let fe = text(&run(&["--elements"]).stdout);
        let (blocks, bare_text) = fe_blocks(&fe);
        let list = with["cases"].as_array().unwrap();
        assert_eq!(blocks.len(), list.len(), "{name}");
        for (c, l) in list.iter().zip(&blocks) {
            let what = format!("{command} {name} case {}", c["case"]);
            vortices += rounds(&what, &json_dcp(c), &printed_dcp(l));
            rounds(&format!("{what} X"), &json_x(c), &printed_x(l));
            cases += 1;
        }
        skipped += with["skipped"].as_array().unwrap().len();
        assert_eq!(without_dcp(with), plain, "{name}");
        // The text is the plain text with an FE block after each case.
        assert_eq!(bare_text, text(&run(&[]).stdout), "{command} {name}");
    }
    (cases, skipped, vortices)
}

/// Where an FE listing starts.
const FE_HEAD: &str =
    " ---------------------------------------------------------------\n Vortex Strengths";

fn mesh_of(path: &Path) -> Mesh {
    let case = volar_io::case::load(path).unwrap();
    let latin1 = volar_io::text::decode(&std::fs::read(path).unwrap()).latin1;
    Mesh::from_avl(&case.avl, path.parent().unwrap(), latin1).unwrap()
}

/// T2854: `--elements` also gives each body's loading (AVL's `DCPB`, which
/// `volar-aero`'s bdforc_port.rs compares with AVL bit for bit): with the
/// segment's length (stretched as Prandtl and Glauert do) and its two
/// radii it is the segment's force in `volar loads`, for every segment of
/// every case; models without bodies get no `"bodies"`.
#[test]
fn body_loading_is_the_segments_force() {
    let dir = runs_dir();
    let (mut segments, mut cases) = (0, 0);
    for (name, n) in [("bd", 7), ("bd2", 7), ("supra", 5)] {
        let file = format!("{name}.avl");
        let mesh = mesh_of(&dir.join(&file));
        assert!(!mesh.bodies.is_empty(), "{name}");
        for case in 1..=n {
            let case = case.to_string();
            let run = |a: &[&str]| -> Value {
                let mut args = a.to_vec();
                args.extend([&file, "--case", &case, "--json", "-q"]);
                let out = volar(&dir, &args);
                assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
                serde_json::from_slice(&out.stdout).unwrap()
            };
            let solved = run(&["solve", "--elements"]);
            assert!(run(&["solve"])["cases"][0].get("bodies").is_none());
            let c = &solved["cases"][0];
            let beta = (1.0 - c["state"]["Mach"].as_f64().unwrap().powi(2)).sqrt();
            let bodies = c["bodies"].as_array().unwrap();
            assert_eq!(bodies.len(), mesh.bodies.len(), "{name}");
            let loads = run(&["loads"]);
            let mut forces = loads["loads"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|l| l["kind"] == "body");
            for (b, body) in bodies.iter().zip(&mesh.bodies) {
                assert_eq!(b["name"], body.name.trim_end());
                let dcp = b["dcp"].as_array().unwrap();
                assert_eq!(dcp.len(), body.n_nodes - 1, "{name}");
                for (l, d) in dcp.iter().enumerate() {
                    let [p, q] = [0, 1].map(|k| &mesh.body_nodes[body.first_node + l + k]);
                    let (dx, dy, dz) = (
                        (q.point.x - p.point.x) / beta,
                        q.point.y - p.point.y,
                        q.point.z - p.point.z,
                    );
                    let scale = (dx * dx + dy * dy + dz * dz).sqrt() * (p.radius + q.radius);
                    let force = &forces.next().unwrap()["force"];
                    let of = |v: &Value| [0, 1, 2].map(|k| v[k].as_f64().unwrap());
                    let (got, want) = (of(d).map(|x| x * scale), of(force));
                    let peak = want.iter().fold(0.0f64, |a, x| a.max(x.abs()));
                    for (g, w) in got.iter().zip(want) {
                        assert!(
                            (g - w).abs() <= 1e-12 * peak,
                            "{name} case {case} segment {l}: {g:e} vs {w:e}"
                        );
                    }
                    segments += 1;
                }
            }
            assert!(forces.next().is_none(), "{name}: more forces");
            cases += 1;
        }
    }
    assert_eq!((cases, segments), (19, 289));
    let out = volar(&dir, &["solve", "--json", "--elements", "vanilla.avl"]);
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v["cases"][0].get("bodies").is_none());
}
