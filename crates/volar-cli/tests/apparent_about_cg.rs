//! T2818: AVL takes the apparent inertia of the air (`APPGET`'s AINER)
//! about the .avl file's origin and adds it to the airplane's inertia about
//! the CG (`SYSMAT`). How much the modes change with it about the CG, as
//! docs/dynamics.md lists.

use volar_cli::dynamics::{Loaded, Outcome, session_systems};
use volar_dyn::SysInputs;
use volar_dyn::eigen::{Mode, eigenmodes, eigenvalue_change, left_modes};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{ip, sysmat};
use volar_geom::apparent::{ApparentMass, apparent_mass};
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, companion_path};
use volar_io::run::names::RunNames;
use volar_io::run::read::{RunTables, read_run_bytes};
use volar_testdata::{doc_text, runs_dir};

/// The samples whose run case 1 has modes.
const SAMPLES: [&str; 9] = [
    "plane", "b737", "bd", "bd2", "bdc", "supergee", "supra", "supra0", "suprad",
];

fn loaded(name: &str) -> Loaded {
    let path = &runs_dir().join(format!("{name}.avl"));
    let bytes = std::fs::read(path).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, &runs_dir()).unwrap();
    let controls = file.control_name_bytes();
    let mut tables = RunTables::zeroed(controls.len());
    let report = read_run_bytes(
        &std::fs::read(companion_path(path, "run")).unwrap(),
        &RunNames::new(&controls),
        &mut tables,
    );
    Loaded {
        mesh: Mesh::from_avl(&file, &runs_dir(), latin1).unwrap(),
        file,
        run: RunFile::Read { tables, report },
        run_name: String::new(),
        unitl: Loaded::unitl_for(path),
    }
}

/// `APPGET` about the point `c` (geometry units): of the airplane moved so
/// that `c` is the origin.
fn apparent_about(l: &Loaded, c: [f64; 3]) -> ApparentMass {
    let mut mesh = l.mesh.clone();
    for s in &mut mesh.strips {
        s.le.x -= c[0];
        s.le.y -= c[1];
        s.le.z -= c[2];
    }
    apparent_mass(&mesh, l.unitl)
}

/// Run case 1's inputs of SYSMAT.
fn inputs(l: &Loaded) -> SysInputs {
    match session_systems(l, &[1]).unwrap().remove(0).1 {
        Outcome::System(s) => s.inputs,
        Outcome::Skipped(why) => panic!("{why:?}"),
    }
}

fn modes(inp: &SysInputs) -> Vec<Mode> {
    let a = sysmat(inp).unwrap().a;
    eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap()
}

/// `inp`'s CG in geometry units.
fn cg(inp: &SysInputs) -> [f64; 3] {
    std::array::from_fn(|k| inp.parval[ip::XCG + k])
}

/// The inertia about `c` plus the one about `-c` is twice the one about the
/// origin plus twice the apparent mass carried by `c`: `[c]x M [c]x^T`. The
/// mass itself doesn't depend on the point, and about the origin it is
/// AVL's, bit for bit.
#[test]
fn the_moved_inertia_follows_the_parallel_axis_rule() {
    for name in SAMPLES {
        let l = loaded(name);
        let zero = apparent_mass(&l.mesh, l.unitl);
        assert_eq!(apparent_about(&l, [0.0; 3]), zero, "{name}");
        for c in [[3.0, 0.0, 0.0], [0.0, -2.0, 0.5], [1.3, 0.7, -2.2]] {
            let (p, m) = (apparent_about(&l, c), apparent_about(&l, c.map(|x| -x)));
            assert_eq!((p.mass, m.mass), (zero.mass, zero.mass), "{name}");
            let x = [[0.0, -c[2], c[1]], [c[2], 0.0, -c[0]], [-c[1], c[0], 0.0]];
            let l2 = l.unitl * l.unitl;
            for i in 0..3 {
                for j in 0..3 {
                    let mut carried = 0.0;
                    for a in 0..3 {
                        for b in 0..3 {
                            carried += x[i][a] * zero.mass[a][b] * x[j][b] * l2;
                        }
                    }
                    let (got, want) = (
                        p.inertia[i][j] + m.inertia[i][j],
                        2.0 * (zero.inertia[i][j] + carried),
                    );
                    let peak =
                        (0..3).fold(0.0, |s: f64, k| s.max(p.inertia[k][k]).max(m.inertia[k][k]));
                    assert!(
                        (got - want).abs() <= 1e-12 * peak,
                        "{name} {c:?} {i}{j}: {got} {want}"
                    );
                }
            }
        }
    }
}

/// How far `m` is from the nearest of `others`, over its own size, in
/// percent, and that mode.
fn change<'a>(m: &Mode, others: &'a [Mode]) -> (f64, &'a Mode) {
    let d = |n: &Mode| (n.value.re - m.value.re).hypot(n.value.im - m.value.im);
    let n = others
        .iter()
        .min_by(|p, q| d(p).total_cmp(&d(q)))
        .expect("modes");
    (100.0 * d(n) / m.value.re.hypot(m.value.im), n)
}

/// docs/dynamics.md's table: run case 1's modes with the air's inertia
/// about the CG instead of the origin. Every mode's change is its
/// first-order one (`w^H dA v`) to 15 percent of it, and the short period's is the
/// largest except on plane, whose origin is next to its CG.
#[test]
fn the_modes_with_the_inertia_about_the_cg() {
    let mut rows = Vec::new();
    for name in SAMPLES {
        let l = loaded(name);
        let inp = inputs(&l);
        assert_eq!(inp.ainer, apparent_mass(&l.mesh, l.unitl).inertia, "{name}");
        let moved = SysInputs {
            ainer: apparent_about(&l, cg(&inp)).inertia,
            ..inp.clone()
        };
        let (before, after) = (modes(&inp), modes(&moved));
        assert_eq!(before.len(), after.len(), "{name}");
        let infos = mode_infos(&before, inp.parval[ip::VEE]);
        let (a, b) = (sysmat(&inp).unwrap().a, sysmat(&moved).unwrap().a);
        let da = std::array::from_fn(|i| std::array::from_fn(|j| b[i][j] - a[i][j]));
        let left = left_modes(&a, &before).unwrap();
        let of = |n: ModeName| {
            let k = infos.iter().position(|i| i.name == n).expect("named");
            change(&before[k], &after).0
        };
        let mut largest: f64 = 0.0;
        for (m, w) in before.iter().zip(&left) {
            let size = m.value.re.hypot(m.value.im);
            let first = eigenvalue_change(m, w, &da);
            let first = 100.0 * first.re.hypot(first.im) / size;
            let (exact, _) = change(m, &after);
            assert!(
                (first - exact).abs() <= 0.15 * exact + 1e-6,
                "{name}: {exact} {first}"
            );
            largest = largest.max(exact);
        }
        let (short, dutch) = (of(ModeName::ShortPeriod), of(ModeName::DutchRoll));
        assert_eq!(largest == short, name != "plane", "{name}");
        let rho = inp.parval[ip::RHO];
        rows.push(format!(
            "| {name} | {:.1} % | {:.1} % | {short:.2} % | {dutch:.2} % |",
            100.0 * inp.ainer[1][1] * rho / inp.parval[ip::IXX + 1],
            100.0 * moved.ainer[1][1] * rho / inp.parval[ip::IXX + 1],
        ));
    }
    let doc = doc_text("docs/dynamics.md");
    let table = rows.join("\n");
    assert!(
        doc.contains(&format!("|---|---|---|---|---|\n{table}\n")),
        "{table}"
    );
}

/// The same airplane drawn 100 length units further aft, CG and all, flies
/// the same but has other modes in AVL; about the CG they are the same.
#[test]
fn only_the_inertia_about_the_cg_forgets_where_the_file_starts() {
    let l = loaded("plane");
    let inp = inputs(&l);
    let shift = |x: [f64; 3]| [x[0] - 100.0, x[1], x[2]];
    let at = |c: [f64; 3]| {
        modes(&SysInputs {
            ainer: apparent_about(&l, c).inertia,
            ..inp.clone()
        })
    };
    let short = mode_infos(&modes(&inp), inp.parval[ip::VEE])
        .iter()
        .position(|i| i.name == ModeName::ShortPeriod)
        .unwrap();
    // AVL's, before and after the move: about the origin, 100 ahead.
    let (here, there) = (at([0.0; 3]), at(shift([0.0; 3])));
    assert_eq!(here[short].value, modes(&inp)[short].value);
    assert!(change(&here[short], &there).0 > 10.0);
    // About the CG: moving the file moves the CG with it.
    let mut far = Loaded {
        mesh: l.mesh.clone(),
        file: l.file.clone(),
        run: RunFile::Missing,
        run_name: String::new(),
        unitl: l.unitl,
    };
    for s in &mut far.mesh.strips {
        s.le.x += 100.0;
    }
    let c = cg(&inp);
    let (p, q) = (
        apparent_about(&l, c).inertia,
        apparent_about(&far, [c[0] + 100.0, c[1], c[2]]).inertia,
    );
    for k in 0..3 {
        for j in 0..3 {
            assert!((p[k][j] - q[k][j]).abs() <= 1e-12 * p[0][0], "{k}{j}");
        }
    }
}
