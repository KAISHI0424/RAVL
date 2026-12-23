//! T1254: `sweep::sweep_summary` on `sweep_file_csv`'s text: on
//! tests/data/sweepfile's sweep the counts and every column's extremes
//! (value and row) equal a scan of the text done here cell by cell; a sub
//! sweep with failed states (Mach 1) counts them and leaves them out of
//! the ranges; a header-only text gives zero rows and no ranges; NaN
//! takes no part; malformed text is refused with its line. T1308: the
//! summary serializes to JSON (ranges as `[value, row]`, `null` without
//! one) and reads back equal.

mod common;

use common::load_case;
use std::path::Path;
use volar_aero::exec::{AxisOptions, CaseValues, operating_point};
use volar_aero::sweep::{
    ColumnRange, SweepCsvError, SweepSummary, run_sweep_file, sweep_file_csv, sweep_summary,
};
use volar_io::sweep::parse_sweep;

fn base_of(name: &str) -> (volar_io::case::Case, volar_geom::mesh::Mesh, CaseValues) {
    let (case, mesh) = load_case(name);
    let n = case.avl.control_names().len();
    let p = operating_point(&case.run, &case.avl.header, n, 0, AxisOptions::default()).unwrap();
    let dtr = std::f64::consts::PI / 180.0;
    let v = CaseValues {
        alpha: p.alpha / dtr,
        beta: p.beta / dtr,
        pb2v: 0.0,
        qc2v: 0.0,
        rb2v: 0.0,
        controls: p.delcon.clone(),
        mach: p.mach,
        xyz_ref: p.xyz_ref,
        cdo: p.cdref,
    };
    (case, mesh, v)
}

/// The summary found by scanning the text's cells directly: rows with an
/// empty last cell are solved, `outputs` columns sit right before it.
fn hand_scan(text: &str, outputs: usize) -> SweepSummary {
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let first = head.len() - 1 - outputs;
    let mut s = SweepSummary {
        solved: 0,
        failed: 0,
        failed_rows: Vec::new(),
        columns: head[first..head.len() - 1]
            .iter()
            .map(|n| ColumnRange {
                name: n.to_string(),
                least: None,
                greatest: None,
                missing: 0,
                level_counts: (*n == "sp_level").then_some([0; 4]),
            })
            .collect(),
    };
    for (k, line) in lines.enumerate() {
        let cells: Vec<&str> = line.split(',').collect();
        if !cells[head.len() - 1..].concat().is_empty() {
            s.failed += 1;
            s.failed_rows.push(k + 1);
            continue;
        }
        s.solved += 1;
        for (j, c) in s.columns.iter_mut().enumerate() {
            let v: f64 = cells[first + j].parse().unwrap();
            if v.is_nan() {
                c.missing += 1;
                continue;
            }
            match c.least {
                Some((m, _)) if m <= v => {}
                _ => c.least = Some((v, k + 1)),
            }
            match c.greatest {
                Some((m, _)) if m >= v => {}
                _ => c.greatest = Some((v, k + 1)),
            }
            if let Some(n) = &mut c.level_counts {
                match v {
                    1.0 => n[0] += 1,
                    2.0 => n[1] += 1,
                    3.0 => n[2] += 1,
                    4.0 => n[3] += 1,
                    _ => {}
                }
            }
        }
    }
    s
}

#[test]
fn the_sweepfile_sweep_matches_a_hand_scan() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/sweepfile/sweep.toml");
    let text = run_sweep_file(&path, AxisOptions::default(), Some(false)).unwrap();
    let s = sweep_summary(&text).unwrap();
    assert_eq!(s, hand_scan(&text, 3));
    assert_eq!((s.solved, s.failed), (6, 0));
    let names: Vec<&str> = s.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["CL", "Cn", "CYb"]);
    for c in &s.columns {
        let (lo, i) = c.least.unwrap();
        let (hi, j) = c.greatest.unwrap();
        assert!(lo <= hi);
        assert!((1..=6).contains(&i) && (1..=6).contains(&j));
    }
    // CL changes with alpha, so its range is not a single value.
    let cl = &s.columns[0];
    assert!(cl.least.unwrap().0 < cl.greatest.unwrap().0);
}

#[test]
fn failed_states_are_counted_and_left_out() {
    let (case, mesh, base) = base_of("sub");
    let controls = case.avl.control_names();
    let elevator = controls[controls.len() - 1];
    let f = parse_sweep(&format!(
        "[sweep]\nmodel='sub.avl'\n[[parameter]]\npath='alpha'\nvalues=[-2, 3]\n\
         [[parameter]]\npath='{elevator}'\nvalues=[-4, 0, 4]\n\
         [[parameter]]\npath='Mach'\nvalues=[0, 1]\n\
         [output]\ncolumns=['Cm', 'CLa', 'CL']\n"
    ))
    .unwrap();
    let text = sweep_file_csv(
        &f,
        &case.avl,
        &mesh,
        &base,
        &[],
        AxisOptions::default(),
        false,
    )
    .unwrap();
    let s = sweep_summary(&text).unwrap();
    assert_eq!(s, hand_scan(&text, 3));
    assert_eq!((s.solved, s.failed), (6, 6));
    // T1775: the Mach 1 rows failed (the factorial's last index runs
    // fastest: every second row).
    assert_eq!(s.failed_rows, vec![2, 4, 6, 8, 10, 12]);
    // Every extreme sits on a solved (Mach 0) row.
    let rows: Vec<&str> = text.lines().skip(1).collect();
    for c in &s.columns {
        for (_, r) in [c.least.unwrap(), c.greatest.unwrap()] {
            assert!(rows[r - 1].ends_with(','), "row {r}: {}", rows[r - 1]);
        }
    }
}

#[test]
fn a_header_only_text_gives_zero_rows() {
    let s = sweep_summary("alpha,CL,Cm,error\n").unwrap();
    assert_eq!((s.solved, s.failed), (0, 0));
    assert_eq!(s.columns.len(), 2);
    assert!(
        s.columns
            .iter()
            .all(|c| c.least.is_none() && c.greatest.is_none())
    );
    // Only failed rows: still no ranges.
    let s = sweep_summary("alpha,CL,error\n1,,failed\n2,,failed\n").unwrap();
    assert_eq!((s.solved, s.failed), (0, 2));
    assert_eq!(s.failed_rows, vec![1, 2]);
    assert_eq!(s.columns[0].least, None);
}

#[test]
fn nan_and_ties_follow_the_rules() {
    let text = "alpha,CL,Cm,error\n1,NaN,0.5,\n2,0.25,0.5,\n3,0.75,-1,\n4,0.25,NaN,\n";
    let s = sweep_summary(text).unwrap();
    assert_eq!(s, hand_scan(text, 2));
    assert_eq!(s.columns[0].least, Some((0.25, 2)));
    assert_eq!(s.columns[0].greatest, Some((0.75, 3)));
    assert_eq!(s.columns[1].least, Some((-1.0, 3)));
    assert_eq!(s.columns[1].greatest, Some((0.5, 1)));
    // A column of NaN only has no range.
    let s = sweep_summary("alpha,CL,error\n1,NaN,\n").unwrap();
    assert_eq!(s.solved, 1);
    assert_eq!((s.columns[0].least, s.columns[0].greatest), (None, None));
}

#[test]
fn malformed_text_is_refused_with_its_line() {
    let e = |line: usize, message: &str| SweepCsvError {
        line,
        message: message.to_string(),
    };
    assert_eq!(sweep_summary("").unwrap_err(), e(1, "no header line"));
    assert_eq!(
        sweep_summary("alpha,CL,error\n1,2,\n3,4\n").unwrap_err(),
        e(3, "2 fields, expected 3")
    );
    assert_eq!(
        sweep_summary("alpha,CL,error\n1,x,\n").unwrap_err(),
        e(2, "not a number: 'x'")
    );
}

// T1308: the summary as JSON for the sweep editor.

#[test]
fn the_summary_reads_as_json() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/sweepfile/sweep.toml");
    let text = run_sweep_file(&path, AxisOptions::default(), Some(false)).unwrap();
    let s = sweep_summary(&text).unwrap();
    let json = serde_json::to_value(&s).unwrap();
    assert_eq!(json["solved"], 6);
    assert_eq!(json["failed"], 0);
    let cols = json["columns"].as_array().unwrap();
    assert_eq!(cols.len(), 3);
    for (c, j) in s.columns.iter().zip(cols) {
        assert_eq!(j["name"], c.name.as_str());
        let (lo, i) = c.least.unwrap();
        let (hi, k) = c.greatest.unwrap();
        // A range is [value, row], rows from 1.
        assert_eq!(j["least"][0].as_f64().unwrap().to_bits(), lo.to_bits());
        assert_eq!(j["least"][1], i);
        assert_eq!(j["greatest"][0].as_f64().unwrap().to_bits(), hi.to_bits());
        assert_eq!(j["greatest"][1], k);
    }
    let back: SweepSummary = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(back, s);
}

#[test]
fn columns_without_a_range_are_null_in_json() {
    // T1898: the NaN cell is counted as `missing` (left out when 0).
    let s = sweep_summary("alpha,CL,Cm,error\n1,NaN,0.5,\n").unwrap();
    assert_eq!(
        serde_json::to_string(&s).unwrap(),
        r#"{"solved":1,"failed":0,"failed_rows":[],"columns":[{"name":"CL","least":null,"greatest":null,"missing":1},{"name":"Cm","least":[0.5,1],"greatest":[0.5,1]}]}"#
    );
    let s = sweep_summary("alpha,CL,error\n").unwrap();
    assert_eq!(
        serde_json::to_string(&s).unwrap(),
        r#"{"solved":0,"failed":0,"failed_rows":[],"columns":[{"name":"CL","least":null,"greatest":null}]}"#
    );
}

/// T1915: the `sp_level` column counts its solved rows at each level (the
/// values 1 to 4; NaN and failed rows not counted); other columns have no
/// counts, and the JSON names them only on that column.
#[test]
fn sp_level_rows_are_counted() {
    let text = "alpha,CL,sp_level,error\n0,0.5,1,\n2,0.6,1,\n4,0.7,3,\n6,,,singular\n8,0.9,NaN,\n10,1.0,4,\n";
    let s = sweep_summary(text).unwrap();
    assert_eq!(s, hand_scan(text, 2));
    assert_eq!(s.columns[0].level_counts, None);
    assert_eq!(s.columns[1].level_counts, Some([2, 0, 1, 1]));
    assert_eq!(s.columns[1].missing, 1);
    let v = serde_json::to_value(&s).unwrap();
    assert!(v["columns"][0].get("level_counts").is_none());
    assert_eq!(
        v["columns"][1]["level_counts"],
        serde_json::json!([2, 0, 1, 1])
    );
}
