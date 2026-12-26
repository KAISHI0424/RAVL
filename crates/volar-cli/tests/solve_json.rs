//! T351: `volar solve --json`: the state, the total forces and each
//! surface's and strip's forces as one JSON object, numbers in the
//! geometry JSON's rules (shortest form that reads back to the same bits).
//!
//! - Every run case of every sample (`--case all`, plus AVL's default
//!   case of testdes; 46 of them trimmed, T759): each number reads back
//!   bit for bit to what `volar_aero` computes in this process for the same
//!   fresh solve or trim.
//! - The same numbers against the text listings (`volar solve --case all
//!   --strips`): each key sits on the column or label it names, to half a
//!   unit of the printed digit.
//! - `trim` (T770): every step of EXEC's Newton loop (state, step,
//!   residuals) equals `exec`'s bit for bit; a direct case lists EXEC's
//!   one step.
//! - Cases whose trim fails are listed under `skipped` with the text's
//!   message (exit code 1); `--json` refuses the text-listing flags
//!   (`--elements` adds strip Delta Cp instead, T1690).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_aero::{
    AxisOptions, Session, TRIM_ITERATIONS, case_constraints, exec, operating_point, references,
    solve, strip_force_blocks, total_force_values,
};
use volar_geom::mesh::Mesh;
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
    String::from_utf8_lossy(b).into_owned()
}

/// The f64 a JSON number (or the geometry JSON's non-finite strings)
/// stands for.
fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap(),
        Value::String(s) if s == "NaN" => f64::NAN,
        Value::String(s) if s == "Infinity" => f64::INFINITY,
        Value::String(s) if s == "-Infinity" => f64::NEG_INFINITY,
        _ => panic!("not a number: {v}"),
    }
}

/// `got` and `want` have the same bits (any NaN equals any NaN).
fn same(what: &str, got: &Value, want: f64) {
    let g = num(got);
    assert!(
        g.to_bits() == want.to_bits() || (g.is_nan() && want.is_nan()),
        "{what}: {g:e} vs {want:e}"
    );
}

/// The number printed right after `label` in `text` (Fortran may print it
/// right after the `=`).
fn printed(text: &str, label: &str) -> (f64, usize) {
    let at = text
        .find(label)
        .unwrap_or_else(|| panic!("no {label:?} in\n{text}"));
    token(text[at + label.len()..].trim_start())
}

/// A printed number at the start of `s`, and its digits after the point.
fn token(s: &str) -> (f64, usize) {
    let t = s.split_whitespace().next().unwrap();
    let decimals = t.split('.').nth(1).map_or(0, str::len);
    (t.parse().unwrap_or_else(|_| panic!("{t:?}")), decimals)
}

/// `value` rounds to the printed `(p, decimals)`.
fn rounds_to(what: &str, value: f64, (p, decimals): (f64, usize)) {
    let half = 0.5 * 10f64.powi(-(decimals as i32));
    assert!(
        (value - p).abs() <= half * (1.0 + 1e-9) + 1e-12 * value.abs(),
        "{what}: {value:e} printed {p}"
    );
}

/// The FT and strip-listing keys and the labels the text prints them by.
const STATE: [(&str, &str); 8] = [
    ("alpha", "Alpha ="),
    ("beta", "Beta  ="),
    ("Mach", "Mach  ="),
    ("pb/2V", " pb/2V ="),
    ("qc/2V", "qc/2V ="),
    ("rb/2V", " rb/2V ="),
    ("p'b/2V", "p'b/2V ="),
    ("r'b/2V", "r'b/2V ="),
];
const TOTALS: [(&str, &str); 16] = [
    ("CX", "CXtot ="),
    ("CY", "CYtot ="),
    ("CZ", "CZtot ="),
    ("Cl", "Cltot ="),
    ("Cm", "Cmtot ="),
    ("Cn", "Cntot ="),
    ("Cl'", "Cl'tot ="),
    ("Cn'", "Cn'tot ="),
    ("CL", "CLtot ="),
    ("CD", "CDtot ="),
    ("CDvis", "CDvis ="),
    ("CDind", "CDind ="),
    ("CLff", "CLff  ="),
    ("CDff", "CDff  ="),
    ("CYff", "CYff  ="),
    ("e", "    e ="),
];
const SURFACE: [(&str, &str); 7] = [
    ("CL", "CLsurf  ="),
    ("Cl", "Clsurf  ="),
    ("CY", "CYsurf  ="),
    ("Cm", "Cmsurf  ="),
    ("CD", "CDsurf  ="),
    ("Cn", "Cnsurf  ="),
    ("CDv", "CDvsurf ="),
];
const STRIP: [&str; 13] = [
    "Xle", "Yle", "Zle", "chord", "area", "c_cl", "ai", "cl_norm", "cl", "cd", "cdv", "cm_c4",
    "cm_LE",
];

/// Case `k`'s JSON against a fresh solve in this process, bit for bit.
fn against_aero(dir: &Path, name: &str, c: &Value) -> usize {
    let k = c["case"].as_u64().unwrap() as usize;
    let path = dir.join(format!("{name}.avl"));
    let bytes = std::fs::read(&path).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, dir).unwrap();
    let mesh = Mesh::from_avl(&file, dir, latin1).unwrap();
    let run = volar_io::case::load(&path).unwrap().run;
    let axes = AxisOptions::default();
    let n_controls = file.control_names().len();
    let deldes = vec![0.0; mesh.n_designs];
    // EXEC from a fresh session, the bodies set up about the case's own
    // reference point (T759); its steps are the JSON's `trim` (T770).
    let rc = case_constraints(&run, &file.header, n_controls, k - 1).unwrap();
    let start = Session::new().start(&rc, n_controls);
    let trimmed = exec(
        &file,
        &mesh,
        &rc.icon,
        &rc.conval,
        &start,
        &deldes,
        TRIM_ITERATIONS,
        axes,
        rc.xyz_ref,
    )
    .unwrap();
    let direct = operating_point(&run, &file.header, n_controls, k - 1, axes);
    let (point, solution) = match direct {
        Ok(point) => {
            // A direct case is solved as it is, not through EXEC; EXEC
            // takes one step on it.
            assert_eq!(trimmed.steps.len(), 1, "{name} case {k}");
            let solution = solve(&file, &mesh, &point, &deldes).unwrap();
            (point, solution)
        }
        Err(volar_aero::DirectError::Trimmed { .. }) => (trimmed.point, trimmed.solution),
        Err(e) => panic!("{name} case {k}: {e}"),
    };
    let refs = references(&file.header);
    let v = total_force_values(&point, &solution, refs, axes);
    let what = format!("{name} case {k}");
    let mut n = 0;
    let mut check = |key: String, got: &Value, want: f64| {
        same(&format!("{what} {key}"), got, want);
        n += 1;
    };
    // T770: every step's state, step and residuals.
    let trim = c["trim"].as_array().unwrap();
    assert_eq!(trim.len(), trimmed.steps.len(), "{what}");
    for (i, (j, t)) in trim.iter().zip(&trimmed.steps).enumerate() {
        assert_eq!(j.as_object().unwrap().len(), 7, "{what}");
        check(format!("trim {i} alpha"), &j["alpha"], t.alpha);
        check(format!("trim {i} beta"), &j["beta"], t.beta);
        for (x, w) in [t.wrot.x, t.wrot.y, t.wrot.z].iter().enumerate() {
            check(format!("trim {i} wrot {x}"), &j["wrot"][x], *w);
        }
        for (key, want) in [
            ("deflections", &t.delcon),
            ("step", &t.step),
            ("residuals", &t.residuals),
        ] {
            let got = j[key].as_array().unwrap();
            assert_eq!(got.len(), want.len(), "{what} trim {i} {key}");
            for (x, (g, w)) in got.iter().zip(want).enumerate() {
                check(format!("trim {i} {key} {x}"), g, *w);
            }
        }
        check(
            format!("trim {i} largest"),
            &j["largest_residual"],
            t.largest_residual,
        );
    }
    for (key, want) in [
        ("alpha", v.alpha),
        ("beta", v.beta),
        ("Mach", v.mach),
        ("pb/2V", v.pb2v),
        ("qc/2V", v.qc2v),
        ("rb/2V", v.rb2v),
        ("p'b/2V", v.pb2v_s),
        ("r'b/2V", v.rb2v_s),
    ] {
        check(key.into(), &c["state"][key], want);
    }
    assert_eq!(c["state"].as_object().unwrap().len(), 8);
    for (key, want) in [
        ("CX", v.cx),
        ("CY", v.cy),
        ("CZ", v.cz),
        ("Cl", v.cl_roll),
        ("Cm", v.cm),
        ("Cn", v.cn),
        ("Cl'", v.cl_roll_s),
        ("Cn'", v.cn_s),
        ("CL", v.cl),
        ("CD", v.cd),
        ("CDvis", v.cdv),
        ("CDind", v.cdi),
        ("CLff", v.clff),
        ("CDff", v.cdff),
        ("CYff", v.cyff),
        ("e", v.e),
    ] {
        check(key.into(), &c["totals"][key], want);
    }
    assert_eq!(c["totals"].as_object().unwrap().len(), 16);
    for (i, want) in [refs.sref, refs.cref, refs.bref].into_iter().enumerate() {
        let key = ["Sref", "Cref", "Bref"][i];
        check(key.into(), &c["reference"][key], want);
    }
    for (i, want) in point.xyz_ref.iter().enumerate() {
        check(format!("xyz {i}"), &c["reference"]["xyz"][i], *want);
    }
    let names = file.control_names();
    let controls = c["controls"].as_array().unwrap();
    assert_eq!(controls.len(), names.len(), "{what}");
    for ((j, n_), d) in controls.iter().zip(&names).zip(&point.delcon) {
        assert_eq!(j["name"], *n_, "{what}");
        check(format!("control {n_}"), &j["deflection"], *d);
    }
    let designs = c["designs"].as_array().unwrap();
    assert_eq!(designs.len(), file.design_names().len(), "{what}");
    assert_eq!(c["counts"]["surfaces"], mesh.surfaces.len());
    assert_eq!(c["counts"]["strips"], mesh.strips.len());
    assert_eq!(c["counts"]["vortices"], mesh.vortices.len());
    let blocks = strip_force_blocks(&mesh, &solution, point.xyz_ref, axes.dir());
    let surfaces = c["surfaces"].as_array().unwrap();
    assert_eq!(surfaces.len(), blocks.len(), "{what}");
    for (s, b) in surfaces.iter().zip(&blocks) {
        let r = &b.surface;
        assert_eq!(s["name"], r.name, "{what}");
        assert_eq!(s["chordwise"], b.n_chord, "{what}");
        for (key, want) in [
            ("area", r.area),
            ("mean_chord", r.mean_chord),
            ("CL", r.cl),
            ("CD", r.cd),
            ("Cm", r.cm),
            ("CY", r.cy),
            ("CY_stability", r.cy_stability),
            ("Cn", r.cn),
            ("Cl", r.cl_roll),
            ("CDv", r.cdv),
            ("CL_surface", r.cl_local),
            ("CD_surface", r.cd_local),
        ] {
            check(format!("{} {key}", r.name), &s[key], want);
        }
        let strips = s["strips"].as_array().unwrap();
        assert_eq!(strips.len(), b.strips.len(), "{what}");
        for (jj, (t, row)) in strips.iter().zip(&b.strips).enumerate() {
            assert_eq!(t["number"], b.first_strip + jj, "{what}");
            assert_eq!(t.as_object().unwrap().len(), 15, "{what}");
            let want = [
                row.le[0],
                row.le[1],
                row.le[2],
                row.chord,
                row.area,
                row.cnc,
                row.dwwake,
                row.cl_perp,
                row.cl,
                row.cd,
                row.cdv,
                row.cm_c4,
                row.cm_le,
            ];
            for (key, w) in STRIP.iter().zip(want) {
                check(format!("strip {} {key}", b.first_strip + jj), &t[*key], w);
            }
            check("xcp".into(), &t["xcp"], row.xcp_raw());
        }
    }
    n
}

/// Case `k`'s JSON against its text listing (FT and FS): each key on its
/// own label or column.
fn against_text(dir: &Path, name: &str, c: &Value, extra: &[String]) -> usize {
    let k = c["case"].as_u64().unwrap().to_string();
    let file = format!("{name}.avl");
    let mut args = vec!["solve", &file, "--case", &k, "--strips"];
    args.extend(extra.iter().map(String::as_str));
    let out = volar(dir, &args);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    against_listing(name, c, &text(&out.stdout))
}

/// The listings `--case all --strips` prints, one per case.
fn per_case(listing: &str) -> Vec<&str> {
    const HEAD: &str = " ---------------------------------------------------------------\n Vortex Lattice Output -- Total Forces\n";
    let starts: Vec<usize> = listing.match_indices(HEAD).map(|(i, _)| i).collect();
    assert_eq!(starts.first(), Some(&0));
    starts
        .iter()
        .zip(starts.iter().skip(1).chain([&listing.len()]))
        .map(|(a, b)| &listing[*a..*b])
        .collect()
}

/// [`against_text`] on a listing already printed.
fn against_listing(name: &str, c: &Value, listing: &str) -> usize {
    let k = c["case"].as_u64().unwrap().to_string();
    let what = format!("{name} case {k}");
    let (ft, fs) = listing.split_at(listing.find("Surface and Strip Forces").unwrap());
    let mut n = 0;
    for (key, label) in STATE {
        rounds_to(
            &format!("{what} {key}"),
            num(&c["state"][key]),
            printed(ft, label),
        );
        n += 1;
    }
    for (key, label) in TOTALS {
        rounds_to(
            &format!("{what} {key}"),
            num(&c["totals"][key]),
            printed(ft, label),
        );
        n += 1;
    }
    let title = ft
        .lines()
        .find_map(|l| l.strip_prefix(" Run case:"))
        .unwrap();
    assert_eq!(c["title"].as_str().unwrap(), title.trim(), "{what}");
    let blocks: Vec<&str> = fs.split("\n  Surface #").skip(1).collect();
    let surfaces = c["surfaces"].as_array().unwrap();
    assert_eq!(blocks.len(), surfaces.len(), "{what}");
    for (k, (s, block)) in surfaces.iter().zip(blocks).enumerate() {
        // T3113: the listing names an image after its surface, just above it.
        let of = |i: usize| surfaces[i]["name"].as_str().unwrap();
        let named = block.lines().next().unwrap().trim_end();
        assert!(named.ends_with(of(k)), "{what}: {named}");
        let image = named.ends_with(" (YDUP)").then(|| k - 1);
        assert_eq!(s["image_of"], serde_json::json!(image), "{what}: {named}");
        if let Some(i) = image {
            assert_eq!(format!("{} (YDUP)", of(i)), of(k), "{what}");
        }
        let (global, local) = block.split_at(block.find("referred to Ssurf, Cave").unwrap());
        for (key, label) in SURFACE {
            rounds_to(
                &format!("{what} {key}"),
                num(&s[key]),
                printed(global, label),
            );
            n += 1;
        }
        let cdi = num(&s["CD"]) - num(&s["CDv"]);
        rounds_to(&format!("{what} CDi"), cdi, printed(global, "CDisurf ="));
        rounds_to(
            &format!("{what} area"),
            num(&s["area"]),
            printed(global, "Ssurf ="),
        );
        rounds_to(
            &format!("{what} cave"),
            num(&s["mean_chord"]),
            printed(global, "Cave ="),
        );
        rounds_to(
            &format!("{what} CLl"),
            num(&s["CL_surface"]),
            printed(local, "CLsurf  ="),
        );
        rounds_to(
            &format!("{what} CDl"),
            num(&s["CD_surface"]),
            printed(local, "CDsurf  ="),
        );
        let (chord, _) = printed(global, "# Chordwise =");
        assert_eq!(s["chordwise"], chord as u64, "{what}");
        let rows: Vec<&str> = local
            .lines()
            .skip_while(|l| !l.contains("C.P.x/c"))
            .skip(1)
            .take_while(|l| !l.starts_with(" ---") && !l.trim().is_empty())
            .collect();
        let strips = s["strips"].as_array().unwrap();
        assert_eq!(rows.len(), strips.len(), "{what}");
        for (t, row) in strips.iter().zip(rows) {
            let mut fields = row.split_whitespace();
            assert_eq!(t["number"].to_string(), fields.next().unwrap(), "{what}");
            for key in STRIP {
                let f = fields.next().unwrap();
                rounds_to(&format!("{what} {row} {key}"), num(&t[key]), token(f));
                n += 1;
            }
            let xcp = num(&t["xcp"]);
            let printed = token(fields.next().unwrap());
            if xcp < 2.0 && xcp > -1.0 {
                rounds_to(&format!("{what} {row} xcp"), xcp, printed);
            } else {
                assert_eq!(printed.0, 999.0, "{what}");
            }
            n += 1;
        }
    }
    n
}

#[test]
fn every_case_reads_back_bit_for_bit() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|f| f.strip_suffix(".run").map(str::to_string))
        .filter(|n| dir.join(format!("{n}.avl")).is_file())
        .collect();
    names.sort();
    names.push("testdes".into());
    let (mut solved, mut skipped, mut bits, mut printed) = (0, 0, 0, 0);
    for name in &names {
        let file = format!("{name}.avl");
        let out = volar(&dir, &["solve", &file, "--case", "all", "--json"]);
        let v: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("{name}: {e}: {}", text(&out.stderr)));
        assert_eq!(v["file"], file);
        let run = v["skipped"].as_array().unwrap();
        let cases = v["cases"].as_array().unwrap();
        let want_code = if run.is_empty() { 0 } else { 1 };
        assert_eq!(out.status.code(), Some(want_code), "{name}");
        for s in run {
            let k = s["case"].as_u64().unwrap();
            // The text's message, word for word.
            let t = volar(&dir, &["solve", &file, "--case", &k.to_string()]);
            let msg = s["message"].as_str().unwrap();
            assert_eq!(
                text(&t.stderr),
                format!("volar solve: {msg}\n"),
                "{name} {k}"
            );
        }
        if name == "testdes" {
            assert_eq!(v["run"], Value::Null);
            assert_eq!(cases[0]["title"], "-unnamed-");
        } else {
            assert_eq!(v["run"], format!("{name}.run"));
        }
        // Every case's text listing, from one run.
        let listings = volar(&dir, &["solve", &file, "--case", "all", "--strips"]);
        assert_eq!(listings.status.code(), Some(want_code), "{name}");
        let listings = text(&listings.stdout);
        let listings = per_case(&listings);
        assert_eq!(listings.len(), cases.len(), "{name}");
        for (c, listing) in cases.iter().zip(listings) {
            bits += against_aero(&dir, name, c);
            printed += against_listing(name, c, listing);
        }
        solved += cases.len();
        skipped += run.len();
    }
    assert_eq!((solved, skipped, bits, printed), (51, 0, 66721, 60948));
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
fn trimmed_cases_at_avls_state_match_their_listings() {
    let dir = runs_dir();
    let mut printed = 0;
    for name in ["vanilla", "bd", "plane", "b737"] {
        let state = avl_state(name);
        let file = format!("{name}.avl");
        let mut args = vec!["solve", &file, "--json"];
        args.extend(state.iter().map(String::as_str));
        let out = volar(&dir, &args);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        let c = &v["cases"][0];
        // The controls set as given, bit for bit.
        let ft = &volar_testdata::reference_case(name).unwrap().forces[0];
        for (j, (n, d)) in c["controls"].as_array().unwrap().iter().zip(&ft.controls) {
            assert_eq!(j["name"], *n);
            same(n, &j["deflection"], *d);
        }
        printed += against_text(&dir, name, c, &state);
    }
    assert_eq!(printed, 4716);
}

#[test]
fn one_case_and_refused_flags() {
    let dir = runs_dir();
    // A case whose trim fails goes under `skipped`, with the text's message.
    let scratch =
        std::env::temp_dir().join(format!("volar-solve-json-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    for f in ["vanilla.avl", "sd7037.dat"] {
        std::fs::copy(dir.join(f), scratch.join(f)).unwrap();
    }
    let run = std::fs::read(dir.join("vanilla.run")).unwrap();
    let run = String::from_utf8_lossy(&run).replacen("=   1.16647", "=   9.00000", 1);
    assert!(
        run.contains("alpha        ->  CL          =   9.00000"),
        "{run}"
    );
    std::fs::write(scratch.join("vanilla.run"), run).unwrap();
    let out = volar(&scratch, &["solve", "vanilla.avl", "--json", "--case=all"]);
    assert_eq!(out.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let solved: Vec<u64> = v["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["case"].as_u64().unwrap())
        .collect();
    assert_eq!(solved, [2, 3, 4, 5]);
    let skipped = v["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0]["case"], 1);
    let one = volar(&scratch, &["solve", "vanilla.avl"]);
    assert_eq!(
        text(&one.stderr),
        format!("volar solve: {}\n", skipped[0]["message"].as_str().unwrap())
    );
    assert!(
        skipped[0]["message"]
            .as_str()
            .unwrap()
            .starts_with("run case 1 of vanilla.run: Cannot trim.  Alpha too large.  a =")
    );
    assert_eq!(text(&out.stderr), "");
    std::fs::remove_dir_all(&scratch).unwrap();
    let out = volar(&dir, &["solve", "circle.avl", "--json", "--case=1"]);
    assert_eq!(out.status.code(), Some(0));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["cases"].as_array().unwrap().len(), 1);
    assert_eq!(v["cases"][0]["case"], 1);
    assert_eq!(v["skipped"], serde_json::json!([]));
    // An error stops with the text's message and no JSON.
    let out = volar(&dir, &["solve", "testdes.avl", "--json", "--case=2"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert!(text(&out.stderr).starts_with("volar solve: "));
    for flag in ["--surfaces", "--strips", "--bodies"] {
        let out = volar(&dir, &["solve", "circle.avl", "--json", flag]);
        assert_eq!(out.status.code(), Some(2), "{flag}");
        assert!(
            text(&out.stderr).contains(&format!(
                "the argument '--json' cannot be used with '{flag}'"
            )),
            "{}",
            text(&out.stderr)
        );
    }
}

#[test]
fn overrides_reach_the_json() {
    let dir = runs_dir();
    let out = volar(
        &dir,
        &[
            "solve",
            "testdes.avl",
            "--json",
            "--alpha=-2.5",
            "--mach=0.3",
        ],
    );
    assert_eq!(out.status.code(), Some(0));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    same("alpha", &v["cases"][0]["state"]["alpha"], -2.5);
    same("Mach", &v["cases"][0]["state"]["Mach"], 0.3);
    assert!(num(&v["cases"][0]["totals"]["CL"]) < 0.0);
}
