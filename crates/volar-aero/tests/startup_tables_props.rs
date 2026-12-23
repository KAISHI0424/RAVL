//! T1151: `startup_tables` without a `.run` file over random `.avl`
//! headers (Mach, reference point, CDp) and random mass files (or none):
//! the one case's Mach, CG and CDo equal `case_constraints`' bit for bit,
//! its mass, inertia, gravity and density equal `MassValues::from_file`'s
//! bit for bit, every other parameter is zero, and its constraints are
//! `case_constraints`' (every variable on its own constraint, all values
//! zero).

use proptest::prelude::*;
use volar_aero::{case_constraints, startup_tables};
use volar_io::case::{Case, RunFile};
use volar_io::run::mass::MassValues;
use volar_io::run::tables::Parameter as P;

fn avl_text(mach: f64, xyz: [f64; 3], cdp: Option<f64>, controls: bool) -> String {
    let mut t = format!(
        "Random\n{mach}\n0 0 0.0\n4.0 1.0 8.0\n{} {} {}\n",
        xyz[0], xyz[1], xyz[2]
    );
    if let Some(c) = cdp {
        t += &format!("{c}\n");
    }
    t += "SURFACE\nWing\n4 1.0 8 1.0\nSECTION\n0 0 0 1 0\n";
    if controls {
        t += "CONTROL\nflap 1.0 0.7 0 0 0 1\n";
    }
    t += "SECTION\n0 4 0 1 0\n";
    if controls {
        t += "CONTROL\nflap 1.0 0.7 0 0 0 1\n";
    }
    t
}

type Item = (f64, [f64; 3], [f64; 3]);

fn mass_text(lunit: f64, munit: f64, g: f64, rho: f64, items: &[Item]) -> String {
    let mut t =
        format!("Lunit = {lunit} m\nMunit = {munit} kg\nTunit = 1.0 s\ng = {g}\nrho = {rho}\n");
    for (m, x, i) in items {
        t += &format!(
            "{m} {} {} {} {} {} {}\n",
            x[0], x[1], x[2], i[0], i[1], i[2]
        );
    }
    t
}

fn item() -> impl Strategy<Value = Item> {
    (
        0.01f64..100.0,
        prop::array::uniform3(-5.0f64..5.0),
        prop::array::uniform3(0.0f64..10.0),
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn startup_tables_hold_runini(
        mach in 0.0f64..0.9,
        xyz in prop::array::uniform3(-10.0f64..10.0),
        cdp in prop::option::of(0.0f64..0.05),
        controls in any::<bool>(),
        mass in prop::option::of((
            0.1f64..3.0,
            0.1f64..10.0,
            1.0f64..32.2,
            0.001f64..1.3,
            prop::collection::vec(item(), 1..4),
        )),
        read_error in any::<bool>(),
    ) {
        let avl = volar_io::avl::parse_avl(&avl_text(mach, xyz, cdp, controls)).unwrap();
        let mass = mass.map(|(l, m, g, r, items)| volar_io::mass::parse_mass(&mass_text(l, m, g, r, &items)));
        let n_controls = usize::from(controls);
        let run = if read_error {
            RunFile::ReadError {
                tables: volar_io::run::read::RunTables::zeroed(n_controls),
                report: volar_io::run::read::RunGetReport {
                    messages: Vec::new(),
                    warnings: Vec::new(),
                    error: None,
                    latin1: false,
                },
            }
        } else {
            RunFile::Missing
        };
        let case = Case {
            avl_path: "random.avl".into(),
            avl,
            mass_path: "random.mass".into(),
            mass,
            run_path: "random.run".into(),
            run,
        };
        let t = startup_tables(&case, n_controls);
        prop_assert_eq!(t.nrun, 1);
        let rc = case_constraints(&case.run, &case.avl.header, n_controls, 0).unwrap();
        prop_assert_eq!(&t.icon[0], &rc.icon);
        prop_assert_eq!(&t.conval[0], &rc.conval);
        let p = &t.parval[0];
        let bits = |x: f64| x.to_bits();
        prop_assert_eq!(bits(p[P::Mach as usize]), bits(rc.mach));
        prop_assert_eq!(bits(p[P::Cd0 as usize]), bits(rc.cdref));
        for (k, c) in [P::XCg, P::YCg, P::ZCg].into_iter().enumerate() {
            prop_assert_eq!(bits(p[c as usize]), bits(rc.xyz_ref[k]));
        }
        let m = MassValues::from_file(case.mass.as_ref());
        let want = [
            (P::Mass, m.mass),
            (P::Ixx, m.inertia[0][0]),
            (P::Iyy, m.inertia[1][1]),
            (P::Izz, m.inertia[2][2]),
            (P::Ixy, m.inertia[0][1]),
            (P::Iyz, m.inertia[1][2]),
            (P::Izx, m.inertia[2][0]),
            (P::Gravity, m.gravity),
            (P::Density, m.density),
        ];
        for (k, v) in want {
            prop_assert_eq!(bits(p[k as usize]), bits(v), "{:?}", k);
        }
        let set = [P::Mach, P::Cd0, P::XCg, P::YCg, P::ZCg];
        for (k, &v) in p.iter().enumerate() {
            if set.iter().chain(want.iter().map(|(q, _)| q)).any(|&q| q as usize == k) {
                continue;
            }
            prop_assert_eq!(bits(v), bits(0.0), "parameter {}", k);
        }
    }
}
