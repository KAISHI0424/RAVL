//! T709: the loads add up. Each surface's loads are its strips' loads
//! summed as SFFORC sums them, and the totals are the surfaces counted in
//! the total loads (`LFLOAD`) plus the bodies, with AVL's doubling and
//! zeroing for a y symmetry plane and the baseline drag `CDo`. Checked on
//! AVL's own numbers (the `FS`, `FB` and `SB` machine-readable listings of
//! one session, T360) and on VOLAR's own solution at the same state, for
//! the six solver samples, to 1e-12 of each identity's largest term.

mod common;

use common::{DTR, load_case, printed_point, solved};
use volar_aero::aic::image_planes;
use volar_aero::{Loads, references};
use volar_geom::Vec3;
use volar_testdata::{CommandFormat, SOLVER_CASES, command_output, parse_mrf, reference_case};

const TOL: f64 = 1e-12;

fn nums(l: &str) -> Vec<f64> {
    l.split('|')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|t| t.parse().unwrap())
        .collect()
}

/// One surface of AVL's `mrf/fs-1.txt`: its loads line (CL, Cl, CY, Cm,
/// CD, Cn, CDi, CDv) and its strips' (area, local cdv).
struct AvlSurface {
    loads: Vec<f64>,
    strips: Vec<(f64, f64)>,
}

fn avl_surfaces(name: &str) -> Vec<AvlSurface> {
    let raw = command_output(name, CommandFormat::Mrf, "fs")
        .unwrap()
        .replace("\r\n", "\n");
    let lines: Vec<&str> = raw.lines().collect();
    assert_eq!(&lines[..2], ["STRP", "VERSION 1.0"], "{name}");
    let n = nums(lines[6])[0] as usize;
    let mut at = 7;
    let mut out = Vec::new();
    for _ in 0..n {
        assert_eq!(lines[at], "SURFACE", "{name}");
        let ns = nums(lines[at + 2])[2] as usize;
        let strips = (0..ns)
            .map(|k| {
                let r = nums(lines[at + 8 + k]);
                (r[5], r[11])
            })
            .collect();
        out.push(AvlSurface {
            loads: nums(lines[at + 4]),
            strips,
        });
        at += 8 + ns;
    }
    assert_eq!(lines.len(), at, "{name}");
    out
}

/// AVL's body lines of `mrf/fb-1.txt`: CL, CD, Cm, CY, Cn, Cl.
fn avl_bodies(name: &str) -> Vec<[f64; 6]> {
    command_output(name, CommandFormat::Mrf, "fb")
        .unwrap()
        .lines()
        .filter(|l| l.contains("| Body Forces"))
        .map(|l| {
            let v = nums(l);
            [v[4], v[5], v[6], v[7], v[8], v[9]]
        })
        .collect()
}

/// `want` equals the sum of `terms` to `TOL` of the largest of them all;
/// returns the error as a part of that scale.
fn check_sum(what: &str, want: f64, terms: &[f64]) -> f64 {
    let sum: f64 = terms.iter().sum();
    let scale = terms.iter().fold(want.abs(), |m, t| m.max(t.abs()));
    let err = if scale > 0.0 {
        (sum - want).abs() / scale
    } else {
        (sum - want).abs()
    };
    assert!(err <= TOL, "{what}: {sum:e} vs {want:e} ({err:e})");
    err
}

/// The freestream direction of VINFAB at alpha, beta (radians).
fn vinf(alpha: f64, beta: f64) -> [f64; 3] {
    [
        alpha.cos() * beta.cos(),
        -beta.sin(),
        alpha.sin() * beta.cos(),
    ]
}

/// AVL's numbers: the surfaces' viscous drag from their strips, and the
/// totals from the surfaces and bodies. Returns the worst error.
fn check_avl(name: &str) -> f64 {
    let (case, mesh) = load_case(name);
    let sb = parse_mrf(&command_output(name, CommandFormat::Mrf, "sb").unwrap())
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let s = |k: &str| sb.scalar(k).unwrap_or_else(|| panic!("{name}: no {k}"));
    let refs = references(&case.avl.header);
    let surfaces = avl_surfaces(name);
    let bodies = avl_bodies(name);
    assert_eq!(surfaces.len(), mesh.surfaces.len(), "{name}");
    assert_eq!(bodies.len(), mesh.bodies.len(), "{name}");
    let mut worst = 0.0f64;

    // CDVSURF = sum of CDV_LSTRP * SR / SREF.
    for (k, sf) in surfaces.iter().enumerate() {
        let terms: Vec<f64> = sf.strips.iter().map(|(a, c)| c * a / refs.sref).collect();
        worst = worst.max(check_sum(
            &format!("{name} surface {k} CDv"),
            sf.loads[7],
            &terms,
        ));
    }

    // The FB listing gives the bodies' side force in body axes; it is the
    // stability-axis one only without sideslip (T390 adds such a state).
    // bd's trimmed state has a sideslip of 1e-14 degrees, whose share is
    // far below the limit.
    assert!(
        s("Beta").abs() < 1e-9,
        "{name}: the body CY needs zero sideslip"
    );
    let iysym = image_planes(&case.avl.header).iysym;
    let st = &reference_case(name).unwrap().stability[0];
    let cdo = printed_point(&case, st, 0, name).cdref;
    let v = vinf(s("Alpha") * DTR, s("Beta") * DTR);
    let counted: Vec<&AvlSurface> = surfaces
        .iter()
        .zip(&mesh.surfaces)
        .filter(|(_, m)| m.in_total_loads)
        .map(|(a, _)| a)
        .collect();
    // (total, surface column, body column, kept with a y image plane)
    let rows: [(&str, usize, Option<usize>, bool); 7] = [
        ("CLtot", 0, Some(0), true),
        ("Cltot", 1, Some(5), false),
        ("CYtot", 2, Some(3), false),
        ("Cmtot", 3, Some(2), true),
        ("CDtot", 4, Some(1), true),
        ("Cntot", 5, Some(4), false),
        ("CDvis", 7, None, true),
    ];
    for (total, col, body_col, kept) in rows {
        let mut terms: Vec<f64> = counted.iter().map(|sf| sf.loads[col]).collect();
        if let Some(b) = body_col {
            terms.extend(bodies.iter().map(|r| r[b]));
        }
        let factor = match (iysym, kept) {
            (1, true) => 2.0,
            (1, false) => 0.0,
            _ => 1.0,
        };
        let mut terms: Vec<f64> = terms.iter().map(|t| factor * t).collect();
        match total {
            "CDtot" | "CDvis" => terms.push(cdo),
            "CYtot" => terms.push(cdo * v[1]),
            _ => {}
        }
        worst = worst.max(check_sum(&format!("{name} {total}"), s(total), &terms));
    }
    worst
}

/// The surface loads SFFORC sums from strips `range` of a solution.
fn strip_sum(
    mesh: &volar_geom::mesh::Mesh,
    strips: &[volar_aero::StripForce],
    range: std::ops::Range<usize>,
    refs: volar_aero::References,
) -> (Vec3, Vec3) {
    let mut cf = Vec3::ZERO;
    let mut cm = Vec3::ZERO;
    for j in range {
        let m = &mesh.strips[j];
        let sr = m.chord * m.width;
        let f = sr / refs.sref;
        let s = &strips[j];
        cf = Vec3::new(cf.x + s.cf.x * f, cf.y + s.cf.y * f, cf.z + s.cf.z * f);
        cm = Vec3::new(
            cm.x + s.cm.x * f * (m.chord / refs.bref),
            cm.y + s.cm.y * f * (m.chord / refs.cref),
            cm.z + s.cm.z * f * (m.chord / refs.bref),
        );
    }
    (cf, cm)
}

fn components(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// A total's name, its value in `Loads`, and whether a y image plane
/// keeps it (doubled) or zeroes it.
type Pick = (&'static str, fn(&Loads) -> f64, bool);

/// VOLAR's own solution: the surfaces from their strips (and a strip left
/// out breaks the sum), the totals from the surfaces and bodies.
fn check_own(name: &str, dropped: &mut usize) -> f64 {
    let (case, mesh) = load_case(name);
    let st = &reference_case(name).unwrap().stability[0];
    let p = printed_point(&case, st, 0, name);
    let sol = solved(&case, &mesh, &p, 0, true).unwrap();
    let refs = references(&case.avl.header);
    let mut worst = 0.0f64;
    for (k, (sf, loads)) in mesh.surfaces.iter().zip(&sol.surfaces).enumerate() {
        let range = sf.first_strip..sf.first_strip + sf.n_span;
        let (cf, cm) = strip_sum(&mesh, &sol.strips, range.clone(), refs);
        let got = [components(cf), components(cm)].concat();
        let want = [components(loads.cf), components(loads.cm)].concat();
        let peak = want.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for (c, (g, w)) in got.iter().zip(&want).enumerate() {
            let err = (g - w).abs() / peak.max(f64::MIN_POSITIVE);
            assert!(err <= TOL, "{name} surface {k} column {c}: {g:e} vs {w:e}");
            worst = worst.max(err);
        }
        // Without its most loaded strip the sum is off.
        let top = range
            .clone()
            .max_by(|a, b| {
                let size = |j: usize| sol.strips[j].cf.z.abs() + sol.strips[j].cf.y.abs();
                size(*a).total_cmp(&size(*b))
            })
            .unwrap();
        let mut short = sol.strips.clone();
        short[top].cf = Vec3::ZERO;
        let (cf_without, _) = strip_sum(
            &mesh,
            &short,
            sf.first_strip..sf.first_strip + sf.n_span,
            refs,
        );
        let off = components(cf_without)
            .iter()
            .zip(components(loads.cf))
            .fold(0.0f64, |m, (g, w)| m.max((g - w).abs()));
        let top_load = components(sol.strips[top].cf)
            .iter()
            .fold(0.0f64, |m, x| m.max(x.abs()));
        // (testdes carries no load at all: nothing to leave out.)
        if top_load > 0.0 {
            assert!(
                off > 1e3 * TOL * peak,
                "{name} surface {k}: a strip left out"
            );
            *dropped += 1;
        }
    }
    // The totals: surfaces in the total loads, bodies, images, CDo.
    let iysym = image_planes(&case.avl.header).iysym;
    let v = vinf(p.alpha, p.beta);
    let t: &Loads = &sol.totals.loads;
    let pick: [Pick; 6] = [
        ("CL", |l| l.cl, true),
        ("CD", |l| l.cd, true),
        ("CY", |l| l.cy, false),
        ("Cl", |l| l.cm.x, false),
        ("Cm", |l| l.cm.y, true),
        ("Cn", |l| l.cm.z, false),
    ];
    for (what, f, kept) in pick {
        let mut terms: Vec<f64> = mesh
            .surfaces
            .iter()
            .zip(&sol.surfaces)
            .filter(|(m, _)| m.in_total_loads)
            .map(|(_, l)| f(l))
            .collect();
        terms.extend(sol.bodies.iter().map(|b| match what {
            "CL" => b.cl,
            "CD" => b.cd,
            "CY" => b.cy,
            "Cl" => b.cm.x,
            "Cm" => b.cm.y,
            _ => b.cm.z,
        }));
        let factor = match (iysym, kept) {
            (1, true) => 2.0,
            (1, false) => 0.0,
            _ => 1.0,
        };
        let mut terms: Vec<f64> = terms.iter().map(|x| factor * x).collect();
        match what {
            "CD" => terms.push(p.cdref * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])),
            "CY" => terms.push(p.cdref * v[1]),
            _ => {}
        }
        worst = worst.max(check_sum(&format!("{name} own {what}"), f(t), &terms));
    }
    worst
}

#[test]
fn avls_loads_add_up() {
    for name in SOLVER_CASES {
        let worst = check_avl(name);
        eprintln!("{name}: AVL's numbers add up to {worst:e}");
    }
}

#[test]
fn volars_loads_add_up() {
    let mut dropped = 0;
    for name in SOLVER_CASES {
        let worst = check_own(name, &mut dropped);
        eprintln!("{name}: VOLAR's numbers add up to {worst:e}");
    }
    // Surfaces where leaving a strip out was shown to break the sum.
    assert_eq!(dropped, DROPPED);
}

/// Surfaces of the six samples with a load to leave out.
const DROPPED: usize = 33;
