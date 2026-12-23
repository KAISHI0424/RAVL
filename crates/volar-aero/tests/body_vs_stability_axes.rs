//! T373: the body-axis derivative matrix (DERMATB, the `SB` command)
//! against the stability-axis one (DERMATS, `ST`).
//!
//! Both come from the same sensitivities of AERO's totals, so one gives
//! the other: undo the SB listing's signs and scales, turn the force and
//! the moment by alpha, and apply the chain rule from (u, v, w, p, q, r)
//! to (alpha, beta, p', q, r'). The two are defined alike but for what
//! AVL leaves out of the stability-axis lift, drag and side force:
//!
//! - the baseline drag `CDREF` is in the body-axis force and its
//!   derivatives, but of the stability-axis values only `CD` has it
//!   (`CLTOT_U` and `CYTOT_U` get no term);
//! - lift and drag turn into each other with alpha (`CLTOT_A = -CD`,
//!   `CDTOT_A = CL`), but the bodies' and the baseline drag's share do not.
//!
//! The relation with these two rules holds to rounding: for VOLAR's two
//! matrices in both axis conventions, and for AVL's own two listings of
//! the six solver samples. With the whole force turned instead, exactly
//! three entries move, by the bodies' drag, the bodies' lift and the
//! baseline drag.

mod common;

use common::{load_case, printed_point, solved};
use proptest::prelude::*;
use std::sync::OnceLock;
use volar_aero::{
    AxisOptions, BodyAxisDerivatives, OperatingPoint, References, Solution, body_axis_derivatives,
    force_derivatives, moment_derivatives, references, solve, stability_rates,
    variable_derivatives, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::case::Case;
use volar_testdata::{
    CommandFormat, MrfFile, SOLVER_CASES, command_output, parse_mrf, reference_case,
};

/// The limit, as a part of the block's largest value.
const TOL: f64 = 1e-12;

const BODY_ROWS: [&str; 6] = ["CX", "CY", "CZ", "Cl", "Cm", "Cn"];
const STABILITY_ROWS: [&str; 6] = ["CL", "CY", "CD", "Cl", "Cm", "Cn"];
const STATE_COLUMNS: [&str; 5] = ["a", "b", "p", "q", "r"];

/// The body-axis matrix as the SB listing has it: for each variable the
/// rows CX, CY, CZ, Cl, Cm, Cn.
#[derive(Debug, Clone, PartialEq)]
struct BodyMatrix {
    velocity: [[f64; 6]; 3],
    rate: [[f64; 6]; 3],
    controls: Vec<[f64; 6]>,
    designs: Vec<[f64; 6]>,
}

impl BodyMatrix {
    fn of(d: &BodyAxisDerivatives) -> Self {
        BodyMatrix {
            velocity: d.velocity.map(|x| x.rows()),
            rate: d.rate.map(|x| x.rows()),
            controls: d.controls.iter().map(|x| x.rows()).collect(),
            designs: d.designs.iter().map(|x| x.rows()).collect(),
        }
    }

    /// AVL's own listing (`mrf/sb-1.txt`).
    fn read(sb: &MrfFile, n_controls: usize, n_designs: usize, what: &str) -> Self {
        let one = |suffix: &str| {
            BODY_ROWS.map(|row| {
                let name = format!("{row}{suffix}");
                sb.scalar(&name)
                    .unwrap_or_else(|| panic!("{what}: no {name}"))
            })
        };
        let list = |suffix: &str, n: usize| -> Vec<[f64; 6]> {
            (0..n)
                .map(|k| {
                    BODY_ROWS.map(|row| per_variable(sb, &format!("{row}{suffix}"), n, what)[k])
                })
                .collect()
        };
        BodyMatrix {
            velocity: ["u", "v", "w"].map(one),
            rate: ["p", "q", "r"].map(one),
            controls: list("d*", n_controls),
            designs: list("g*", n_designs),
        }
    }
}

/// A row of per-variable values: a vector, or a scalar when there is one
/// variable.
fn per_variable(t: &MrfFile, key: &str, n: usize, what: &str) -> Vec<f64> {
    let v = match t.vector(key) {
        Some(v) => v.to_vec(),
        None => vec![t.scalar(key).unwrap_or_else(|| panic!("{what}: no {key}"))],
    };
    assert_eq!(v.len(), n, "{what}: {key}");
    v
}

/// The stability-axis listing: `by_state[row][column]` with the rows CL,
/// CY, CD, Cl', Cm, Cn' and the columns alpha, beta, p', q, r'; for each
/// control and design variable the six rows.
#[derive(Debug, Clone, PartialEq)]
struct StabilityMatrix {
    by_state: [[f64; 5]; 6],
    controls: Vec<[f64; 6]>,
    designs: Vec<[f64; 6]>,
}

impl StabilityMatrix {
    /// VOLAR's DERMATS.
    fn of(sol: &Solution, p: &OperatingPoint, dir: f64, refs: References) -> Self {
        let fs = vinfab(p.alpha, p.beta);
        let rates = stability_rates(p.wrot, p.alpha, dir);
        let f = force_derivatives(&sol.totals, &fs, &rates, refs);
        let m = moment_derivatives(&sol.totals, &fs, &rates, p.alpha, dir, refs);
        let (dc, dg) = variable_derivatives(&sol.totals, p.alpha, dir);
        let six = |x: &volar_aero::VariableDerivative| [x.cl, x.cy, x.cd, x.roll, x.pitch, x.yaw];
        StabilityMatrix {
            by_state: [f.cl, f.cy, f.cd, m.cl, m.cm, m.cn]
                .map(|d| [d.alpha, d.beta, d.p, d.q, d.r]),
            controls: dc.iter().map(six).collect(),
            designs: dg.iter().map(six).collect(),
        }
    }

    /// AVL's own listing (`st-1.txt`).
    fn read(st: &MrfFile, n_controls: usize, n_designs: usize, what: &str) -> Self {
        let list = |suffix: &str, n: usize| -> Vec<[f64; 6]> {
            (0..n)
                .map(|k| {
                    STABILITY_ROWS
                        .map(|row| per_variable(st, &format!("{row}{suffix}"), n, what)[k])
                })
                .collect()
        };
        StabilityMatrix {
            by_state: STABILITY_ROWS.map(|row| {
                STATE_COLUMNS.map(|c| {
                    let name = format!("{row}{c}");
                    st.scalar(&name)
                        .unwrap_or_else(|| panic!("{what}: no {name}"))
                })
            }),
            controls: list("d*", n_controls),
            designs: list("g*", n_designs),
        }
    }
}

/// What the relation needs besides the body-axis matrix.
#[derive(Debug, Clone, Copy)]
struct State {
    alpha: f64,
    beta: f64,
    /// The rotation in geometry axes, per unit speed and length.
    wrot: Vec3,
    /// AVL's `DIR`: -1 for the standard axes, 1 for the geometry axes.
    dir: f64,
    refs: References,
    /// The baseline drag `CDREF`.
    cdref: f64,
    /// The moments as both listings print them: Cl, Cm, Cn (body axes).
    moments: [f64; 3],
    /// The total lift and drag.
    cl: f64,
    cd: f64,
    /// The bodies' lift and drag, as they are in the totals.
    cl_bodies: f64,
    cd_bodies: f64,
}

impl State {
    fn of(case: &Case, sol: &Solution, p: &OperatingPoint, dir: f64) -> Self {
        let l = &sol.totals.loads;
        let (cl_bodies, cd_bodies) = bodies_lift_and_drag(case, sol);
        State {
            alpha: p.alpha,
            beta: p.beta,
            wrot: p.wrot,
            dir,
            refs: references(&case.avl.header),
            cdref: p.cdref,
            moments: [dir * l.cm.x, l.cm.y, dir * l.cm.z],
            cl: l.cl,
            cd: l.cd,
            cl_bodies,
            cd_bodies,
        }
    }
}

/// The bodies' summed lift and drag as AERO adds them (doubled with a y
/// symmetry plane).
fn bodies_lift_and_drag(case: &Case, sol: &Solution) -> (f64, f64) {
    let k = if case.avl.header.iysym == 1 { 2.0 } else { 1.0 };
    (
        k * sol.bodies.iter().map(|b| b.cl).sum::<f64>(),
        k * sol.bodies.iter().map(|b| b.cd).sum::<f64>(),
    )
}

/// How the body-axis force becomes lift, side force and drag.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rule {
    /// AVL's: see the top of this file.
    Avl,
    /// The whole force turned by alpha, the baseline drag and the bodies
    /// with it.
    WholeForce,
}

/// The stability-axis matrix that follows from the body-axis one.
fn stability_from_body(b: &BodyMatrix, s: &State, rule: Rule) -> StabilityMatrix {
    let (ca, sa) = (s.alpha.cos(), s.alpha.sin());
    let dir = s.dir;
    // The listing's sign of a row (CX, CY, CZ, Cl, Cm, Cn) or of a
    // variable (u, v, w and p, q, r): `dir` on x and z.
    let flip = |c: usize| if c % 3 == 1 { 1.0 } else { dir };
    let length = [s.refs.bref, s.refs.cref, s.refs.bref];

    // Back to the sensitivities in geometry axes, per unit (u, v, w) of
    // the freestream and per unit rotation.
    let unit: [[f64; 6]; 6] = std::array::from_fn(|n| {
        let k = n % 3;
        std::array::from_fn(|l| {
            if n < 3 {
                -(flip(l) * flip(k)) * b.velocity[k][l]
            } else {
                flip(l) * flip(k) * b.rate[k][l] * length[k] / 2.0
            }
        })
    });
    let variable = |c: &[f64; 6]| -> [f64; 6] { std::array::from_fn(|l| flip(l) * c[l]) };

    // The force and moment sensitivities to one variable, turned by
    // alpha: CL, CY, CD, roll, pitch, yaw about the stability axes.
    let fs = vinfab(s.alpha, s.beta);
    let v = [fs.v.x, fs.v.y, fs.v.z];
    let vmag = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let turned = |x: &[f64; 6], velocity: Option<usize>| -> [f64; 6] {
        let mut f = [x[0], x[1], x[2]];
        let mut cd_baseline = 0.0;
        if let (Rule::Avl, Some(k)) = (rule, velocity) {
            // The baseline drag CDREF*V*|V| is in the body-axis force
            // only; the drag has its own CDREF*|V|^2.
            for (l, fl) in f.iter_mut().enumerate() {
                let same = if l == k { vmag } else { 0.0 };
                *fl -= s.cdref * (same + v[l] * v[k] / vmag);
            }
            cd_baseline = s.cdref * 2.0 * v[k];
        }
        [
            -sa * f[0] + ca * f[2],
            f[1],
            ca * f[0] + sa * f[2] + cd_baseline,
            x[3] * ca + x[5] * sa,
            x[4],
            x[5] * ca - x[3] * sa,
        ]
    };
    let by_unit: [[f64; 6]; 6] = std::array::from_fn(|k| turned(&unit[k], (k < 3).then_some(k)));

    // The turn itself changes with alpha, at fixed body-axis values.
    let (cl, cd) = match rule {
        Rule::Avl => (
            s.cl - s.cl_bodies,
            s.cd - s.cd_bodies - s.cdref * vmag * vmag,
        ),
        Rule::WholeForce => (s.cl, s.cd),
    };
    let m = [dir * s.moments[0], s.moments[1], dir * s.moments[2]];
    let own_alpha = [
        -cd,
        0.0,
        cl,
        -m[0] * sa + m[2] * ca,
        0.0,
        -m[2] * sa - m[0] * ca,
    ];

    // The chain rule to alpha, beta and the stability-axis rates.
    let r = stability_rates(s.wrot, s.alpha, dir);
    let va = [fs.v_alpha.x, fs.v_alpha.y, fs.v_alpha.z];
    let vb = [fs.v_beta.x, fs.v_beta.y, fs.v_beta.z];
    let wa = [r.wrot_a.x, r.wrot_a.y, r.wrot_a.z];
    let by_state = std::array::from_fn(|row| {
        let x = |k: usize| by_unit[k][row];
        let sign = if row == 3 || row == 5 { dir } else { 1.0 };
        let al = (0..3).map(|k| x(k) * va[k] + x(3 + k) * wa[k]).sum::<f64>() + own_alpha[row];
        let be = (0..3).map(|k| x(k) * vb[k]).sum::<f64>();
        let rx = x(3) * r.wrot_rx.x + x(5) * r.wrot_rx.z;
        let rz = x(3) * r.wrot_rz.x + x(5) * r.wrot_rz.z;
        [
            sign * al,
            sign * be,
            sign * rx * 2.0 / s.refs.bref,
            sign * x(4) * 2.0 / s.refs.cref,
            sign * rz * 2.0 / s.refs.bref,
        ]
    });
    let column = |c: &[f64; 6]| {
        let mut t = turned(&variable(c), None);
        t[3] *= dir;
        t[5] *= dir;
        t
    };
    StabilityMatrix {
        by_state,
        controls: b.controls.iter().map(column).collect(),
        designs: b.designs.iter().map(column).collect(),
    }
}

fn peak<'a>(v: impl IntoIterator<Item = &'a f64>) -> f64 {
    v.into_iter().fold(0.0f64, |a, x| a.max(x.abs()))
}

/// Every value of a matrix with its name and its block's largest value in
/// `want`: the blocks are the alpha and beta columns, the rate columns,
/// the controls and the design variables.
fn entries(got: &StabilityMatrix, want: &StabilityMatrix) -> Vec<(String, f64, f64, f64)> {
    let mut out = Vec::new();
    for (from, to) in [(0, 2), (2, 5)] {
        let scale = peak(want.by_state.iter().flat_map(|r| &r[from..to]));
        for (row, name) in STABILITY_ROWS.iter().enumerate() {
            for (c, column) in STATE_COLUMNS.iter().enumerate().take(to).skip(from) {
                out.push((
                    format!("{name}{column}"),
                    got.by_state[row][c],
                    want.by_state[row][c],
                    scale,
                ));
            }
        }
    }
    for (suffix, g, w) in [
        ("d", &got.controls, &want.controls),
        ("g", &got.designs, &want.designs),
    ] {
        assert_eq!(g.len(), w.len());
        let scale = peak(w.iter().flatten());
        for (k, (gc, wc)) in g.iter().zip(w).enumerate() {
            for (row, name) in STABILITY_ROWS.iter().enumerate() {
                out.push((format!("{name}{suffix}{}", k + 1), gc[row], wc[row], scale));
            }
        }
    }
    out
}

/// Compares two stability-axis matrices; returns the number of values and
/// the worst error as a part of the block's largest value.
fn compare(
    what: &str,
    got: &StabilityMatrix,
    want: &StabilityMatrix,
) -> Result<(usize, f64), String> {
    let list = entries(got, want);
    let mut worst = 0.0f64;
    for (name, g, w, scale) in &list {
        if g == w {
            continue;
        }
        let err = (g - w).abs() / scale;
        if err.is_nan() || err > TOL {
            return Err(format!("{what}: {name} {g:e} vs {w:e} (error {err:e})"));
        }
        worst = worst.max(err);
    }
    Ok((list.len(), worst))
}

struct Sample {
    case: Case,
    mesh: Mesh,
    point: OperatingPoint,
    sol: Solution,
}

/// The first run case of a solver sample at the state AVL printed.
fn sample(name: &'static str) -> Sample {
    let (case, mesh) = load_case(name);
    let st = &reference_case(name).unwrap().stability[0];
    let point = printed_point(&case, st, 0, name);
    let sol = solved(&case, &mesh, &point, 0, true).unwrap_or_else(|e| panic!("{name}: {e}"));
    Sample {
        case,
        mesh,
        point,
        sol,
    }
}

/// VOLAR's two matrices, in both axis conventions; and the check sees a
/// change of any body-axis entry that the state lets through.
#[test]
fn the_stability_axis_matrix_follows_from_the_body_axis_one() {
    let mut values = 0;
    let mut worst = 0.0f64;
    let mut shifted = [0usize; 2];
    for name in SOLVER_CASES {
        let s = sample(name);
        let refs = references(&s.case.avl.header);
        for dir in [-1.0, 1.0] {
            let what = format!("{name} (DIR {dir})");
            let body = BodyMatrix::of(&body_axis_derivatives(&s.sol.totals, dir, refs));
            let want = StabilityMatrix::of(&s.sol, &s.point, dir, refs);
            let state = State::of(&s.case, &s.sol, &s.point, dir);
            let got = stability_from_body(&body, &state, Rule::Avl);
            let (n, w) = compare(&what, &got, &want).unwrap_or_else(|e| panic!("{e}"));
            values += n;
            worst = worst.max(w);
            // The other axis convention is another matrix.
            let mut other = state;
            other.dir = -dir;
            assert!(
                compare(&what, &stability_from_body(&body, &other, Rule::Avl), &want).is_err(),
                "{what}"
            );

            // One body-axis entry off by 1e-6 of the matrix's largest.
            // The axial velocity u only enters through sin(alpha) (and
            // sin(beta), zero here), so at zero angle of attack the
            // stability-axis matrix does not hold the u column.
            let size = peak(body.velocity.iter().chain(&body.rate).flatten());
            let u_counts = s.point.alpha.abs() > 1e-3;
            assert_eq!(u_counts, name != "testdes", "{name}");
            let mut slots: Vec<(usize, usize, usize)> = Vec::new();
            for k in 0..3 {
                for l in 0..6 {
                    slots.push((0, k, l));
                    slots.push((1, k, l));
                }
            }
            for k in 0..body.controls.len() {
                slots.extend((0..6).map(|l| (2, k, l)));
            }
            for k in 0..body.designs.len() {
                slots.extend((0..6).map(|l| (3, k, l)));
            }
            for (block, k, l) in slots {
                let mut off = body.clone();
                let var_size = peak(body.controls.iter().chain(&body.designs).flatten());
                match block {
                    0 => off.velocity[k][l] += 1e-6 * size,
                    1 => off.rate[k][l] += 1e-6 * size,
                    2 => off.controls[k][l] += 1e-6 * var_size,
                    _ => off.designs[k][l] += 1e-6 * var_size,
                }
                let seen =
                    compare(&what, &stability_from_body(&off, &state, Rule::Avl), &want).is_err();
                let must = block != 0 || k != 0 || u_counts;
                assert_eq!(seen, must, "{what}: entry {block} {k} {l}");
                shifted[usize::from(seen)] += 1;
            }
        }
    }
    eprintln!(
        "{values} values, worst {worst:e} of the block's largest; {} shifted entries seen, {} not",
        shifted[1], shifted[0]
    );
    assert_eq!((values, shifted), COVERED);
}

/// Values compared, and body-axis entries whose shift is (not seen, seen).
const COVERED: (usize, [usize; 2]) = (648, [12, 708]);

/// AVL's own two listings of the first run case (the SB listing of the
/// second reference session, T360, and the ST output), in its standard
/// axes. Only the bodies' lift and drag, which neither listing prints,
/// are VOLAR's.
#[test]
fn avls_sb_listing_gives_avls_st_listing() {
    let mut values = 0;
    let mut worst = 0.0f64;
    for name in SOLVER_CASES {
        let s = sample(name);
        let (nc, ng) = (s.mesh.n_controls, s.mesh.n_designs);
        let st = &reference_case(name).unwrap().stability[0];
        let sb = parse_mrf(&command_output(name, CommandFormat::Mrf, "sb").unwrap())
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!((sb.kind.as_str(), st.kind.as_str()), ("DERMATB", "DERMATS"));
        let head = |k: &str| sb.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
        // The two listings are of one state.
        for k in [
            "Alpha", "Beta", "pb/2V", "qc/2V", "rb/2V", "Mach", "Xref", "CLtot",
        ] {
            assert_eq!(
                head(k).to_bits(),
                st.scalar(k).unwrap().to_bits(),
                "{name} {k}"
            );
        }
        let (cl_bodies, cd_bodies) = bodies_lift_and_drag(&s.case, &s.sol);
        let state = State {
            alpha: s.point.alpha,
            beta: s.point.beta,
            wrot: s.point.wrot,
            dir: AxisOptions::default().dir(),
            refs: references(&s.case.avl.header),
            cdref: s.point.cdref,
            moments: [head("Cltot"), head("Cmtot"), head("Cntot")],
            cl: head("CLtot"),
            cd: head("CDtot"),
            cl_bodies,
            cd_bodies,
        };
        let body = BodyMatrix::read(&sb, nc, ng, name);
        let want = StabilityMatrix::read(st, nc, ng, name);
        let got = stability_from_body(&body, &state, Rule::Avl);
        let (n, w) = compare(name, &got, &want).unwrap_or_else(|e| panic!("{e}"));
        values += n;
        worst = worst.max(w);
    }
    eprintln!("AVL's listings: {values} values, worst {worst:e} of the block's largest");
    assert_eq!(values, COVERED.0 / 2);
}

/// Turning the whole body-axis force by alpha instead moves exactly three
/// entries: AVL's `CLa` is larger by the bodies' drag, its `CDa` smaller
/// by the bodies' lift (their forces do not turn with alpha), and its
/// `CYb` larger by the baseline drag (whose side force `-CDREF*sin(beta)`
/// AVL's side force derivative leaves out). All six states are without
/// sideslip.
#[test]
fn turning_the_whole_force_moves_three_entries() {
    let mut with = [Vec::new(), Vec::new()];
    for name in SOLVER_CASES {
        let s = sample(name);
        let refs = references(&s.case.avl.header);
        assert!(s.point.beta.abs() < 1e-12, "{name}");
        for dir in [-1.0, 1.0] {
            let body = BodyMatrix::of(&body_axis_derivatives(&s.sol.totals, dir, refs));
            let avl = StabilityMatrix::of(&s.sol, &s.point, dir, refs);
            let state = State::of(&s.case, &s.sol, &s.point, dir);
            let mut whole = stability_from_body(&body, &state, Rule::WholeForce);
            // Row CL, CD by alpha; row CY by beta.
            whole.by_state[0][0] += state.cd_bodies;
            whole.by_state[2][0] -= state.cl_bodies;
            whole.by_state[1][1] += state.cdref;
            let what = format!("{name} (DIR {dir})");
            compare(&what, &whole, &avl).unwrap_or_else(|e| panic!("{e}"));
        }
        let state = State::of(&s.case, &s.sol, &s.point, -1.0);
        let body = BodyMatrix::of(&body_axis_derivatives(&s.sol.totals, -1.0, refs));
        let avl = StabilityMatrix::of(&s.sol, &s.point, -1.0, refs);
        let whole = stability_from_body(&body, &state, Rule::WholeForce);
        let differs = compare(name, &whole, &avl).is_err();
        let bodies = state.cd_bodies != 0.0 || state.cl_bodies != 0.0;
        assert_eq!(differs, bodies || state.cdref != 0.0, "{name}");
        if bodies {
            with[0].push(name);
        }
        if state.cdref != 0.0 {
            with[1].push(name);
        }
    }
    // Bodies with a force, and a baseline drag.
    assert_eq!(with, [vec!["bd", "supra"], vec!["plane", "bd", "supra"]]);
}

fn vanilla() -> &'static (Case, Mesh) {
    static CASE: OnceLock<(Case, Mesh)> = OnceLock::new();
    CASE.get_or_init(|| load_case("vanilla"))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// At any state of vanilla (angles up to 15 degrees, rotation,
    /// deflected controls, a baseline drag), in either axis convention.
    #[test]
    fn the_relation_holds_at_any_state(
        alpha in -15.0f64..15.0,
        beta in -15.0f64..15.0,
        rates in prop::array::uniform3(-0.2f64..0.2),
        deflections in prop::array::uniform4(-10.0f64..10.0),
        cdref in prop_oneof![Just(0.0), 0.001f64..0.05],
        standard_axes in any::<bool>(),
    ) {
        let (case, mesh) = vanilla();
        prop_assert_eq!(mesh.n_controls, 4);
        let h = &case.avl.header;
        let refs = references(h);
        let dtr = std::f64::consts::PI / 180.0;
        let p = OperatingPoint {
            alpha: alpha * dtr,
            beta: beta * dtr,
            wrot: Vec3::new(
                rates[0] * 2.0 / refs.bref,
                rates[1] * 2.0 / refs.cref,
                rates[2] * 2.0 / refs.bref,
            ),
            delcon: deflections.to_vec(),
            mach: h.mach,
            xyz_ref: h.xyz_ref,
            cdref,
        };
        let sol = solve(&case.avl, mesh, &p, &[]).unwrap();
        let dir = if standard_axes { -1.0 } else { 1.0 };
        let body = BodyMatrix::of(&body_axis_derivatives(&sol.totals, dir, refs));
        let want = StabilityMatrix::of(&sol, &p, dir, refs);
        let state = State::of(case, &sol, &p, dir);
        let got = stability_from_body(&body, &state, Rule::Avl);
        let checked = compare("vanilla", &got, &want);
        prop_assert!(checked.is_ok(), "{:?}", checked);
        // With sideslip the u column counts whatever the angle of attack.
        if beta.abs() > 1.0 {
            let mut off = body.clone();
            off.velocity[0][2] += 1e-6 * peak(body.velocity.iter().flatten());
            let seen = compare("vanilla", &stability_from_body(&off, &state, Rule::Avl), &want);
            prop_assert!(seen.is_err());
        }
    }
}
