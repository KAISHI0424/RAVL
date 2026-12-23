//! T966: OPER's `XX` on random sets of plane run cases: alpha set
//! directly or trimmed to a CL, beta set directly or by the alpha value
//! (which shares a constraint when alpha is set directly). `XX` must
//! store, for every solvable case, exactly what `X` stores when the same
//! cases are executed one after another (each from the state the last one
//! left), print the shared-constraint message once for each unsolvable
//! case and leave its values alone, and keep `IRUN`.

mod common;

use std::sync::OnceLock;

use proptest::prelude::*;
use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_geom::mesh::Mesh;
use volar_io::case::{Case, RunFile};
use volar_io::run::read::RunTables;
use volar_io::run::tables::UnitNames;

fn plane() -> &'static (Case, Mesh) {
    static PLANE: OnceLock<(Case, Mesh)> = OnceLock::new();
    PLANE.get_or_init(|| common::load_case("plane"))
}

/// One run case: alpha (`None`: trimmed to this CL), beta (`true`: set by
/// the alpha value, `b a v`).
#[derive(Debug, Clone)]
struct Spec {
    alpha: Option<f64>,
    cl: f64,
    beta_by_alpha: bool,
    beta: f64,
}

impl Spec {
    fn shared(&self) -> bool {
        self.alpha.is_some() && self.beta_by_alpha
    }

    fn commands(&self) -> Vec<String> {
        let a = self
            .alpha
            .map_or_else(|| format!("a c {}", self.cl), |v| format!("a a {v}"));
        let b = if self.beta_by_alpha {
            format!("b a {}", self.beta)
        } else {
            format!("b b {}", self.beta)
        };
        vec![a, b]
    }
}

fn spec() -> impl Strategy<Value = Spec> {
    (prop::option::of(-4i32..8), 1i32..9, any::<bool>(), -3i32..4).prop_map(
        |(alpha, cl, beta_by_alpha, beta)| Spec {
            alpha: alpha.map(f64::from),
            cl: f64::from(cl) / 10.0,
            // Beta set by the alpha value with alpha trimmed to a CL is
            // singular (beta cannot move alpha): only the shared form.
            beta_by_alpha: beta_by_alpha && alpha.is_some(),
            beta: f64::from(beta),
        },
    )
}

/// Runs `keys` (after `oper`) on plane; the text, the tables and `IRUN`.
fn run(keys: &[String]) -> (String, RunTables, usize) {
    let (case, mesh) = plane();
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    let (mut irun, mut irune) = (1, 0);
    let mut solver = OperSolver::new(case.clone(), mesh.clone());
    let mut lines = keys.iter().map(String::as_str);
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: None,
            mass: None,
            options: None,
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, &mut lines)
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.next(), None);
    (String::from_utf8(text).unwrap(), tables, irun)
}

/// The commands that set up `specs` as run cases 1..n.
fn setup(specs: &[Spec]) -> Vec<String> {
    let mut keys = Vec::new();
    for (k, s) in specs.iter().enumerate() {
        if k > 0 {
            keys.push("+".to_string());
        }
        keys.extend(s.commands());
    }
    keys
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn xx_equals_x_case_by_case(specs in prop::collection::vec(spec(), 1..5), start in 0usize..4) {
        let n = specs.len();
        let start = start % n + 1;
        let before = run(&[setup(&specs), vec![start.to_string(), String::new()]].concat()).1;

        let mut keys = setup(&specs);
        keys.extend([start.to_string(), "xx".to_string(), String::new()]);
        let (text, xx, irun) = run(&keys);
        prop_assert_eq!(irun, start);

        let mut keys = setup(&specs);
        for (k, s) in specs.iter().enumerate() {
            if !s.shared() {
                keys.extend([(k + 1).to_string(), "x".to_string()]);
            }
        }
        keys.extend([start.to_string(), String::new()]);
        let (_, x, _) = run(&keys);

        let shared = specs.iter().filter(|s| s.shared()).count();
        prop_assert_eq!(text.matches(" ** Run case ").count(), shared);
        prop_assert_eq!(xx.nrun, n);
        for (k, s) in specs.iter().enumerate() {
            if s.shared() {
                prop_assert_eq!(xx.parval[k], before.parval[k], "case {}", k + 1);
            } else {
                prop_assert_eq!(xx.parval[k], x.parval[k], "case {}", k + 1);
            }
            prop_assert_eq!(&xx.icon[k], &before.icon[k]);
            prop_assert_eq!(&xx.conval[k], &before.conval[k]);
        }
    }
}
