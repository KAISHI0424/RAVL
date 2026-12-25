//! T1552: `volar sweep FILE --models DIR` writes every geometry of a sweep
//! as an `.avl` file with the files it needs; AVL 3.52 opened the ones
//! recorded in tests/data/sweepmodels.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_aero::sweep::{read_sweep_file_csv, sweep_models};
use volar_testdata::{runs_dir, workspace_root};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-models-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("out")).unwrap();
    dir
}

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

/// The exit code, stdout and stderr.
fn said(out: &Output) -> (Option<i32>, String, String) {
    let text = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

/// Every file under `dir`, relative to it with `/`, sorted.
fn files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                todo.push(p);
            } else {
                let p = p.strip_prefix(dir).unwrap().display().to_string();
                out.push(p.replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

/// A folder with b737 and the sweep file of tests/data/sweepmodels.
fn b737(tag: &str) -> PathBuf {
    let dir = scratch(tag);
    for name in ["b737.avl", "b737.mass", "b737.run", "a1.dat"] {
        std::fs::copy(runs_dir().join(name), dir.join(name)).unwrap();
    }
    let data = workspace_root().join("tests/data/sweepmodels");
    std::fs::copy(data.join("b737.toml"), dir.join("b737.toml")).unwrap();
    dir
}

#[test]
fn the_models_are_those_avl_opened() {
    let dir = b737("avl");
    let data = workspace_root().join("tests/data/sweepmodels");
    let out = volar(&dir, &["sweep", "b737.toml", "--models", "out"]);
    let line = "volar sweep: 2 models for 4 points in out\n";
    assert_eq!(said(&out), (Some(0), String::new(), line.to_string()));
    assert_eq!(
        files(&dir.join("out")),
        [
            "a1.dat",
            "model-1.avl",
            "model-1.mass",
            "model-1.run",
            "model-2.avl",
            "model-2.mass",
            "model-2.run",
            "models.csv"
        ]
    );
    let read = |p: PathBuf| std::fs::read(p).unwrap();
    for m in ["1", "2"] {
        let written = |ext: &str| read(dir.join(format!("out/model-{m}.{ext}")));
        assert!(written("avl") == read(data.join(format!("model-{m}.avl"))));
        assert!(written("mass") == read(dir.join("b737.mass")));
        assert!(written("run") == read(dir.join("b737.run")));
    }
    assert!(read(dir.join("out/a1.dat")) == read(dir.join("a1.dat")));
    assert_eq!(
        String::from_utf8(read(dir.join("out/models.csv"))).unwrap(),
        "model,Wing.section2.chord,alpha,Sref\n\
         model-1.avl,15,0,1200\n\
         model-1.avl,15,2,1200\n\
         model-2.avl,16,0,1280\n\
         model-2.avl,16,2,1280\n"
    );

    // Read back, they are the models the sweep solves.
    let models = sweep_models(&dir.join("b737.toml")).unwrap();
    assert_eq!(models.model_of, [0, 0, 1, 1]);
    assert_eq!(models.files.len(), 2);
    for (k, want) in models.files.iter().enumerate() {
        let bytes = read(dir.join(format!("out/model-{}.avl", k + 1)));
        let got = volar_geom::input::load_avl_bytes(&bytes, &dir.join("out")).unwrap();
        assert_eq!(got.header.sref, [1200.0, 1280.0][k]);
        assert_eq!(got.surfaces[0].sections[1].chord, [15.0, 16.0][k]);
        // The lines in the file differ; written again, the texts agree.
        let text = |f| volar_io::avl::write_avl(f).unwrap();
        assert_eq!(text(&got), text(want));
    }

    // AVL's totals of the written models are the sweep's at alpha 2.
    let out = volar(&dir, &["sweep", "b737.toml", "--no-summary", "--quiet"]);
    let table = read_sweep_file_csv(&said(&out).1).unwrap();
    for (row, m) in [(1, "1"), (3, "2")] {
        let ft = String::from_utf8(read(data.join(format!("ft-{m}.txt")))).unwrap();
        let printed = |label: &str| -> f64 {
            let (_, rest) = ft.split_once(label).unwrap();
            let v = rest.trim_start().trim_start_matches('=');
            v.split_whitespace().next().unwrap().parse().unwrap()
        };
        let values = table.rows[row].result.as_ref().unwrap();
        for (column, label, half) in [
            ("CL", "CLtot", 5e-6),
            ("CD", "CDind", 5e-8),
            ("trim(elevator)", "elevator", 5e-6),
        ] {
            let k = table.outputs.iter().position(|c| c == column).unwrap();
            let (g, w) = (values[k], printed(label));
            assert!(
                (g - w).abs() <= half * (1.0 + 1e-9),
                "model {m} {column}: {g}, AVL {w}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A sweep that changes nothing of the model writes the model once; the
/// folder may be the model's own.
#[test]
fn one_model_when_no_model_value_is_swept() {
    let dir = scratch("one");
    let data = workspace_root().join("tests/data/sweepfile");
    for name in ["sub.avl", "sub.dat", "sub.run", "sweep.toml"] {
        std::fs::copy(data.join(name), dir.join(name)).unwrap();
    }
    let out = volar(&dir, &["sweep", "sweep.toml", "--models", "."]);
    let line = "volar sweep: 1 model for 6 points in .\n";
    assert_eq!(said(&out), (Some(0), String::new(), line.to_string()));
    assert_eq!(
        files(&dir),
        [
            "model-1.avl",
            "model-1.run",
            "models.csv",
            "sub.avl",
            "sub.dat",
            "sub.run",
            "sweep.toml"
        ]
    );
    let text = std::fs::read_to_string(dir.join("models.csv")).unwrap();
    assert_eq!(text.lines().count(), 7);
    assert!(text.lines().skip(1).all(|l| l.starts_with("model-1.avl,")));
    // The solve of the copy is the model's.
    let solve = |name: &str| said(&volar(&dir, &["solve", name, "--json", "--quiet"]));
    let (a, b) = (solve("sub.avl"), solve("model-1.avl"));
    assert_eq!(a.0, Some(0), "{}", a.2);
    let totals = |s: &str| -> serde_json::Value {
        let v: serde_json::Value = serde_json::from_str(s).unwrap();
        v["cases"][0]["totals"].clone()
    };
    assert!(totals(&a.1).is_object());
    assert_eq!(totals(&a.1), totals(&b.1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Airfoil and body files: names in the folder or below it stay; a name out
/// of it becomes its last part, numbered when another file has it; an
/// absolute name stays without a copy; a missing file gives the flat
/// section AVL takes for it.
#[test]
fn airfoil_and_body_files_come_along() {
    let dir = scratch("shapes");
    let work = dir.join("work");
    std::fs::create_dir_all(work.join("foils")).unwrap();
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    let foil =
        |t: f64| format!("foil {t}\n1 0\n0.5 {t}\n0.2 {t}\n0 0\n0.2 -0.02\n0.5 -0.02\n1 0\n");
    let write = |p: PathBuf, text: String| std::fs::write(p, text).unwrap();
    write(work.join("a.dat"), foil(0.05));
    write(work.join("foils/b.dat"), foil(0.06));
    write(dir.join("a.dat"), foil(0.07));
    write(dir.join("lib/a.dat"), foil(0.08));
    write(dir.join("lib/far.dat"), foil(0.09));
    let absolute = dir.join("lib/far.dat").display().to_string();
    let names = [
        "a.dat",
        "foils/b.dat",
        "../a.dat",
        "../lib/a.dat",
        &absolute,
        "none.dat",
        "../none.dat",
    ];
    let mut avl = "shapes\n0\n0 0 0\n6 1 6\n0 0 0\nSURFACE\nWing\n4 1 12 0\n".to_string();
    for (k, name) in names.iter().enumerate() {
        avl += &format!("SECTION\n0 {k} 0 1 0\nAFILE\n\"{name}\"\n");
    }
    avl += "BODY\nPod\n10 1\nTRANSLATE\n0 0 -2\nBFILE\n\"../lib/far.dat\"\n";
    write(work.join("shapes.avl"), avl);
    write(
        work.join("s.toml"),
        "[sweep]\nmodel = \"shapes.avl\"\n[[parameter]]\npath = \"Wing.section1.chord\"\n\
         values = [1, 1.5]\n"
            .to_string(),
    );
    let out = volar(&work, &["sweep", "s.toml", "--models", "../out"]);
    let line = "volar sweep: 2 models for 2 points in ../out\n";
    assert_eq!(said(&out), (Some(0), String::new(), line.to_string()));
    assert_eq!(
        files(&dir.join("out")),
        [
            "2-a.dat",
            "3-a.dat",
            "a.dat",
            "far.dat",
            "foils/b.dat",
            "model-1.avl",
            "model-2.avl",
            "models.csv"
        ]
    );
    let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap();
    for (to, from) in [
        ("out/a.dat", "work/a.dat"),
        ("out/foils/b.dat", "work/foils/b.dat"),
        ("out/2-a.dat", "a.dat"),
        ("out/3-a.dat", "lib/a.dat"),
        ("out/far.dat", "lib/far.dat"),
    ] {
        assert_eq!(read(to), read(from), "{to}");
    }
    let models = sweep_models(&work.join("s.toml")).unwrap();
    for (m, solved) in models.files.iter().enumerate() {
        let bytes = std::fs::read(dir.join(format!("out/model-{}.avl", m + 1))).unwrap();
        let got = volar_geom::input::load_avl_bytes(&bytes, &dir.join("out")).unwrap();
        let shapes: Vec<Option<&str>> = got.surfaces[0]
            .sections
            .iter()
            .map(|s| match &s.airfoil.as_ref()?.shape {
                volar_io::avl::Airfoil::File(name) => Some(name.as_str()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            shapes,
            [
                Some("a.dat"),
                Some("foils/b.dat"),
                Some("2-a.dat"),
                Some("3-a.dat"),
                Some(absolute.as_str()),
                None,
                None
            ]
        );
        assert_eq!(got.bodies[0].file().unwrap().path, "far.dat");
        // The same lattice from either folder.
        let mesh = |f, d: &Path| volar_geom::mesh::Mesh::from_avl(f, d, false).unwrap();
        let (here, there) = (mesh(&got, &dir.join("out")), mesh(solved, &work));
        assert_eq!(here.strips, there.strips);
        assert_eq!(here.vortices, there.vortices);
        assert_eq!(here.bodies, there.bodies);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refusals() {
    let dir = b737("refusals");
    let failed = |args: &[&str], want: &str| {
        let out = volar(&dir, args);
        assert_eq!(said(&out), (Some(1), String::new(), format!("{want}\n")));
    };
    failed(
        &["sweep", "b737.toml", "--models", "none"],
        "volar sweep: none is not a folder",
    );
    failed(
        &["sweep", "b737.toml", "--models", "b737.avl"],
        "volar sweep: b737.avl is not a folder",
    );
    assert!(files(&dir.join("out")).is_empty());

    // Written twice, nothing changes; a file that would needs --force, and
    // without it nothing at all is written.
    let write = ["sweep", "b737.toml", "--models", "out"];
    assert!(volar(&dir, &write).status.success());
    assert!(volar(&dir, &write).status.success());
    let first = std::fs::read(dir.join("out/model-1.avl")).unwrap();
    std::fs::write(dir.join("out/model-2.avl"), "mine").unwrap();
    std::fs::remove_file(dir.join("out/model-1.avl")).unwrap();
    let there = Path::new("out").join("model-2.avl");
    failed(
        &write,
        &format!(
            "volar sweep: {} exists; add --force to replace it",
            there.display()
        ),
    );
    assert!(!dir.join("out/model-1.avl").exists());
    assert_eq!(std::fs::read(dir.join("out/model-2.avl")).unwrap(), b"mine");
    let forced = [&write[..], &["--force"]].concat();
    assert!(volar(&dir, &forced).status.success());
    assert!(std::fs::read(dir.join("out/model-1.avl")).unwrap() == first);

    // What the sweep itself refuses, in its words.
    let text = std::fs::read_to_string(dir.join("b737.toml")).unwrap();
    for (from, to) in [
        ("section2.chord\"\nvalues", "section9.chord\"\nvalues"),
        ("\"alpha\"", "\"alhpa\""),
        ("chord * 80", "chord / 0"),
        ("\"Sref\"", "\"flap\""),
        ("model = \"b737.avl\"", "model = \"b7.avl\""),
    ] {
        let edited = text.replace("\r\n", "\n").replace(from, to);
        assert_ne!(edited, text.replace("\r\n", "\n"), "{from}");
        std::fs::write(dir.join("bad.toml"), edited).unwrap();
        let ran = said(&volar(&dir, &["sweep", "bad.toml", "--quiet"]));
        assert_eq!(ran.0, Some(1), "{from}");
        let out = said(&volar(&dir, &["sweep", "bad.toml", "--models", "out"]));
        assert_eq!(out, ran, "{from}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
