//! T609: `volar check --names` lists the surfaces and bodies, and their
//! `YDUPLICATE` images, as AVL's `LOAD` prints them ("Building surface:
//! ...", "Building duplicate image-surface: ...", "Building body: ...",
//! "Building duplicate image-body: ..."), byte for byte (AVL's padding
//! blanks removed): for every sample, against the reference AVL logs; for
//! `tests/data/building-names/` (blanks, tabs, Latin-1, UTF-8,
//! 40-byte cuts, a dropped body, bodies before surfaces), against
//! `building-names.txt` (`building-names/run.sh`); and the names recorded
//! in `latin1.txt` and `image-names.txt`.

use std::path::Path;

use assert_cmd::Command;
use volar_testdata::{outputs_dir, sample_cases, sample_path, workspace_root};

const PREFIXES: [&[u8]; 4] = [
    b"  Building surface: ",
    b"  Building duplicate image-surface: ",
    b"  Building body: ",
    b"  Building duplicate image-body: ",
];

/// `volar check --names <file>` in `dir`: the "Building" lines it printed
/// (each with its two leading blanks) and the rest of stdout, after
/// checking it loads.
fn names(dir: &Path, file: &str) -> (Vec<Vec<u8>>, Vec<u8>) {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(["check", "--names", file])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{file}");
    let lines: Vec<&[u8]> = out.stdout.split(|&b| b == b'\n').collect();
    let n = lines
        .iter()
        .take_while(|l| PREFIXES.iter().any(|p| l.starts_with(p)))
        .count();
    let rest = lines[n..].join(&b'\n');
    (lines[..n].iter().map(|l| l.to_vec()).collect(), rest)
}

/// The same command without `--names`.
fn plain(dir: &Path, file: &str) -> Vec<u8> {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(["check", file])
        .output()
        .unwrap()
        .stdout
}

/// `l` without the first bytes of a UTF-8 character AVL's 40-byte cut
/// fell inside (AVL prints them; VOLAR drops that character, with a
/// warning). Latin-1 names are left alone.
fn without_partial(l: &[u8]) -> Vec<u8> {
    match std::str::from_utf8(l) {
        Err(e) if e.error_len().is_none() => l[..e.valid_up_to()].to_vec(),
        _ => l.to_vec(),
    }
}

fn trim_end(l: &[u8]) -> Vec<u8> {
    let n = l.iter().rposition(|&b| b != b' ').map_or(0, |i| i + 1);
    l[..n].to_vec()
}

#[test]
fn every_sample_lists_avls_lines() {
    let dir = sample_path("vanilla.avl").parent().unwrap().to_path_buf();
    let (mut files, mut lines, mut images, mut bodies) = (0, 0, 0, 0);
    for case in sample_cases() {
        let log_path = outputs_dir().join(&case).join("avl.log");
        let Ok(log) = std::fs::read(&log_path) else {
            continue;
        };
        let file = format!("{case}.avl");
        let bytes = std::fs::read(dir.join(&file)).unwrap();
        if volar_geom::input::load_avl_bytes(&bytes, &dir).is_err() {
            continue;
        }
        // AVL's lines of the first LOAD: before its summary (" Mach =").
        let mut want = Vec::new();
        for l in log.split(|&b| b == b'\n') {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            if l.starts_with(b" Mach =") {
                break;
            }
            if let Some(l) = l.strip_prefix(b" ")
                && PREFIXES.iter().any(|p| l.starts_with(p))
            {
                want.push(trim_end(l));
            }
        }
        let (got, rest) = names(&dir, &file);
        assert_eq!(
            got,
            want,
            "{case}:\n{}\nAVL:\n{}",
            String::from_utf8_lossy(&got.join(&b'\n')),
            String::from_utf8_lossy(&want.join(&b'\n'))
        );
        // The rest is the plain report.
        assert_eq!(rest, plain(&dir, &file), "{case}");
        files += 1;
        lines += got.len();
        images += got
            .iter()
            .filter(|l| l.starts_with(b"  Building duplicate"))
            .count();
        bodies += got.iter().filter(|l| l.starts_with(PREFIXES[2])).count();
    }
    // 55 samples load and have a log: 213 lines, 82 of them images, 10
    // bodies.
    assert_eq!((files, lines, images, bodies), (55, 213, 82, 10));
}

/// `<name> <tag> <hex>` lines of a scenario log, per file name.
fn recorded(log: &str) -> Vec<(String, String, Vec<u8>)> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data").join(log))
        .unwrap()
        .replace("\r\n", "\n");
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut p = l.split(' ');
            let (name, tag, value) = (p.next()?, p.next()?, p.next()?);
            // Counts ("lines 7", "surfaces 2") are not names.
            if tag == "lines" || tag == "surfaces" || value.len() % 2 != 0 {
                return None;
            }
            let hex = (0..value.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&value[i..i + 2], 16))
                .collect::<Result<Vec<u8>, _>>()
                .ok()?;
            Some((name.to_string(), tag.to_string(), hex))
        })
        .collect()
}

#[test]
fn scenario_files_list_avls_lines() {
    let dir = workspace_root().join("tests/data/building-names");
    let rec = recorded("building-names.txt");
    let text = std::fs::read_to_string(dir.join("../building-names.txt")).unwrap();
    let mut names_seen: Vec<String> = rec.iter().map(|r| r.0.clone()).collect();
    names_seen.dedup();
    let mut total = 0;
    for name in &names_seen {
        let want: Vec<Vec<u8>> = rec
            .iter()
            .filter(|r| &r.0 == name)
            .map(|r| r.2.clone())
            .collect();
        let count = text
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name} lines ")))
            .unwrap();
        assert_eq!(want.len().to_string(), count, "{name}");
        let (got, _) = names(&dir, &format!("{name}.avl"));
        assert_eq!(
            got,
            want,
            "{name}:\n{}\nAVL:\n{}",
            String::from_utf8_lossy(&got.join(&b'\n')),
            String::from_utf8_lossy(&want.join(&b'\n'))
        );
        total += got.len();
    }
    assert_eq!((names_seen.len(), total), (6, 33));
}

#[test]
fn latin1_and_image_name_scenarios() {
    // latin1/: the surface and body names AVL printed, in order.
    let dir = workspace_root().join("tests/data/avl-quirks/latin1");
    let rec = recorded("avl-quirks/latin1.txt");
    let mut files: Vec<String> = rec.iter().map(|r| r.0.clone()).collect();
    files.dedup();
    let mut checked = 0;
    for name in &files {
        let want: Vec<(String, Vec<u8>)> = rec
            .iter()
            .filter(|r| &r.0 == name && (r.1 == "surface" || r.1 == "body"))
            .map(|r| {
                let latin1 = name.starts_with('l');
                let bytes = if latin1 {
                    r.2.clone()
                } else {
                    without_partial(&r.2)
                };
                (r.1.clone(), bytes)
            })
            .collect();
        if want.is_empty() || !dir.join(format!("{name}.avl")).is_file() {
            continue;
        }
        let bytes = std::fs::read(dir.join(format!("{name}.avl"))).unwrap();
        if volar_geom::input::load_avl_bytes(&bytes, &dir).is_err() {
            continue;
        }
        let (got, _) = names(&dir, &format!("{name}.avl"));
        let got: Vec<(String, Vec<u8>)> = got
            .iter()
            .filter(|l| !l.starts_with(b"  Building duplicate"))
            .map(|l| {
                let kind = if l.starts_with(PREFIXES[0]) {
                    "surface"
                } else {
                    "body"
                };
                let p = if kind == "surface" {
                    PREFIXES[0]
                } else {
                    PREFIXES[2]
                };
                (kind.to_string(), l[p.len()..].to_vec())
            })
            .collect();
        assert_eq!(got, want, "latin1/{name}");
        checked += 1;
    }
    assert_eq!(checked, 7);
    // image-names/: the image line's name.
    let dir = workspace_root().join("tests/data/avl-quirks/image-names");
    let mut images = 0;
    for (name, tag, hex) in recorded("avl-quirks/image-names.txt") {
        if tag != "image-hex" {
            continue;
        }
        let (got, _) = names(&dir, &format!("{name}.avl"));
        let image: Vec<&Vec<u8>> = got.iter().filter(|l| l.starts_with(PREFIXES[1])).collect();
        assert_eq!(image.len(), 1, "{name}");
        let want = if name.contains("latin1") {
            hex
        } else {
            without_partial(&hex)
        };
        assert_eq!(
            image[0][PREFIXES[1].len()..],
            want[..],
            "image-names/{name}"
        );
        images += 1;
    }
    assert_eq!(images, 10);
}

#[test]
fn json_ignores_names_and_errors_print_none() {
    let dir = workspace_root().join("tests/data/building-names");
    let json = |extra: &[&str]| {
        let mut args = vec!["check", "--json", "k06_order.avl"];
        args.extend_from_slice(extra);
        Command::cargo_bin("volar")
            .unwrap()
            .current_dir(&dir)
            .args(&args)
            .output()
            .unwrap()
            .stdout
    };
    assert_eq!(json(&["--names"]), json(&[]));
    // A file AVL refuses: no names, the error only.
    let refused = workspace_root().join("tests/data/avl-quirks/two-sections");
    let bad = std::fs::read_dir(&refused)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.extension().is_some_and(|x| x == "avl")
                && volar_geom::input::load_avl_bytes(&std::fs::read(p).unwrap(), &refused).is_err()
        })
        .unwrap();
    let out = Command::cargo_bin("volar")
        .unwrap()
        .args(["check", "--names", &bad.display().to_string()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}
