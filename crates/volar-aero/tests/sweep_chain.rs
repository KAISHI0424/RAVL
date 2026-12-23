//! T1606/T1609 (plan B8b): a geometry sweep whose rows share one Mach
//! number and reference point chains its setups, each moved from the
//! previous one (`Prepared::into_moved`, or with `fast`
//! `Prepared::into_moved_fast` through the first setup's bordered
//! factors). On b737 with the fin moved: the exact chain's rows equal each
//! edited file's own sweep byte for byte; the fast chain's rows equal each
//! edited file's own fast sweep to 1e-10 of each column's peak, both with
//! design-change sets solved exactly (fewer than `CHAIN_BATCH_MIN` states)
//! and on the fast path.

use volar_aero::exec::{AxisOptions, CaseValues, case_values};
use volar_aero::sweep::{CHAIN_BATCH_MIN, sweep_file_csv, sweep_file_csv_models_with};
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, model_value, set_model_value};
use volar_io::sweep::parse_sweep;
use volar_testdata::runs_dir;

struct Case {
    avl: AvlFile,
    mesh: Mesh,
    base: CaseValues,
}

/// b737.avl alone (its run file's cases are trimmed).
fn b737() -> Case {
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-chain-{}-{:?}",
        volar_testdata::test_id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs_dir().join("b737.avl"), dir.join("b737.avl")).unwrap();
    let case = volar_io::case::load(&dir.join("b737.avl")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let mesh = Mesh::from_avl(&case.avl, &runs_dir(), false).unwrap();
    let n = case.avl.control_names().len();
    let base = case_values(&case.run, &case.avl.header, n, 0).unwrap();
    Case {
        avl: case.avl,
        mesh,
        base,
    }
}

const OUTPUTS: &str = "[output]\ncolumns = [\"CL\", \"CD\", \"CY\", \"Cl\", \"Cm\", \"Cn\", \
                       \"CLa\", \"Cma\", \"CYb\", \"Clp\", \"Cnr\"]\n";

fn alphas(n: usize) -> String {
    let v: Vec<String> = (0..n).map(|k| format!("{}", k * 2)).collect();
    format!(
        "[[parameter]]\npath = \"alpha\"\nvalues = [{}]\n\
         [[parameter]]\npath = \"beta\"\nvalues = [2]\n",
        v.join(", ")
    )
}

fn fins(c: &Case) -> Vec<String> {
    let x0 = model_value(&c.avl, "Fin.translate_x").unwrap();
    (0..3)
        .map(|k| format!("{}", x0 + 0.4 * f64::from(k)))
        .collect()
}

/// The chained sweep: the fin's x outermost, then the alphas.
fn chained(c: &Case, n_alpha: usize, fast: bool) -> Vec<String> {
    let text = format!(
        "[sweep]\nmodel = \"b737.avl\"\n[[parameter]]\npath = \"Fin.translate_x\"\n\
         values = [{}]\n{}{OUTPUTS}",
        fins(c).join(", "),
        alphas(n_alpha)
    );
    let s = parse_sweep(&text).unwrap();
    let deldes = vec![0.0; c.avl.design_names().len()];
    let csv = sweep_file_csv_models_with(
        &s,
        &c.avl,
        &c.mesh,
        &runs_dir(),
        false,
        &c.base,
        &deldes,
        AxisOptions::default(),
        fast,
        &mut |_, _| {},
    )
    .unwrap();
    csv.lines().skip(1).map(str::to_string).collect()
}

/// Each fin position's own sweep of the alphas, on a fresh setup, with
/// the fin's x put in front as the chained sweep writes it.
fn fresh(c: &Case, n_alpha: usize, fast: bool) -> Vec<String> {
    let mut rows = Vec::new();
    for x in fins(c) {
        let mut avl = c.avl.clone();
        set_model_value(&mut avl, "Fin.translate_x", x.parse().unwrap()).unwrap();
        let mesh = Mesh::from_avl(&avl, &runs_dir(), false).unwrap();
        let s = parse_sweep(&format!(
            "[sweep]\nmodel = \"b737.avl\"\n{}{OUTPUTS}",
            alphas(n_alpha)
        ))
        .unwrap();
        let deldes = vec![0.0; avl.design_names().len()];
        let csv = sweep_file_csv(
            &s,
            &avl,
            &mesh,
            &c.base,
            &deldes,
            AxisOptions::default(),
            fast,
        )
        .unwrap();
        rows.extend(csv.lines().skip(1).map(|r| format!("{x},{r}")));
    }
    rows
}

fn cells(row: &str) -> Vec<f64> {
    let cells: Vec<&str> = row.split(',').collect();
    assert_eq!(cells.last(), Some(&""), "error cell: {row}");
    cells[..cells.len() - 1]
        .iter()
        .map(|c| c.parse().unwrap())
        .collect()
}

#[test]
fn the_exact_chain_is_each_files_own_sweep() {
    let c = b737();
    for n in [2, CHAIN_BATCH_MIN] {
        let got = chained(&c, n, false);
        let want = fresh(&c, n, false);
        assert_eq!(got.len(), 3 * n);
        assert_eq!(got, want, "{n} alphas");
    }
}

#[test]
fn the_fast_chain_is_each_files_own_fast_sweep_to_round_off() {
    let c = b737();
    // Fewer states than CHAIN_BATCH_MIN: solved exactly on the moved
    // setup; at least CHAIN_BATCH_MIN: on the fast path.
    for n in [CHAIN_BATCH_MIN - 1, CHAIN_BATCH_MIN + 1] {
        let got: Vec<Vec<f64>> = chained(&c, n, true).iter().map(|r| cells(r)).collect();
        let want: Vec<Vec<f64>> = fresh(&c, n, true).iter().map(|r| cells(r)).collect();
        assert_eq!(got.len(), 3 * n);
        assert_eq!(got.len(), want.len());
        let width = want[0].len();
        for col in 0..width {
            let peak = want.iter().fold(0.0f64, |m, r| m.max(r[col].abs()));
            for (g, w) in got.iter().zip(&want) {
                assert_eq!(g.len(), width);
                let gap = (g[col] - w[col]).abs();
                assert!(
                    gap <= 1e-10 * peak,
                    "{n} alphas, column {col}: {} vs {} (peak {peak})",
                    g[col],
                    w[col]
                );
            }
        }
        // The fin's position really changes the yaw damping (Cnr).
        let cnr: Vec<f64> = got.iter().step_by(n).map(|r| r[13]).collect();
        assert!(
            cnr.windows(2).all(|w| (w[0] - w[1]).abs() > 1e-4),
            "{cnr:?}"
        );
    }
}
