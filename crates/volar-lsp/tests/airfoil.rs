//! T2581: the `volar/airfoil` request behind "New Airfoil File".

use std::path::Path;

use lsp_server::{Request, RequestId};
use serde_json::{Value, json};
use volar_geom::naca_airfoil::Naca;
use volar_geom::naca_shape::TrailingEdge;
use volar_lsp::Server;
use volar_lsp::airfoil::airfoil;

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-lsp-airfoil-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn answers_name_the_file_and_its_text() {
    let dir = scratch("names");
    let model = dir.join("w.avl");
    let answer = |name: &str, file: &str, text: Option<String>| json!({"name": name, "file": file, "path": dir.join(file).to_string_lossy(), "text": text});
    let text = |s: &Naca| Some(s.file_text(100, TrailingEdge::Open));
    for d in ["0012", "2412", "23012", "23112"] {
        let s = Naca::parse(d).unwrap();
        let want = answer(&format!("NACA {d}"), &format!("naca{d}.dat"), text(&s));
        // Blanks round it, and the digits' own thickness, change nothing.
        for input in [
            d.to_string(),
            format!("  {d}\t"),
            format!("{d} 12"),
            format!("{d} 12.0 %"),
        ] {
            assert_eq!(airfoil(&model, &input), want, "{input:?}");
        }
    }
    let s = Naca::parse("2412").unwrap().with_thickness(11.5).unwrap();
    for input in ["2412 11.5", "2412 11.5%", "2412  11.5 %"] {
        let want = answer(
            "NACA 2412 at 11.5 % thickness",
            "naca2412-t11.5.dat",
            text(&s),
        );
        assert_eq!(airfoil(&model, input), want, "{input:?}");
    }
    for (input, why) in [
        (
            "",
            "NACA : give the 4 or 5 digits of a NACA section, such as 2412 or 23012",
        ),
        (
            "naca 2412",
            "NACA naca: give the 4 or 5 digits of a NACA section, such as 2412 or 23012",
        ),
        (
            "../../x",
            "NACA ../../x: give the 4 or 5 digits of a NACA section, such as 2412 or 23012",
        ),
        (
            "4012",
            "NACA 4012: a camber (the first digit) needs its position (the second)",
        ),
        ("2412 thick", "NACA 2412: 'thick' is no thickness"),
        ("2412 11 5", "NACA 2412: '11 5' is no thickness"),
        ("2412 %", "NACA 2412: '%' is no thickness"),
        (
            "2412 0",
            "NACA 2412: a thickness of 0 %: it is above 0 and at most 40 (% of the chord)",
        ),
        (
            "2412 nan",
            "NACA 2412: a thickness of NaN %: it is above 0 and at most 40 (% of the chord)",
        ),
    ] {
        assert_eq!(airfoil(&model, input), json!({ "error": why }), "{input:?}");
    }
    // Nothing was written.
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn other_files_are_kept() {
    let dir = scratch("kept");
    let model = dir.join("w.avl");
    let file = |v: &Value| (v["file"].as_str().unwrap().to_string(), v["text"].is_null());
    let own = Naca::parse("2412")
        .unwrap()
        .file_text(100, TrailingEdge::Open);
    std::fs::write(dir.join("naca2412.dat"), "mine\n").unwrap();
    assert_eq!(
        file(&airfoil(&model, "2412")),
        ("naca2412-2.dat".into(), false)
    );
    // The same text, with either line ends, is the file wanted.
    for text in [own.clone(), own.replace('\n', "\r\n")] {
        std::fs::write(dir.join("naca2412-2.dat"), text).unwrap();
        assert_eq!(
            file(&airfoil(&model, "2412")),
            ("naca2412-2.dat".into(), true)
        );
    }
    // A folder of that name is no airfoil file either.
    std::fs::create_dir(dir.join("naca0012.dat")).unwrap();
    assert_eq!(
        file(&airfoil(&model, "0012")),
        ("naca0012-2.dat".into(), false)
    );
    for k in 2..100 {
        std::fs::write(dir.join(format!("naca0012-{k}.dat")), "mine\n").unwrap();
    }
    assert_eq!(
        airfoil(&model, "0012"),
        json!({"error": "naca0012.dat to naca0012-99.dat all hold something else"})
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_request() {
    let mut s = Server::new();
    let mut ask = |params: Value| {
        s.handle_request(Request::new(
            RequestId::from(3),
            "volar/airfoil".into(),
            params,
        ))
    };
    let model = scratch("request").join("w.avl");
    let uri = if cfg!(windows) {
        format!("file:///{}", model.to_string_lossy().replace('\\', "/"))
    } else {
        format!("file://{}", model.display())
    };
    let r = ask(json!({"textDocument": {"uri": uri}, "airfoil": "23012"}));
    assert_eq!(r.response_result.unwrap()["name"], "NACA 23012");
    // A model that is not on disk has no folder to write in.
    let r = ask(json!({"textDocument": {"uri": "untitled:w.avl"}, "airfoil": "23012"}));
    assert_eq!(r.response_result.unwrap(), Value::Null);
    for bad in [
        json!({"textDocument": {"uri": uri}}),
        json!({"airfoil": "23012"}),
        json!({"textDocument": {"uri": uri}, "airfoil": 23012}),
    ] {
        let e = ask(bad).response_result.unwrap_err();
        assert_eq!(
            (e.code, e.message.as_str()),
            (-32602, "bad volar/airfoil parameters")
        );
    }
    std::fs::remove_dir_all(Path::new(&model).parent().unwrap()).unwrap();
}
