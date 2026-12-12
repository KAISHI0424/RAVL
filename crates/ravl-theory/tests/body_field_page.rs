//! T2011: the body-field theory page. Every value in the table under
//! "Checks" in `docs/theory/body-field.md` is recomputed here from fresh
//! solves and must equal the page to the digits it prints.

use std::f64::consts::PI;
use std::fs;

use ravl_geom::mesh::Mesh;
use ravl_io::avl::parse_avl;
use ravl_testdata::workspace_root;
use ravl_theory::body_field::{SurfaceGap, gaps};

fn surface<'a>(g: &'a [SurfaceGap], name: &str) -> &'a SurfaceGap {
    g.iter().find(|s| s.name == name).unwrap()
}

/// π ∫ R² dx (trapezoid over the nodes) over AVL's body volume, minus 1.
fn volume_gap(case: &str) -> f64 {
    let path = ravl_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, path.parent().unwrap(), false).unwrap();
    let b = &mesh.bodies[0];
    let nodes = &mesh.body_nodes[b.first_node..b.first_node + b.n_nodes];
    let s: f64 = nodes
        .windows(2)
        .map(|w| 0.5 * (w[0].radius.powi(2) + w[1].radius.powi(2)) * (w[1].point.x - w[0].point.x))
        .sum();
    PI * s / b.volume - 1.0
}

/// The page's value for `key` in percent, from the gaps of bd and supra.
fn compute(key: &str, bd: &[SurfaceGap], supra: &[SurfaceGap]) -> f64 {
    100.0
        * match key {
            "bd_wing_near" => surface(bd, "WING").near,
            "bd_wing_far" => surface(bd, "WING").far,
            "supra_inner_near" => surface(supra, "Inner Wing").near,
            "supra_inner_far" => surface(supra, "Inner Wing").far,
            "supra_outer_far" => surface(supra, "Outer Wing").far,
            "supra_stab_near" => surface(supra, "Stab").near,
            "bd_volume_gap" => volume_gap("bd"),
            _ => panic!("unknown key {key}"),
        }
}

/// `(key, printed value)` from the page's table.
fn table() -> Vec<(String, String)> {
    let page = fs::read_to_string(workspace_root().join("docs/theory/body-field.md"))
        .unwrap()
        .replace("\r\n", "\n");
    page.lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.split('|').map(str::trim).collect();
            let key = cells.get(1)?.strip_prefix('`')?.strip_suffix('`')?;
            Some((key.to_string(), cells.get(2)?.to_string()))
        })
        .collect()
}

#[test]
fn table_matches_fresh_solves() {
    let rows = table();
    assert_eq!(rows.len(), 7, "{rows:?}");
    let (bd, supra) = (gaps("bd").0, gaps("supra").0);
    for (key, printed) in rows {
        let text = printed.trim_end_matches('%');
        let value: f64 = text.parse().unwrap();
        // Half a unit in the last printed digit.
        let decimals = text.split('.').nth(1).map_or(0, str::len) as i32;
        let half = 0.5 * 10f64.powi(-decimals);
        let got = compute(&key, &bd, &supra);
        println!("{key}: page {printed}, fresh {got:.6}");
        assert!(
            (got - value).abs() <= half * (1.0 + 1e-9),
            "{key}: page {printed}, fresh {got}"
        );
    }
}
