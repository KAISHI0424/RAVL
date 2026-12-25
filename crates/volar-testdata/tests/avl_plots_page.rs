//! T2885: docs/avl-plots.md names every item of AVL's plot menus, read from
//! the pinned AVL source, and only names controls the extension has.

use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

/// AVL's plot menus in the page's order: the source file, the line its FORMAT
/// starts with, whether the menu has two columns, and its count of items.
const MENUS: [(&str, &str, bool, usize); 10] = [
    ("aplottp.f", " 1010 FORMAT(", false, 14),
    ("aplotvl.f", " 2010 FORMAT(", true, 10),
    ("aplotvl.f", " 2020 FORMAT(", true, 9),
    ("aplotvl.f", " 2040  FORMAT(", true, 13),
    ("aplotvl.f", " 5500  FORMAT(", false, 12),
    ("aplotvl.f", " 1062 FORMAT(", false, 5),
    ("amode.f", " 1052 FORMAT(", false, 16),
    ("amode.f", " 2070   FORMAT(", false, 3),
    ("aplotmd.f", " 2041 FORMAT(", true, 17),
    ("plutil.f", " 2000 FORMAT(", false, 12),
];

/// The texts between quotes on a FORMAT's line.
fn literals(line: &str) -> Vec<&str> {
    line.split('\'').skip(1).step_by(2).collect()
}

/// The words of `text` with one space between, without the current value
/// that follows them.
fn words(text: &str) -> String {
    let text = text.split(" (").next().unwrap();
    let text = text.split("currently").next().unwrap();
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.trim_end_matches([':', ',']).trim_end().to_string()
}

/// The items of the FORMAT that starts with `head` in `source`.
fn menu(source: &str, head: &str, two_columns: bool) -> Vec<String> {
    let lines: Vec<&str> = source.lines().collect();
    let starts: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].starts_with(head))
        .collect();
    assert_eq!(starts.len(), 1, "{head}: {starts:?}");
    let first = starts[0];
    // A continued line has a mark in column 6.
    let continued = |l: &&&str| l.starts_with("     &");
    let body =
        std::iter::once(&lines[first]).chain(lines[first + 1..].iter().take_while(continued));
    let mut items = vec![];
    for line in body {
        let texts = literals(line);
        let Some(&text) = texts.first() else { continue };
        let heading = [
            "===",
            "---",
            "...",
            "Surfaces numbered",
            "Type ",
            "Select item",
        ];
        if heading.iter().any(|h| text.contains(h)) {
            continue;
        }
        if !two_columns {
            items.push(words(text));
            continue;
        }
        // Two spaces or more part the columns, and a key from its words.
        let line = texts.concat();
        let mut key = String::new();
        for piece in line.split("  ").map(str::trim).filter(|p| !p.is_empty()) {
            if piece.starts_with('(') {
                continue; // K's (Azimuth) and (Elevation)
            }
            key.push_str(piece);
            if piece.chars().any(char::is_lowercase) {
                items.push(words(&key));
                key.clear();
            } else {
                key.push(' ');
            }
        }
    }
    items
}

/// The rows of each table whose header is `| AVL's menu | In VOLAR |`.
fn tables(page: &str) -> Vec<Vec<(String, String)>> {
    let mut tables = vec![];
    let mut lines = page.lines();
    while let Some(line) = lines.next() {
        if line == "| AVL's menu | In VOLAR |" {
            assert_eq!(lines.next(), Some("|---|---|"));
            tables.push(
                lines
                    .by_ref()
                    .take_while(|l| l.starts_with('|'))
                    .map(|l| {
                        let row = l.strip_prefix("| `").unwrap().strip_suffix(" |").unwrap();
                        let (avl, volar) = row.split_once("` | ").unwrap();
                        (avl.to_string(), volar.to_string())
                    })
                    .collect(),
            );
        }
    }
    tables
}

#[test]
fn the_page_names_every_item_of_avls_plot_menus() {
    let tables = tables(&read("docs/avl-plots.md"));
    assert_eq!(tables.len(), MENUS.len());
    for ((file, head, two_columns, count), table) in MENUS.iter().zip(&tables) {
        let source = read(&format!("reference/avl-3.52/src/{file}"));
        let items = menu(&source, head, *two_columns);
        assert_eq!(items.len(), *count, "{file}{head} {items:?}");
        let named: Vec<&str> = table.iter().map(|(avl, _)| avl.as_str()).collect();
        assert_eq!(named, items, "{file}{head}");
        assert!(table.iter().all(|(_, volar)| !volar.trim().is_empty()));
    }
}

/// The texts between `mark`s in `text`.
fn marked<'a>(text: &'a str, mark: &str) -> Vec<&'a str> {
    text.split(mark).skip(1).step_by(2).collect()
}

/// Every source file of the extension below `dir`, tests left out.
fn sources(dir: &std::path::Path, all: &mut String) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().unwrap() != "test" {
                sources(&path, all);
            }
        } else if path.extension().is_some_and(|e| e == "ts" || e == "js") {
            all.push_str(&std::fs::read_to_string(&path).unwrap());
        }
    }
}

#[test]
fn the_page_names_controls_the_extension_has() {
    let page = read("docs/avl-plots.md").replace('\n', " ");
    let extension = workspace_root().join("editors/vscode");
    let mut code = String::new();
    sources(&extension.join("src/panels"), &mut code);
    sources(&extension.join("media"), &mut code);
    let commands = read("editors/vscode/package.json");
    let controls = marked(&page, "**");
    assert!(controls.len() > 60, "{}", controls.len());
    for name in controls {
        if name.starts_with("VOLAR: ") {
            assert!(
                commands.contains(&format!("\"title\": \"{name}\"")),
                "{name}"
            );
            continue;
        }
        // A button's or a box's own text, in the pages' scripts or their HTML.
        let forms = [
            format!("\"{name}\""),
            format!("\"{name} \""),
            format!("\" {name}\""),
            format!(">{name}<"),
        ];
        assert!(
            forms.iter().any(|f| code.contains(f)),
            "no control {name:?}"
        );
    }
    let options = read("docs/cli.md");
    for command in marked(&page, "`")
        .iter()
        .filter(|c| c.starts_with("volar "))
    {
        let mut words = command.split(' ').skip(1);
        let section = format!("volar {}", words.next().unwrap());
        assert!(options.contains(&section), "{command}");
        for option in words.filter(|w| w.starts_with("--")) {
            assert!(options.contains(option), "{command}");
        }
    }
}
