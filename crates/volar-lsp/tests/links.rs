//! T509: links to AFILE/BFILE files and folding of SURFACE, BODY and
//! SECTION blocks.

use std::path::{Path, PathBuf};

use lsp_types::FoldingRange;
use proptest::prelude::*;
use volar_lsp::diagnostics::{avl_diagnostics, path_to_uri, uri_to_path};
use volar_lsp::layout::{Role, lsp_lines, roles};
use volar_lsp::links::{avl_folding, avl_links};
use volar_testdata::{runs_dir, workspace_root};

fn read(path: &Path) -> String {
    volar_io::text::decode(&std::fs::read(path).unwrap())
        .text
        .into_owned()
}

/// A fresh empty folder for one test.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-lsp-links-{}-{name}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn links_dump(text: &str, dir: &Path) -> String {
    let mut out = String::new();
    let lines = volar_lsp::layout::lsp_lines(text);
    for l in avl_links(text, dir) {
        let target = uri_to_path(l.target.as_ref().unwrap()).unwrap();
        let line: Vec<u16> = lines[l.range.start.line as usize].encode_utf16().collect();
        let name = String::from_utf16(
            &line[l.range.start.character as usize..l.range.end.character as usize],
        )
        .unwrap();
        // T2405: the tooltip starts with the name and holds the shape.
        let tip = l.tooltip.clone().unwrap();
        assert_eq!(
            tip,
            match volar_lsp::hover::shape_file_summary(&target) {
                Some((first, n)) => format!(
                    "{name}: {first}, {n} point{}.",
                    if n == 1 { "" } else { "s" }
                ),
                None => name.clone(),
            }
        );
        assert_eq!(
            target.components().collect::<Vec<_>>(),
            dir.join(&name).components().collect::<Vec<_>>()
        );
        out.push_str(&format!(
            "link {}:{}-{}:{} {name}\n",
            l.range.start.line + 1,
            l.range.start.character,
            l.range.end.line + 1,
            l.range.end.character
        ));
    }
    out
}

fn folds_dump(folds: &[FoldingRange]) -> String {
    folds
        .iter()
        .map(|f| format!("fold {}-{}\n", f.start_line + 1, f.end_line + 1))
        .collect()
}

#[test]
fn sample_snapshots() {
    for name in ["vanilla", "bd", "b737"] {
        let t = read(&runs_dir().join(format!("{name}.avl")));
        let got = links_dump(&t, &runs_dir()) + &folds_dump(&avl_folding(&t));
        let snap = workspace_root().join(format!("crates/volar-lsp/tests/links/{name}.txt"));
        if std::env::var("VOLAR_UPDATE_SNAPSHOTS").as_deref() == Ok("1") {
            std::fs::write(&snap, &got).unwrap();
            continue;
        }
        let want = std::fs::read_to_string(&snap)
            .unwrap()
            .replace("\r\n", "\n");
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn missing_file_gets_no_link_and_a_warning() {
    let d = scratch("missing");
    std::fs::write(d.join("there.dat"), "foil\n1 0\n0 0\n1 0\n").unwrap();
    let t = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1 4 1\nSECTION\n0 0 0 1 0\nAFILE\nthere.dat\nSECTION\n0 1 0 1 0\nAFILE\n  missing.dat\n";
    assert_eq!(links_dump(t, &d), "link 12:0-12:9 there.dat\n");
    let file = d.join("w.avl");
    std::fs::write(&file, t).unwrap();
    let warnings: Vec<String> = avl_diagnostics(t, Some(&file))
        .into_iter()
        .map(|w| format!("{} {}", w.range.start.line + 1, w.message))
        .collect();
    assert!(
        warnings
            .iter()
            .any(|w| w.starts_with("16 airfoil file not found: missing.dat")),
        "{warnings:?}"
    );
}

#[test]
fn quoted_names_with_blanks_and_bfile() {
    let d = scratch("quoted");
    std::fs::write(d.join("my foil.dat"), "foil\n1 0\n0 0\n1 0\n").unwrap();
    std::fs::write(d.join("fuse.dat"), "fuse\n1 0\n0 0.1\n0 -0.1\n1 0\n").unwrap();
    let t = "T\n0\n0 0 0\n1 1 1\n0 0 0\nBODY\nF\n9 1\nBFILE\n fuse.dat  ! the fuselage\nSURFACE\nW\n4 1 4 1\nSECTION\n0 0 0 1 0\nAFILE 0 1\n  \"my foil.dat\"  \n";
    assert_eq!(
        links_dump(t, &d),
        "link 10:1-10:9 fuse.dat\nlink 17:3-17:14 my foil.dat\n"
    );
    // T2405: the tooltips name the shape and its points.
    let tips: Vec<String> = avl_links(t, &d)
        .into_iter()
        .map(|l| l.tooltip.unwrap())
        .collect();
    assert_eq!(
        tips,
        ["fuse.dat: fuse, 4 points.", "my foil.dat: foil, 3 points."]
    );
    let link = &avl_links(t, &d)[1];
    assert!(
        link.target
            .as_ref()
            .unwrap()
            .as_str()
            .ends_with("/my%20foil.dat"),
        "{:?}",
        link.target
    );
    // An unclosed quote or an empty name gives no link.
    let bad = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1 4 1\nSECTION\n0 0 0 1 0\nAFILE\n\"my foil.dat\n";
    assert_eq!(links_dump(bad, &d), "");
}

#[test]
fn folding_on_a_small_file() {
    let t = "T\n0\n0 0 0\n1 1 1\n0 0 0\n#\nSURFACE\nW\n4 1\n\nSECTION\n0 0 0 1 0 4 1\n# note\nCONTROL\nf 1 .7 0 0 0 1\nSECTION\n0 1 0 1 0\n\n#\nBODY\nF\n9 1\nTRANSLATE\n0 0 0\nSURFACE\nV\n4 1 4 1\nSECTION\n0 0 0 1 0\nEOF\nSURFACE\nX\n";
    assert_eq!(
        folds_dump(&avl_folding(t)),
        "fold 7-17\nfold 11-15\nfold 16-17\nfold 20-24\nfold 25-29\nfold 28-29\n"
    );
    // A block on a single line does not fold; nothing after EOF folds.
    assert_eq!(
        folds_dump(&avl_folding("T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\n")),
        ""
    );
    assert_eq!(folds_dump(&avl_folding("")), "");
}

#[test]
fn every_sample_folds_from_a_block_keyword_to_a_significant_line() {
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.extension().and_then(|x| x.to_str()) != Some("avl") {
            continue;
        }
        let t = read(&p);
        let rs = roles(&t);
        let raw = lsp_lines(&t);
        let blocks = rs
            .iter()
            .filter(|r| matches!(r.role, Role::Keyword("SURF" | "BODY")))
            .count();
        let folds = avl_folding(&t);
        let mut block_folds = 0;
        for f in &folds {
            let start = rs
                .iter()
                .find(|r| r.line.number == f.start_line as usize + 1)
                .unwrap_or_else(|| panic!("{p:?} fold at {}", f.start_line + 1));
            assert!(
                matches!(start.role, Role::Keyword("SURF" | "BODY" | "SECT")),
                "{p:?} {}",
                f.start_line + 1
            );
            if matches!(start.role, Role::Keyword("SURF" | "BODY")) {
                block_folds += 1;
            }
            let end = raw[f.end_line as usize].trim_start();
            assert!(
                !end.is_empty() && !end.starts_with('#') && !end.starts_with('!'),
                "{p:?} fold ends on {}",
                f.end_line + 1
            );
        }
        assert_eq!(block_folds, blocks, "{p:?}");
        // Every link points at a file that exists.
        for l in avl_links(&t, &runs_dir()) {
            assert!(uri_to_path(l.target.as_ref().unwrap()).unwrap().is_file());
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// path_to_uri and uri_to_path are inverse for absolute paths.
    #[test]
    fn uri_round_trip(parts in proptest::collection::vec("[a-zA-Z0-9 _.%#?é-]{1,8}", 1..5)) {
        let parts: Vec<_> = parts.into_iter().filter(|p| p != "." && p != "..").collect();
        prop_assume!(!parts.is_empty());
        let p = PathBuf::from(format!("/{}", parts.join("/")));
        let uri = path_to_uri(&p).unwrap();
        prop_assert_eq!(uri_to_path(&uri).unwrap(), p);
    }
}

#[test]
fn windows_paths_get_a_leading_slash() {
    let uri = path_to_uri(Path::new("C:\\dev\\VOLAR\\a b.dat")).unwrap();
    assert_eq!(uri.as_str(), "file:///C:/dev/VOLAR/a%20b.dat");
    assert_eq!(
        uri_to_path(&uri).unwrap(),
        PathBuf::from("C:/dev/VOLAR/a b.dat")
    );
}

/// T2399: a misspelt AFILE name gets "Change to `sd7037.dat`" (preferred,
/// the only near .dat file), naming the line's diagnostics; a name whose
/// file exists, or lines outside the range, get none.
#[test]
fn misspelt_afile_gets_a_quick_fix() {
    let runs = volar_testdata::runs_dir();
    let dir = std::env::temp_dir().join(format!("volar-afile-fix-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs.join("sd7037.dat"), dir.join("sd7037.dat")).unwrap();
    std::fs::write(dir.join("far.dat"), "FAR\n").unwrap();
    let text = String::from_utf8_lossy(&std::fs::read(runs.join("vanilla.avl")).unwrap())
        .into_owned()
        .replace("\r\n", "\n");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[28], "sd7037.dat");
    let mut edited: Vec<String> = lines.iter().map(|l| (*l).to_string()).collect();
    edited[28] = "sd7073.dat".to_string();
    let edited = edited.join("\n") + "\n";
    let avl = dir.join("vanilla.avl");
    let uri: lsp_types::Uri = "file:///x/vanilla.avl".parse().unwrap();
    let published = volar_lsp::diagnostics::avl_diagnostics(&edited, Some(&avl));
    let fixes = volar_lsp::links::avl_file_fixes(&edited, &uri, &dir, (0, 1000), &published);
    assert_eq!(fixes.len(), 1, "{fixes:?}");
    let f = &fixes[0];
    assert_eq!(f.title, "Change to `sd7037.dat`");
    assert_eq!(f.is_preferred, Some(true));
    let edit = &f.edit.as_ref().unwrap().changes.as_ref().unwrap()[&uri][0];
    assert_eq!(edit.new_text, "sd7037.dat");
    assert_eq!(
        edit.range,
        lsp_types::Range::new(
            lsp_types::Position::new(28, 0),
            lsp_types::Position::new(28, 10)
        )
    );
    let named: Vec<u32> = f
        .diagnostics
        .iter()
        .flatten()
        .map(|d| d.range.start.line)
        .collect();
    assert!(named.iter().all(|&l| l == 28));
    // Outside the asked range, or with the right name: none.
    assert!(volar_lsp::links::avl_file_fixes(&edited, &uri, &dir, (0, 27), &published).is_empty());
    assert!(volar_lsp::links::avl_file_fixes(&text, &uri, &dir, (0, 1000), &[]).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

/// T2405: vanilla.avl's two AFILE links carry the shape's words.
#[test]
fn vanilla_afile_link_tooltips() {
    let t = String::from_utf8_lossy(&std::fs::read(runs_dir().join("vanilla.avl")).unwrap())
        .into_owned();
    let tips: Vec<(u32, String)> = avl_links(&t, &runs_dir())
        .into_iter()
        .map(|l| (l.range.start.line, l.tooltip.unwrap()))
        .collect();
    let tip = "sd7037.dat: SD7037, 160 points.".to_string();
    assert_eq!(tips, [(28, tip.clone()), (45, tip)]);
}

/// T2577: a NACA number that AVL misreads offers the real section as an
/// AFILE, for every section that has it.
#[test]
fn misread_naca_number_gets_a_quick_fix() {
    let dir = scratch("naca-fix");
    let path = dir.join("w.avl");
    let uri = path_to_uri(&path).unwrap();
    let head = "w\n0.0\n0 0 0.0\n1. 1. 1.\n0. 0. 0.\nSURFACE\nWing\n4 1.0 40 1.0\n";
    let text = format!(
        "{head}SECTION\n0 0 0 1 0\nNACA\n23012\n! note\nSECTION\n0 1 0 1 0\n  NACA 0.0 0.9\n  23012 ! mine\n\
         SECTION\n0 2 0 1 0\nNACA\n4012\nSECTION\n0 3 0 1 0\nNACA\n2412\n\
         SECTION\n0 4 0 1 0\nNACA\n23112\nSECTION\n0 5 0 1 0\nNACA\n23012\nAFILE\nx.dat\n"
    );
    let published = avl_diagnostics(&text, Some(&path));
    let fixes = |first: u32, last: u32| {
        volar_lsp::links::naca_fixes(&text, &uri, &dir, (first, last), &published)
    };
    let want = volar_geom::naca_airfoil::Naca::parse("23012")
        .unwrap()
        .file_text(100, volar_geom::naca_shape::TrailingEdge::Open);
    let edit = |line: u32, from: u32, to: u32, new: &str| {
        serde_json::json!({
            "range": {"start": {"line": line, "character": from}, "end": {"line": line, "character": to}},
            "newText": new,
        })
    };
    let edits = |file: &str| {
        serde_json::json!([
            edit(10, 0, 4, "AFILE"),
            edit(11, 0, 5, file),
            edit(15, 2, 6, "AFILE"),
            edit(16, 2, 7, file),
        ])
    };
    let argument = |a: &lsp_types::CodeAction| {
        let c = a.command.as_ref().unwrap();
        assert_eq!(c.command, "volar.useNacaAirfoil");
        assert_eq!(c.title, a.title);
        let [x] = &c.arguments.as_ref().unwrap()[..] else {
            panic!("one argument");
        };
        x.clone()
    };
    // From the SECTION, the keyword and the number line of either section.
    for line in [8, 9, 10, 11, 13, 14, 15, 16] {
        let all = fixes(line, line);
        assert_eq!(all.len(), 1, "line {line}");
        let a = &all[0];
        assert_eq!(
            a.title,
            "Use the real NACA 23012 for 2 sections (AFILE naca23012.dat)"
        );
        let marked = a.diagnostics.as_ref().unwrap();
        let lines: Vec<u32> = marked.iter().map(|d| d.range.start.line).collect();
        assert_eq!(lines, [9, 14]);
        let x = argument(a);
        assert_eq!(x["uri"], serde_json::json!(uri));
        assert_eq!(
            x["path"],
            dir.join("naca23012.dat").to_string_lossy().as_ref()
        );
        assert_eq!(x["file"], "naca23012.dat");
        assert_eq!(x["text"], want);
        assert_eq!(x["edits"], edits("naca23012.dat"));
    }
    // Not elsewhere, nor for 4012 (no such section), 2412 (read right) and a
    // NACA line that a later AFILE replaces.
    for line in [0, 12, 17, 18, 19, 20, 21, 24, 29, 30, 31, 32, 33, 34] {
        assert!(fixes(line, line).is_empty(), "line {line}");
    }
    let titles: Vec<String> = fixes(0, 1000).into_iter().map(|a| a.title).collect();
    assert_eq!(
        titles,
        [
            "Use the real NACA 23012 for 2 sections (AFILE naca23012.dat)",
            "Use the real NACA 23112 for 1 section (AFILE naca23112.dat)"
        ]
    );
    // The same file is used again; another one is left alone.
    std::fs::write(dir.join("naca23012.dat"), want.replace('\n', "\r\n")).unwrap();
    let x = argument(&fixes(8, 8)[0]);
    assert_eq!(
        (&x["file"], &x["text"]),
        (&"naca23012.dat".into(), &serde_json::Value::Null)
    );
    std::fs::write(dir.join("naca23012.dat"), "mine\n").unwrap();
    let x = argument(&fixes(8, 8)[0]);
    assert_eq!(
        (&x["file"], &x["text"]),
        (&"naca23012-2.dat".into(), &want.into())
    );
    assert_eq!(x["edits"], edits("naca23012-2.dat"));
    std::fs::remove_dir_all(&dir).unwrap();
}
