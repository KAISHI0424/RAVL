//! T2614: `volar polars --parquet FILE` writes the CSV as a Parquet file
//! too: `strip` as integers, every other column as doubles bit for bit,
//! null where the CSV's cell is empty (a strip without a section polar);
//! the CSV or JSON on stdout stays byte for byte the same. Refusals with
//! their exact messages.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use parquet::basic::{Repetition, Type as PhysicalType};
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::record::Field;
use volar_cli::sweep_parquet::strip_polars_to_parquet;
use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .arg("polars")
        .args(args)
        .output()
        .unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-polars-pq-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["testcdcl-section.avl", "test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    for (from, to) in [
        ("section.run", "testcdcl-section.run"),
        ("section.polars", "testcdcl-section.polars"),
        ("test.run", "test.run"),
        ("test.polars", "test.polars"),
        ("root.csv", "root.csv"),
        ("tip.csv", "tip.csv"),
    ] {
        std::fs::copy(data.join(from), d.join(to)).unwrap();
    }
    d
}

/// The file against the CSV: names, types, and each cell's bits. Returns
/// how many cells are null.
fn check(file: &Path, csv: &str) -> usize {
    let reader = SerializedFileReader::new(std::fs::File::open(file).unwrap()).unwrap();
    let mut lines = csv.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    let meta = reader.metadata();
    assert_eq!(meta.num_row_groups(), 1);
    let schema = meta.file_metadata().schema_descr();
    assert_eq!(schema.name(), "polars");
    let names: Vec<&str> = schema.columns().iter().map(|c| c.name()).collect();
    assert_eq!(names, header);
    for (k, c) in schema.columns().iter().enumerate() {
        let info = c.self_type().get_basic_info();
        let want = if k == 0 {
            (PhysicalType::INT32, Repetition::REQUIRED)
        } else {
            (PhysicalType::DOUBLE, Repetition::OPTIONAL)
        };
        assert_eq!((c.physical_type(), info.repetition()), want, "{}", c.name());
    }
    let rows: Vec<_> = reader.get_row_iter(None).unwrap().collect();
    let lines: Vec<&str> = lines.collect();
    assert_eq!(rows.len(), lines.len());
    let mut nulls = 0;
    for (row, line) in rows.into_iter().zip(lines) {
        let row = row.unwrap();
        let cells: Vec<&str> = line.split(',').collect();
        assert_eq!(row.len(), cells.len());
        for ((_, field), cell) in row.get_column_iter().zip(cells) {
            match field {
                Field::Int(n) => assert_eq!(n.to_string(), cell),
                Field::Double(x) => {
                    assert_eq!(x.to_bits(), cell.parse::<f64>().unwrap().to_bits());
                }
                Field::Null => {
                    assert_eq!(cell, "");
                    nulls += 1;
                }
                other => panic!("unexpected field {other:?}"),
            }
        }
    }
    nulls
}

#[test]
fn the_file_holds_the_csv_bit_for_bit() {
    let d = scratch("same");
    for (k, (args, empty)) in [
        (&["testcdcl-section.avl", "--alpha=-2,0,3.5"][..], false),
        // Strips without a section polar, and the tables' ends.
        (&["test.avl", "--alpha=0,4"], true),
        (
            &[
                "test.avl",
                "--alpha=0,4",
                "--critical-mach",
                "--wave-drag=0.95",
                "--strips=30-38,1",
            ],
            true,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let plain = volar(&d, args);
        assert_eq!(plain.status.code(), Some(0));
        let csv = String::from_utf8(plain.stdout.clone()).unwrap();
        assert!(csv.lines().count() > 20);
        let name = format!("p{k}.parquet");
        let out = volar(&d, &[args, &["--parquet", &name]].concat());
        assert_eq!(out.status.code(), Some(0));
        assert_eq!((&out.stdout, &out.stderr), (&plain.stdout, &plain.stderr));
        let bytes = std::fs::read(d.join(&name)).unwrap();
        assert_eq!(bytes, strip_polars_to_parquet(&csv).unwrap());
        let nulls = check(&d.join(&name), &csv);
        assert_eq!(nulls, csv.matches(",,").count() * 2, "both table columns");
        assert_eq!(nulls > 0, empty);
        // Beside JSON, and with the CSV in a file.
        let json = volar(&d, &[args, &["--json"]].concat());
        let both = volar(
            &d,
            &[args, &["--json", "--parquet", &name, "--force"]].concat(),
        );
        assert_eq!(both.stdout, json.stdout);
        assert_eq!(std::fs::read(d.join(&name)).unwrap(), bytes);
        let files = ["--parquet", &name, "-o", "p.csv", "--force"];
        let out = volar(&d, &[args, &files].concat());
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stdout.is_empty());
        assert_eq!(std::fs::read_to_string(d.join("p.csv")).unwrap(), csv);
        assert_eq!(std::fs::read(d.join(&name)).unwrap(), bytes);
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn refusals() {
    let d = scratch("refused");
    let fails = |args: &[&str], code: i32| {
        let out = volar(&d, &[&["test.avl", "--alpha=0", "-q"], args].concat());
        assert_eq!(out.status.code(), Some(code), "{args:?}");
        assert!(out.stdout.is_empty());
        String::from_utf8(out.stderr).unwrap()
    };
    std::fs::write(d.join("there.parquet"), "mine").unwrap();
    let there = "volar polars: there.parquet exists; add --force to replace it\n";
    assert_eq!(fails(&["--parquet", "there.parquet"], 1), there);
    // Neither file is written when one of the two is there.
    assert_eq!(
        fails(&["--parquet", "there.parquet", "-o", "new.csv"], 1),
        there
    );
    assert!(!d.join("new.csv").exists());
    assert_eq!(std::fs::read(d.join("there.parquet")).unwrap(), b"mine");
    std::fs::write(d.join("there.csv"), "mine").unwrap();
    assert_eq!(
        fails(&["--parquet", "new.parquet", "-o", "there.csv"], 1),
        "volar polars: there.csv exists; add --force to replace it\n"
    );
    assert!(!d.join("new.parquet").exists());
    // A folder of several cases has no one table.
    assert_eq!(
        fails(
            &["--case=all", "-o", "cases", "--parquet", "new.parquet"],
            1
        ),
        "volar polars: --parquet takes one run case (--case N)\n"
    );
    assert!(!d.join("cases").exists());
    let err = fails(&["--parquet", "no-folder/p.parquet"], 1);
    assert!(
        err.contains("volar polars: can't write no-folder/p.parquet: "),
        "{err}"
    );
    // --force needs a file to replace.
    assert!(fails(&["--force"], 2).contains("--parquet <FILE>"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_csv_that_does_not_read() {
    for (csv, want) in [
        ("strip,re\n1,2\nx,3\n", "line 3: `x` is not a number"),
        ("strip,re\n1.5,2\n", "line 2: `1.5` is not a number"),
        ("strip,re\n1,2,\n", "line 2: 3 cells for 2 columns"),
        ("strip,re\n1,2\n1\n", "line 3: 1 cells for 2 columns"),
        ("strip,re\n1,two\n", "line 2: `two` is not a number"),
    ] {
        assert_eq!(strip_polars_to_parquet(csv).unwrap_err(), want, "{csv:?}");
    }
    // Extreme numbers keep their bits; no rows is an empty table.
    let d = scratch("extreme");
    let file = d.join("x.parquet");
    for (csv, nulls) in [
        (
            "strip,re,a,b\n1,5e-324,-0,inf\n2,1.7976931348623157e308,,NaN\n",
            1,
        ),
        ("strip,re\n", 0),
    ] {
        std::fs::write(&file, strip_polars_to_parquet(csv).unwrap()).unwrap();
        assert_eq!(check(&file, csv), nulls);
    }
    let _ = std::fs::remove_dir_all(&d);
}
