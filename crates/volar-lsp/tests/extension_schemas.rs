//! T2696: every `docs/schema/NAME.schema.json` is registered in the VS Code
//! extension's `package.json` (`contributes.jsonValidation`), in the files'
//! order. The extension's own tests check it too (T1409), but a new schema
//! comes with the Rust tests, where its missing entry went unseen (T2689).

use serde_json::Value;
use volar_testdata::workspace_root;

/// What is wrong with the registered `entries` for the schemas `names`
/// (sorted): each missing, unknown or misplaced one.
fn problems(names: &[String], entries: &[Value]) -> Vec<String> {
    let want: Vec<(String, String)> = names
        .iter()
        .map(|n| {
            (
                format!("*.volar-{n}.json"),
                format!("./out/schemas/{n}.schema.json"),
            )
        })
        .collect();
    let part = |e: &Value, key: &str| e[key].as_str().unwrap_or_default().to_string();
    let got: Vec<(String, String)> = entries
        .iter()
        .map(|e| (part(e, "fileMatch"), part(e, "url")))
        .collect();
    let mut out: Vec<String> = Vec::new();
    for (w, n) in want.iter().zip(names) {
        if !got.contains(w) {
            out.push(format!("{n}.schema.json is not registered"));
        }
    }
    for g in &got {
        if !want.contains(g) {
            out.push(format!("{} with {} is no schema's entry", g.0, g.1));
        }
    }
    if out.is_empty() && got != want {
        let k = got.iter().zip(&want).position(|(g, w)| g != w);
        let k = k.unwrap_or(want.len());
        out.push(format!("{} is out of order or there twice", got[k].0));
    }
    out
}

/// The schemas' names, sorted, and the extension's entries.
fn read() -> (Vec<String>, Vec<Value>) {
    let mut names: Vec<String> = std::fs::read_dir(workspace_root().join("docs/schema"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|f| f.strip_suffix(".schema.json").map(str::to_string))
        .collect();
    names.sort();
    let package = workspace_root().join("editors/vscode/package.json");
    let package: Value = serde_json::from_slice(&std::fs::read(package).unwrap()).unwrap();
    let entries = package["contributes"]["jsonValidation"].as_array().unwrap();
    (names, entries.clone())
}

#[test]
fn every_schema_is_registered() {
    let (names, entries) = read();
    assert!(names.iter().any(|n| n == "sweep-first"), "{names:?}");
    let found = problems(&names, &entries);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The check itself: an entry taken out, one too many, one moved, one twice
/// and one with another's file.
#[test]
fn a_wrong_list_is_named() {
    let (names, entries) = read();
    let at = names.iter().position(|n| n == "sweep-first").unwrap();
    let mut less = entries.clone();
    less.remove(at);
    assert_eq!(
        problems(&names, &less),
        ["sweep-first.schema.json is not registered"]
    );
    let mut fewer = names.clone();
    fewer.remove(at);
    let unknown = "*.volar-sweep-first.json with ./out/schemas/sweep-first.schema.json \
                   is no schema's entry";
    assert_eq!(problems(&fewer, &entries), [unknown]);
    let mut moved = entries.clone();
    moved.swap(at, at + 1);
    let next = &names[at + 1];
    assert_eq!(
        problems(&names, &moved),
        [format!(
            "*.volar-{next}.json is out of order or there twice"
        )]
    );
    let mut twice = entries.clone();
    twice.push(entries[0].clone());
    assert_eq!(problems(&names, &twice).len(), 1);
    let mut other = entries;
    other[at]["url"] = other[0]["url"].clone();
    assert_eq!(problems(&names, &other).len(), 2);
}
