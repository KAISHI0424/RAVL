//! T070: geometry export to JSON (`volar_geom::json`).
//!
//! - `vanilla` is snapshot-tested: `tests/snapshots/vanilla.json` holds the
//!   whole document (rewrite it with `VOLAR_UPDATE_SNAPSHOTS=1`). The text
//!   must match exactly on Linux; elsewhere every number must lie within
//!   1e-10 of the geometry size (libm's cos and sin differ there) and
//!   everything else must match exactly.
//! - The JSON itself, read back as plain values by field name, matches
//!   AVL 3.52's arrays in `reference/outputs/<case>/geom.txt` for every
//!   sample (bit for bit on Linux): the export carries AVL's geometry, not
//!   only VOLAR's.
//! - `from_json(to_json(mesh))` returns the same mesh bit for bit, for every
//!   sample and for random floats (proptest), NaN and infinities included
//!   (written as the strings "NaN", "Infinity", "-Infinity", never `null`).
//! - Bad documents are refused with exact messages.

#![cfg(feature = "json")]

use proptest::prelude::*;
use serde_json::Value;
use volar_geom::input::load_avl_bytes;
use volar_geom::json::{AXES, JsonError, SCHEMA, from_json, to_json, to_value};
use volar_geom::mesh::Mesh;
use volar_testdata::{GeomDump, outputs_dir, reference_geom, runs_dir};

fn mesh_of(case: &str) -> Mesh {
    let path = runs_dir().join(format!("{case}.avl"));
    let bytes = std::fs::read(&path).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &runs_dir()).unwrap_or_else(|e| panic!("{case}: {e}"));
    Mesh::from_avl(&file, &runs_dir(), latin1).unwrap_or_else(|e| panic!("{case}: {e}"))
}

/// Every sample that has a geometry dump.
fn cases() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(outputs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|d| d.join("geom.txt").is_file())
        .map(|d| d.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    out.sort();
    assert_eq!(out.len(), 55);
    out
}

/// The largest coordinate of the file's strip leading edges (and 1).
fn size(d: &GeomDump) -> f64 {
    d.strips
        .iter()
        .flat_map(|s| s.rle1.iter().chain(&s.rle2))
        .fold(1.0f64, |m, x| m.max(x.abs()))
}

/// Bit-exact mesh equality: `Debug` prints every float's shortest
/// round-trip text, so -0.0 and 0.0 differ there (unlike `==`), and a NaN
/// equals a NaN (unlike `==`; its payload is not compared).
fn same_bits(a: &Mesh, b: &Mesh) -> bool {
    format!("{a:?}") == format!("{b:?}")
}

struct Cmp<'a> {
    case: &'a str,
    tol: f64,
    values: usize,
}

impl Cmp<'_> {
    fn num(&mut self, what: &str, got: &Value, want: f64) {
        let got = got
            .as_f64()
            .unwrap_or_else(|| panic!("{}: {what}: not a number: {got}", self.case));
        let ok = if volar_testdata::GLIBC_MATH {
            got.to_bits() == want.to_bits()
        } else {
            (got - want).abs() <= self.tol
        };
        assert!(ok, "{}: {what}: JSON {got:e}, AVL {want:e}", self.case);
        self.values += 1;
    }
    fn v3(&mut self, what: &str, got: &Value, want: [f64; 3]) {
        let a = got
            .as_array()
            .unwrap_or_else(|| panic!("{}: {what}: not an array: {got}", self.case));
        assert_eq!(a.len(), 3, "{}: {what}", self.case);
        for (k, w) in want.into_iter().enumerate() {
            self.num(&format!("{what}[{}]", k + 1), &a[k], w);
        }
    }
    fn zero(&mut self, what: &str, got: &Value) {
        assert_eq!(got.as_f64(), Some(0.0), "{}: {what}", self.case);
        self.values += 1;
    }
}

fn uint(v: &Value) -> usize {
    usize::try_from(v.as_u64().unwrap_or_else(|| panic!("not an index: {v}"))).unwrap()
}

fn arr(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("not an array: {v}"))
}

/// Compare the JSON of one sample with AVL's dump; returns the number of
/// values compared.
fn check_against_avl(case: &str) -> usize {
    let d = reference_geom(case).unwrap();
    let doc = to_value(&mesh_of(case));
    assert_eq!(doc["schema"], Value::from(SCHEMA), "{case}");
    assert_eq!(doc["axes"], Value::from(AXES), "{case}");
    let m = &doc["mesh"];
    let mut c = Cmp {
        case,
        tol: 1e-10 * size(&d),
        values: 0,
    };
    assert_eq!(uint(&m["n_controls"]), d.controls.len(), "{case}");
    let surfaces = arr(&m["surfaces"]);
    assert_eq!(surfaces.len(), d.surfaces.len(), "{case}: surfaces");
    for (n, (s, w)) in surfaces.iter().zip(&d.surfaces).enumerate() {
        let at = format!("{case}: surface {}", n + 1);
        assert_eq!(s["reflected"], Value::Bool(w.imags == -1), "{at}");
        assert_eq!(
            (
                uint(&s["first_strip"]) + 1,
                uint(&s["n_span"]),
                uint(&s["first_vortex"]) + 1,
                uint(&s["n_chord"])
            ),
            (w.first_strip, w.strips, w.first_vortex, w.chordwise),
            "{at}"
        );
        if !w.name.contains('\u{fffd}') {
            assert_eq!(s["name"].as_str().unwrap().trim_end(), w.name, "{at}");
        }
    }
    let strips = arr(&m["strips"]);
    assert_eq!(strips.len(), d.strips.len(), "{case}: strips");
    for (j, (s, w)) in strips.iter().zip(&d.strips).enumerate() {
        let at = format!("strip {}", j + 1);
        assert_eq!(
            (
                uint(&s["surface"]) + 1,
                uint(&s["first_vortex"]) + 1,
                uint(&s["n_vortices"])
            ),
            (w.surface, w.first_vortex, w.vortices),
            "{case}: {at}"
        );
        c.v3(&format!("{at} RLE1"), &s["le_left"], w.rle1);
        c.v3(&format!("{at} RLE2"), &s["le_right"], w.rle2);
        c.v3(&format!("{at} RLE"), &s["le"], w.rle);
        c.num(&format!("{at} CHORD1"), &s["chord_left"], w.chord1);
        c.num(&format!("{at} CHORD2"), &s["chord_right"], w.chord2);
        c.num(&format!("{at} CHORD"), &s["chord"], w.chord);
        c.num(&format!("{at} WSTRIP"), &s["width"], w.width);
        let edges = arr(&s["incidence_edges"]);
        assert_eq!(edges.len(), 2, "{case}: {at}");
        c.num(&format!("{at} AINC1"), &edges[0], w.ainc1);
        c.num(&format!("{at} AINC2"), &edges[1], w.ainc2);
        c.num(&format!("{at} AINC"), &s["incidence"], w.ainc);
    }
    let vortices = arr(&m["vortices"]);
    assert_eq!(vortices.len(), d.vortices.len(), "{case}: vortices");
    for (i, (v, w)) in vortices.iter().zip(&d.vortices).enumerate() {
        let at = format!("vortex {}", i + 1);
        assert_eq!(
            (
                uint(&v["component"]),
                &v["enforce_flow_tangency"],
                &v["sees_freestream"]
            ),
            (
                w.component,
                &Value::Bool(w.enforce_normal),
                &Value::Bool(w.sees_freestream)
            ),
            "{case}: {at}"
        );
        c.v3(&format!("{at} RV1"), &v["left"], w.rv1);
        c.v3(&format!("{at} RV2"), &v["right"], w.rv2);
        c.v3(&format!("{at} RV"), &v["center"], w.rv);
        c.v3(&format!("{at} RC"), &v["control_point"], w.rc);
        c.v3(&format!("{at} RS"), &v["source_point"], w.rs);
        c.num(&format!("{at} DXV"), &v["dx"], w.dxv);
        c.num(&format!("{at} CHORDV"), &v["strip_chord"], w.chordv);
        c.num(&format!("{at} SLOPEC"), &v["slope_control"], w.slopec);
        c.num(&format!("{at} SLOPEV"), &v["slope_vortex"], w.slopev);
        // Normals are 1e-12 off Linux in mesh_assembly; they are unit
        // vectors, so the size-scaled tolerance (>= 1e-10) covers them.
        c.v3(&format!("{at} ENC"), &v["normal_control"], w.enc);
        c.v3(&format!("{at} ENV"), &v["normal_vortex"], w.env);
        let gains = arr(&v["control_gain"]);
        let enc_d = arr(&v["normal_control_d"]);
        let env_d = arr(&v["normal_vortex_d"]);
        assert_eq!(
            (gains.len(), enc_d.len(), env_d.len()),
            (d.controls.len(), d.controls.len(), d.controls.len()),
            "{case}: {at}"
        );
        for n in 0..d.controls.len() {
            let what = format!("{at} control {}", n + 1);
            match d.gain(i + 1, n + 1) {
                Some(r) => {
                    c.num(&format!("{what} DCONTROL"), &gains[n], r.dcontrol);
                    c.v3(&format!("{what} ENC_D"), &enc_d[n], r.enc_d);
                    c.v3(&format!("{what} ENV_D"), &env_d[n], r.env_d);
                }
                None => {
                    c.zero(&format!("{what} DCONTROL"), &gains[n]);
                    for k in 0..3 {
                        c.zero(&format!("{what} ENC_D"), &arr(&enc_d[n])[k]);
                        c.zero(&format!("{what} ENV_D"), &arr(&env_d[n])[k]);
                    }
                }
            }
        }
    }
    let bodies = arr(&m["bodies"]);
    let nodes = arr(&m["body_nodes"]);
    assert_eq!(
        (bodies.len(), nodes.len()),
        (d.bodies.len(), d.nodes.len()),
        "{case}: bodies"
    );
    for (b, (g, w)) in bodies.iter().zip(&d.bodies).enumerate() {
        let at = format!("body {}", b + 1);
        assert_eq!(
            (
                g["name"].as_str().unwrap(),
                uint(&g["first_node"]) + 1,
                uint(&g["n_nodes"])
            ),
            (w.name.as_str(), w.first_node, w.nodes),
            "{case}: {at}"
        );
        c.num(&format!("{at} ELBDY"), &g["length"], w.length);
        c.num(&format!("{at} SRFBDY"), &g["surface_area"], w.area);
        c.num(&format!("{at} VOLBDY"), &g["volume"], w.volume);
    }
    for (l, (g, w)) in nodes.iter().zip(&d.nodes).enumerate() {
        c.v3(
            &format!("node {} RL", l + 1),
            &g["point"],
            [w[0], w[1], w[2]],
        );
        c.num(&format!("node {} RADL", l + 1), &g["radius"], w[3]);
    }
    c.values
}

#[test]
fn vanilla_json_carries_avls_arrays() {
    // 41 strips x 16 values + 294 vortices x (19 + 6 normals + 7 x 4
    // controls), as in mesh_assembly (without the probe's strip axes).
    assert_eq!(
        check_against_avl("vanilla"),
        41 * 16 + 294 * (19 + 6 + 7 * 4)
    );
}

#[test]
fn every_samples_json_carries_avls_arrays() {
    let mut values = 0;
    for case in cases() {
        values += check_against_avl(&case);
    }
    assert!(values > 400_000, "{values}");
}

#[test]
fn every_sample_round_trips_bit_for_bit() {
    for case in cases() {
        let m = mesh_of(&case);
        let text = to_json(&m);
        assert!(text.ends_with("}\n"), "{case}");
        assert!(!text.contains("null"), "{case}: null in the JSON");
        let back = from_json(&text).unwrap_or_else(|e| panic!("{case}: {e}"));
        assert!(same_bits(&back, &m), "{case}");
        // Writing the read-back mesh gives the same text.
        assert_eq!(to_json(&back), text, "{case}");
        // The value form is the same document.
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            to_value(&m),
            "{case}"
        );
    }
}

/// Compare two JSON values: numbers within `tol`, everything else exact.
fn close(path: &str, got: &Value, want: &Value, tol: f64) {
    match (got, want) {
        (Value::Number(g), Value::Number(w)) if g.is_f64() || w.is_f64() => {
            let (g, w) = (g.as_f64().unwrap(), w.as_f64().unwrap());
            assert!((g - w).abs() <= tol, "{path}: {g:e} vs {w:e}");
        }
        (Value::Array(g), Value::Array(w)) => {
            assert_eq!(g.len(), w.len(), "{path}: length");
            for (k, (a, b)) in g.iter().zip(w).enumerate() {
                close(&format!("{path}[{k}]"), a, b, tol);
            }
        }
        (Value::Object(g), Value::Object(w)) => {
            assert_eq!(
                g.keys().collect::<Vec<_>>(),
                w.keys().collect::<Vec<_>>(),
                "{path}: keys"
            );
            for (k, a) in g {
                close(&format!("{path}.{k}"), a, &w[k], tol);
            }
        }
        _ => assert_eq!(got, want, "{path}"),
    }
}

#[test]
fn vanilla_snapshot() {
    let path =
        volar_testdata::workspace_root().join("crates/volar-geom/tests/snapshots/vanilla.json");
    let text = to_json(&mesh_of("vanilla"));
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    if volar_testdata::GLIBC_MATH {
        assert!(
            text == want,
            "vanilla.json differs; rerun with VOLAR_UPDATE_SNAPSHOTS=1 and review the diff"
        );
    } else {
        let tol = 1e-10 * size(&reference_geom("vanilla").unwrap());
        close(
            "vanilla",
            &serde_json::from_str(&text).unwrap(),
            &serde_json::from_str(&want).unwrap(),
            tol,
        );
    }
    // The snapshot itself reads back to the mesh (within the same bounds).
    let snap = from_json(&want).unwrap();
    assert_eq!(snap.vortices.len(), 294);
    assert_eq!(snap.strips.len(), 41);
    assert_eq!(snap.n_controls, 4);
}

#[test]
fn the_document_layout_is_fixed() {
    let doc = to_value(&mesh_of("vanilla"));
    let top: Vec<&String> = doc.as_object().unwrap().keys().collect();
    assert_eq!(top, ["axes", "mesh", "schema"]);
    let mesh: Vec<&String> = doc["mesh"].as_object().unwrap().keys().collect();
    assert_eq!(
        mesh,
        [
            "bodies",
            "body_nodes",
            "n_controls",
            "n_designs",
            "strips",
            "surfaces",
            "vortices"
        ]
    );
    // Vectors are plain [x, y, z] arrays.
    let le = &doc["mesh"]["strips"][0]["le"];
    assert_eq!(arr(le).len(), 3);
    assert!(arr(le).iter().all(Value::is_f64));
    // The pretty text starts with the schema fields in struct order.
    let text = to_json(&mesh_of("vanilla"));
    assert!(
        text.starts_with(
            "{\n  \"schema\": 1,\n  \"axes\": \"x aft, y right, z up\",\n  \"mesh\": {\n"
        ),
        "{}",
        &text[..80]
    );
}

#[test]
fn an_empty_mesh_round_trips() {
    let m = Mesh::default();
    let text = to_json(&m);
    assert_eq!(
        text,
        "{\n  \"schema\": 1,\n  \"axes\": \"x aft, y right, z up\",\n  \"mesh\": {\n    \
         \"n_controls\": 0,\n    \"n_designs\": 0,\n    \"surfaces\": [],\n    \"strips\": [],\n    \
         \"vortices\": [],\n    \"bodies\": [],\n    \"body_nodes\": []\n  }\n}\n"
    );
    assert!(same_bits(&from_json(&text).unwrap(), &m));
    // A file without surfaces (supraf) gives a mesh with no elements.
    let s = mesh_of("supraf");
    assert!(same_bits(&from_json(&to_json(&s)).unwrap(), &s));
}

/// T315 added the design sensitivities (`n_designs`, `incidence_g`,
/// `normal_control_g`, `normal_vortex_g`); a document written before them
/// still reads, as a mesh without design variables.
#[test]
fn documents_without_design_fields_still_read() {
    let m = mesh_of("vanilla");
    assert_eq!(m.n_designs, 0);
    let mut doc = to_value(&m);
    let mesh = doc["mesh"].as_object_mut().unwrap();
    assert!(mesh.remove("n_designs").is_some());
    for s in mesh["strips"].as_array_mut().unwrap() {
        assert!(s.as_object_mut().unwrap().remove("incidence_g").is_some());
    }
    for v in mesh["vortices"].as_array_mut().unwrap() {
        let v = v.as_object_mut().unwrap();
        assert!(v.remove("normal_control_g").is_some());
        assert!(v.remove("normal_vortex_g").is_some());
    }
    let text = serde_json::to_string(&doc).unwrap();
    assert!(!text.contains("_g\""), "every design field removed");
    assert!(same_bits(&from_json(&text).unwrap(), &m));
    // A mesh with design variables keeps them through a round trip.
    let d = mesh_of("testdes");
    assert_eq!(d.n_designs, 5);
    assert!(
        d.strips
            .iter()
            .any(|s| s.incidence_g.iter().any(|&g| g != 0.0))
    );
    assert!(
        d.vortices
            .iter()
            .any(|v| v.normal_control_g.iter().any(|g| g.x != 0.0))
    );
    assert!(same_bits(&from_json(&to_json(&d)).unwrap(), &d));
}

fn err(text: &str) -> String {
    from_json(text).unwrap_err().to_string()
}

const EMPTY_MESH: &str =
    r#"{"n_controls":0,"surfaces":[],"strips":[],"vortices":[],"bodies":[],"body_nodes":[]}"#;

#[test]
fn bad_documents_are_refused() {
    let doc = |schema: &str, axes: &str, mesh: &str| {
        format!(r#"{{"schema":{schema},"axes":"{axes}","mesh":{mesh}}}"#)
    };
    assert!(from_json(&doc("1", AXES, EMPTY_MESH)).is_ok());
    assert_eq!(
        err(&doc("2", AXES, EMPTY_MESH)),
        "geometry JSON: schema 2, expected 1"
    );
    assert!(matches!(
        from_json(&doc("0", AXES, EMPTY_MESH)),
        Err(JsonError::Schema(0))
    ));
    assert_eq!(
        err(&doc("1", "x fwd", EMPTY_MESH)),
        "geometry JSON: axes \"x fwd\", expected \"x aft, y right, z up\""
    );
    assert_eq!(
        err(""),
        "geometry JSON: EOF while parsing a value at line 1 column 0"
    );
    assert_eq!(
        err("[]"),
        "geometry JSON: invalid length 0, expected struct Doc with 3 elements at line 1 column 2"
    );
    assert_eq!(
        err("\"mesh\""),
        "geometry JSON: invalid type: string \"mesh\", expected struct Doc at line 1 column 6"
    );
    assert_eq!(
        err(r#"{"schema":1,"axes":"x aft, y right, z up"}"#),
        "geometry JSON: missing field `mesh` at line 1 column 42"
    );
    assert_eq!(
        err(&doc("1", AXES, EMPTY_MESH).replace("{\"schema\"", "{\"extra\":0,\"schema\"")),
        "geometry JSON: unknown field `extra`, expected one of `schema`, `axes`, `mesh` at line 1 column 8"
    );
    assert_eq!(
        err(&doc("-1", AXES, EMPTY_MESH)),
        "geometry JSON: invalid value: integer `-1`, expected u32 at line 1 column 12"
    );
    assert_eq!(
        err(&doc(
            "1",
            AXES,
            &EMPTY_MESH.replace("\"n_controls\":0,", "")
        )),
        "geometry JSON: missing field `n_controls` at line 1 column 118"
    );
    // A trailing comma or trailing text is not JSON.
    assert!(matches!(
        from_json(&format!("{} x", doc("1", AXES, EMPTY_MESH))),
        Err(JsonError::Parse(_))
    ));
}

#[test]
fn non_finite_values_round_trip_as_strings() {
    let mut m = mesh_of("vanilla");
    m.vortices[3].dx = f64::NAN;
    m.strips[0].chord = f64::INFINITY;
    m.vortices[5].aft_nodes[1].z_lower = f64::NEG_INFINITY;
    m.vortices[6].normal_control_d[2].y = -f64::NAN;
    m.body_nodes.clear();
    let text = to_json(&m);
    assert!(!text.contains("null"));
    assert_eq!(text.matches("\"NaN\"").count(), 2);
    assert_eq!(text.matches("\"Infinity\"").count(), 1);
    assert_eq!(text.matches("\"-Infinity\"").count(), 1);
    assert!(text.contains("\"dx\": \"NaN\","), "dx");
    let back = from_json(&text).unwrap();
    assert!(same_bits(&back, &m));
    assert!(back.vortices[3].dx.is_nan());
    assert_eq!(back.strips[0].chord, f64::INFINITY);
    assert_eq!(back.vortices[5].aft_nodes[1].z_lower, f64::NEG_INFINITY);
    assert_eq!(back.vortices[3].dx.to_bits(), f64::NAN.to_bits());
    assert_eq!(to_json(&back).replace("-NaN", "NaN"), text);
    // The value form carries the same strings.
    let v = to_value(&m);
    assert_eq!(v["mesh"]["vortices"][3]["dx"], Value::from("NaN"));
    assert_eq!(v["mesh"]["strips"][0]["chord"], Value::from("Infinity"));
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), v);

    // null, other spellings and other strings are refused where a number
    // belongs; the strings are not numbers anywhere else.
    let good = to_json(&Mesh::default());
    assert!(from_json(&good).is_ok());
    let with_dx = |x: &str| text.replacen("\"dx\": \"NaN\"", &format!("\"dx\": {x}"), 1);
    assert!(from_json(&with_dx("\"NaN\"")).is_ok());
    assert!(from_json(&with_dx("1e300")).is_ok());
    assert!(from_json(&with_dx("7")).is_ok());
    for bad in [
        "null",
        "\"nan\"",
        "\"inf\"",
        "\"+Infinity\"",
        "\" NaN\"",
        "\"1.5\"",
        "true",
        "[]",
    ] {
        let e = err(&with_dx(bad));
        assert!(
            e.contains(", expected f64 or \"NaN\", \"Infinity\", \"-Infinity\" at line "),
            "{bad}: {e}"
        );
    }
    assert_eq!(
        err(&with_dx("null")).split(" at line").next().unwrap(),
        "geometry JSON: invalid type: null, expected f64 or \"NaN\", \"Infinity\", \"-Infinity\""
    );
    assert_eq!(
        err(&with_dx("\"nan\"")).split(" at line").next().unwrap(),
        "geometry JSON: invalid value: string \"nan\", expected f64 or \"NaN\", \"Infinity\", \"-Infinity\""
    );
    assert_eq!(
        err(r#"{"schema":"NaN","axes":"x aft, y right, z up","mesh":{}}"#),
        "geometry JSON: invalid type: string \"NaN\", expected u32 at line 1 column 15"
    );
}

fn finite() -> impl Strategy<Value = f64> {
    prop_oneof![
        any::<f64>().prop_filter("finite", |x| x.is_finite()),
        Just(-0.0),
        Just(f64::MIN_POSITIVE),
        Just(f64::MIN_POSITIVE / 8.0),
        Just(f64::MAX),
        Just(-f64::MAX),
        Just(5e-324),
    ]
}

fn any_float() -> impl Strategy<Value = f64> {
    prop_oneof![
        8 => finite(),
        1 => Just(f64::NAN),
        1 => Just(f64::INFINITY),
        1 => Just(f64::NEG_INFINITY),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Any floats in any field come back with the same bits (NaN as NaN).
    #[test]
    fn floats_round_trip_bit_for_bit(xs in prop::collection::vec(any_float(), 12), names in "[ -~]{0,20}") {
        let mut m = mesh_of("vanilla");
        m.surfaces[0].name = names;
        m.surfaces[1].area = xs[0];
        m.strips[5].le.x = xs[1];
        m.strips[5].le.y = xs[2];
        m.strips[7].polar = [xs[3], xs[4], xs[5], xs[6], xs[7], xs[8]];
        m.vortices[10].control_gain[0] = xs[9];
        m.vortices[11].normal_vortex_d[1].z = xs[10];
        m.vortices[12].aft_nodes[1].z_upper = xs[11];
        let text = to_json(&m);
        prop_assert!(!text.contains("null"));
        let back = from_json(&text).unwrap();
        prop_assert!(same_bits(&back, &m));
        prop_assert_eq!(to_json(&back), text);
    }
}
