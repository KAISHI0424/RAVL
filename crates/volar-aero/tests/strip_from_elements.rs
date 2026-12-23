//! T710: a strip's spanloading `cnc` from its elements' loading. STFORC
//! sums `CNC = CR (ENSY dCFy + ENSZ dCFz)` over the strip's vortices with
//! the strip's Trefftz normal, while each element's `dCp` is the force along
//! its own bound-leg normal `ENV` over `DXV WSTRIP`. Where every vortex of a
//! strip has the strip's normal (no incidence, no camber slope; a deflected
//! control does not count, since STFORC's `ENV` is the undeflected normal),
//! the two agree: `cnc = sum(dCp DXV)`. Checked on AVL's numbers (`mrf/fe-1.txt`
//! of the six solver samples: strips with zero incidence and zero slopes)
//! and on VOLAR's own solve (strips whose vortex normals equal
//! `(0, ENSY, ENSZ)` to 1e-14, the rounding of AVL's normal arithmetic), to 1e-12 of the strip's summed
//! `|dCp DXV|`. On the other strips the sum is not `cnc`, so the rule's
//! condition matters.

mod common;

use common::{load_case, printed_point, solved};
use volar_aero::{AxisOptions, element_blocks};
use volar_testdata::{CommandFormat, SOLVER_CASES, command_output, parse_mrf, reference_case};

const TOL: f64 = 1e-12;

/// A vortex normal that is the strip's to rounding.
const NORMAL_TOL: f64 = 1e-14;

/// `(cnc - sum(dCp DXV)) / sum(|dCp DXV|)`, 0 for a strip without load.
fn misfit(cnc: f64, elements: &[(f64, f64)]) -> f64 {
    let sum: f64 = elements.iter().map(|(dcp, dx)| dcp * dx).sum();
    let scale: f64 = elements.iter().map(|(dcp, dx)| (dcp * dx).abs()).sum();
    if scale == 0.0 {
        assert_eq!(cnc, 0.0);
        0.0
    } else {
        (cnc - sum).abs() / scale
    }
}

/// AVL's strips from `mrf/fe-1.txt`: (incidence, cnc, [(slope, dCp, DXV)]).
type AvlStrip = (f64, f64, Vec<(f64, f64, f64)>);

fn avl_strips(name: &str) -> Vec<AvlStrip> {
    let f = parse_mrf(&command_output(name, CommandFormat::Mrf, "fe").unwrap()).unwrap();
    let rows = &f.rows;
    let mut out = Vec::new();
    let mut k = 0;
    while k < rows.len() {
        if rows[k].label != "Strip #, # Chordwise, First Vortex" {
            k += 1;
            continue;
        }
        let (geo, load) = (&rows[k + 1], &rows[k + 2]);
        assert!(
            geo.label.starts_with("Xle, Ave. Chord, Incidence"),
            "{name}"
        );
        assert!(load.label.starts_with("cl, cd, cdv, cn, ca, cnc"), "{name}");
        let mut elements = Vec::new();
        k += 3;
        while k < rows.len() && rows[k].label == "I, X, Y, Z, DX, Slope, dCp" {
            let v = &rows[k].values;
            elements.push((v[5], v[6], v[4]));
            k += 1;
        }
        out.push((geo.values[2], load.values[5], elements));
    }
    out
}

/// (strips, strips the rule covers, worst misfit there, strips elsewhere
/// whose sum misses cnc by more than 1e-6) on AVL's numbers.
fn check_avl(name: &str) -> (usize, usize, f64, usize) {
    let strips = avl_strips(name);
    let (mut flat, mut worst, mut off) = (0, 0.0f64, 0);
    for (j, (incidence, cnc, el)) in strips.iter().enumerate() {
        let loads: Vec<(f64, f64)> = el.iter().map(|(_, dcp, dx)| (*dcp, *dx)).collect();
        let m = misfit(*cnc, &loads);
        if *incidence == 0.0 && el.iter().all(|(s, _, _)| *s == 0.0) {
            assert!(m <= TOL, "{name} strip {}: {m:e}", j + 1);
            flat += 1;
            worst = worst.max(m);
        } else if m > 1e-6 {
            off += 1;
        }
    }
    (strips.len(), flat, worst, off)
}

/// The same on VOLAR's own solve at the state AVL printed.
fn check_own(name: &str) -> (usize, usize, f64, usize) {
    let (case, mesh) = load_case(name);
    let st = &reference_case(name).unwrap().stability[0];
    let p = printed_point(&case, st, 0, name);
    let sol = solved(&case, &mesh, &p, 0, true).unwrap();
    let blocks = element_blocks(&mesh, &sol, p.xyz_ref, AxisOptions::default().dir());
    let (mut n, mut flat, mut worst, mut off) = (0, 0, 0.0f64, 0);
    for b in &blocks {
        for (jj, s) in b.strips.iter().enumerate() {
            let j = b.first_strip - 1 + jj;
            let strip = &mesh.strips[j];
            let ens = [0.0, strip.trefftz_normal_y, strip.trefftz_normal_z];
            let vortices =
                &mesh.vortices[strip.first_vortex..strip.first_vortex + strip.n_vortices];
            assert_eq!(vortices.len(), s.elements.len(), "{name}");
            let loads: Vec<(f64, f64)> = s.elements.iter().map(|e| (e.dcp, e.dx)).collect();
            let m = misfit(s.cnc, &loads);
            let same_normal = vortices.iter().all(|v| {
                let e = v.normal_vortex;
                [e.x, e.y, e.z]
                    .iter()
                    .zip(&ens)
                    .all(|(a, b)| (a - b).abs() <= NORMAL_TOL)
            });
            if same_normal {
                assert!(m <= TOL, "{name} strip {}: {m:e}", j + 1);
                flat += 1;
                worst = worst.max(m);
            } else if m > 1e-6 {
                off += 1;
            }
            n += 1;
        }
    }
    (n, flat, worst, off)
}

#[test]
fn flat_strips_carry_their_elements_loading() {
    let (mut avl, mut own) = ((0, 0, 0), (0, 0, 0));
    for name in SOLVER_CASES {
        let a = check_avl(name);
        let o = check_own(name);
        eprintln!(
            "{name}: AVL {} of {} strips flat (worst {:e}, {} others off), VOLAR {} of {} (worst {:e}, {} off)",
            a.1, a.0, a.2, a.3, o.1, o.0, o.2, o.3
        );
        avl = (avl.0 + a.0, avl.1 + a.1, avl.2 + a.3);
        own = (own.0 + o.0, own.1 + o.1, own.2 + o.3);
    }
    assert_eq!(avl, AVL_COVERED);
    assert_eq!(own, OWN_COVERED);
}

/// Strips, strips the rule covers, other strips whose sum misses `cnc` by
/// more than 1e-6, on AVL's numbers and on VOLAR's.
const AVL_COVERED: (usize, usize, usize) = (421, 201, 220);
const OWN_COVERED: (usize, usize, usize) = (421, 201, 220);
