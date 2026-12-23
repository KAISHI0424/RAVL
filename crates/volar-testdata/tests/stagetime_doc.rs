//! T996: AVL's time per solver stage on b737 (`tools/probes/stagetime`)
//! is committed with every stage, and `docs/performance.md` quotes the
//! committed run's numbers.

use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn the_page_quotes_the_probe_run() {
    let run = read("tools/probes/stagetime/b737.txt");
    let stages: Vec<(String, f64)> = run
        .lines()
        .filter_map(|l| l.strip_prefix("stage "))
        .map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            assert_eq!(f.len(), 3, "{l}");
            let (wall, cpu): (f64, f64) = (f[1].parse().unwrap(), f[2].parse().unwrap());
            assert!(wall > 0.0 && cpu > 0.0 && cpu <= wall * 1.05, "{l}");
            (f[0].to_string(), wall)
        })
        .collect();
    let names: Vec<&str> = stages.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "input+encalc",
            "aic",
            "lu",
            "bodies",
            "velocity-matrix",
            "unit-solutions",
            "gamsum",
            "velsum",
            "aero"
        ]
    );
    assert!(run.contains("# vortices 1505\n"));
    let page = read("docs/performance.md");
    // The AVL column, in the table's row order, from the probe's wall
    // times (ms, rounded as the page prints them).
    let ms = |name: &str| stages.iter().find(|(n, _)| n == name).unwrap().1 * 1e3;
    let rows: Vec<&str> = page
        .lines()
        .filter(|l| l.starts_with("| ") && l.contains(" ms |"))
        .collect();
    let avl_cells: Vec<&str> = rows
        .iter()
        .map(|r| r.split('|').nth(3).unwrap().trim())
        .collect();
    let want = [
        format!("{:.0} ms", ms("aic")),
        format!("{:.0} ms", ms("lu")),
        format!("{:.0} ms", ms("unit-solutions")),
        format!("{:.0} ms", ms("velocity-matrix")),
        format!("{:.2} ms", ms("gamsum")),
        format!("{:.0} ms", ms("velsum")),
        format!("{:.1} ms", ms("aero")),
    ];
    assert_eq!(avl_cells, want);
    let total: f64 = stages.iter().map(|(_, w)| w).sum();
    assert!(
        page.contains(&format!("| Whole chain, one state | | {total:.2} s |")),
        "total {total:.2} s"
    );
}
