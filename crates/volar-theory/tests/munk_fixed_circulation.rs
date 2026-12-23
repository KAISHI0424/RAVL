//! T2006: Munk's stagger theorem at fixed circulation, through AVL's
//! design variables. The T479 pair (two elliptic AR 6 wings, span 2,
//! 16 intervals per half, 2 chordwise vortices, gap 0.5 span, both at
//! 6° incidence) with one design variable per section (a section
//! incidence change, which AVL's unit solutions make exactly linear).
//! Staggered, the design variables are solved (minimum norm, 34
//! unknowns for 32 strips) so that every strip's circulation equals the
//! unstaggered pair's; then the pair is solved with those values.

use std::path::Path;

use volar_aero::{
    Flow, OperatingPoint, core_size, design_unit_solutions, gamsum, image_planes, normalwash_aic,
    solve, unit_solutions, vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl};
use volar_theory::wings::EllipticWing;

/// Both wings, the upper one at `(stagger, 0, 1)`, every section with its
/// own design variable.
fn text(stagger: f64) -> String {
    let w = EllipticWing {
        aspect_ratio: 6.0,
        span: 2.0,
        intervals: 8,
        n_span: 1,
        n_chord: 2,
        ..Default::default()
    };
    let t = w.avl_text().unwrap();
    let start = t.find("SURFACE").unwrap();
    let (head, surface) = t.split_at(start);
    let mut out = head.to_string();
    for (name, dx, dz) in [("Lower", 0.0, 0.0), ("Upper", stagger, 1.0)] {
        let mut k = 0;
        let mut previous = "";
        for line in surface.lines() {
            if line == "Wing" {
                out += &format!("{name}\n");
            } else if previous.starts_with("#Xle") {
                // Xle Yle Zle Chord Ainc Nspan Sspace: 6° incidence.
                let v: Vec<&str> = line.split_whitespace().collect();
                out += &format!(
                    "{} {} {} {} 6.0 {} {}\nDESIGN\n{}{k:02} 1.0\n",
                    v[0],
                    v[1],
                    v[2],
                    v[3],
                    v[5],
                    v[6],
                    &name[..1]
                );
                k += 1;
            } else {
                out += line;
                out += "\n";
            }
            if previous == "#Nchordwise Cspace" {
                out += &format!("TRANSLATE\n{dx} 0.0 {dz}\n");
            }
            previous = line;
        }
    }
    out
}

fn parsed(stagger: f64) -> (AvlFile, Mesh) {
    let f = parse_avl(&text(stagger)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    (f, mesh)
}

fn op(f: &AvlFile) -> OperatingPoint {
    OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    }
}

/// Each strip's circulation (the sum over its vortices) at `deldes`.
fn strip_circulation(f: &AvlFile, mesh: &Mesh, deldes: &[f64]) -> Vec<f64> {
    let r = f.header.xyz_ref;
    let flow = Flow {
        vinf: vinfab(0.0, 0.0).v,
        wrot: Vec3::ZERO,
    };
    let planes = image_planes(&f.header);
    let core = core_size(&f.header);
    let aic = normalwash_aic(mesh, 1.0, &planes, &core);
    let g0 = unit_solutions(mesh, &aic, r, None).unwrap();
    let gg = design_unit_solutions(mesh, &aic, r, None).unwrap();
    let circ = gamsum(&g0, &[], &gg, &[], deldes, &flow);
    mesh.strips
        .iter()
        .map(|s| {
            circ.gam[s.first_vortex..s.first_vortex + s.n_vortices]
                .iter()
                .sum()
        })
        .collect()
}

/// Solves the square system `a x = b` (Gaussian elimination, partial
/// pivoting).
fn solve_dense(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .unwrap();
        a.swap(c, p);
        b.swap(c, p);
        let b_c = b[c];
        let (top, bottom) = a.split_at_mut(c + 1);
        let pivot = &top[c];
        for (row, br) in bottom.iter_mut().zip(b[c + 1..].iter_mut()) {
            let m = row[c] / pivot[c];
            for (x, p) in row[c..].iter_mut().zip(&pivot[c..]) {
                *x -= m * p;
            }
            *br -= m * b_c;
        }
    }
    let mut x = vec![0.0; n];
    for c in (0..n).rev() {
        let s: f64 = (c + 1..n).map(|k| a[c][k] * x[k]).sum();
        x[c] = (b[c] - s) / a[c][c];
    }
    x
}

/// The design values that make the staggered pair's strip circulations
/// equal `target` (minimum norm), and the largest miss.
fn match_circulation(f: &AvlFile, m: &Mesh, target: &[f64]) -> (Vec<f64>, f64) {
    let nd = m.n_designs;
    let base = strip_circulation(f, m, &vec![0.0; nd]);
    let cols: Vec<Vec<f64>> = (0..nd)
        .map(|k| {
            let mut d = vec![0.0; nd];
            d[k] = 1.0;
            strip_circulation(f, m, &d)
                .iter()
                .zip(&base)
                .map(|(a, b)| a - b)
                .collect()
        })
        .collect();
    let ns = base.len();
    let jjt: Vec<Vec<f64>> = (0..ns)
        .map(|i| {
            (0..ns)
                .map(|j| cols.iter().map(|c| c[i] * c[j]).sum())
                .collect()
        })
        .collect();
    let rhs: Vec<f64> = target.iter().zip(&base).map(|(t, b)| t - b).collect();
    let y = solve_dense(jjt, rhs);
    let x: Vec<f64> = cols
        .iter()
        .map(|c| c.iter().zip(&y).map(|(a, b)| a * b).sum())
        .collect();
    let got = strip_circulation(f, m, &x);
    let miss = got
        .iter()
        .zip(target)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    (x, miss)
}

#[test]
fn trefftz_drag_is_exactly_stagger_free_at_fixed_circulation() {
    let (f0, m0) = parsed(0.0);
    let nd = m0.n_designs;
    assert_eq!((nd, m0.strips.len()), (18, 16));
    let target = strip_circulation(&f0, &m0, &vec![0.0; nd]);
    let s0 = solve(&f0, &m0, &op(&f0), &vec![0.0; nd]).unwrap();
    let (cdff0, cd0) = (s0.far_field.value.cd, s0.totals.loads.cd);
    for (stagger, near) in [(0.5, 1.9e-4), (1.0, 4.4e-4), (2.0, 5.4e-4), (-1.0, 5.1e-4)] {
        let (f, m) = parsed(stagger);
        let (x, miss) = match_circulation(&f, &m, &target);
        let s = solve(&f, &m, &op(&f), &x).unwrap();
        let (dff, dnear) = (
            s.far_field.value.cd / cdff0 - 1.0,
            s.totals.loads.cd / cd0 - 1.0,
        );
        let largest = x.iter().fold(0.0f64, |a, v| a.max(v.abs()));
        println!(
            "stagger {stagger}: circulation miss {miss:.1e}, largest design {largest:.3} deg, \
             CD_ff {dff:+.1e}, CD {dnear:+.3e}"
        );
        assert!(miss < 1e-14 && largest < 0.7, "{stagger}: {miss} {largest}");
        assert!(dff.abs() < 1e-12, "{stagger}: CD_ff {dff}");
        assert!((dnear / near - 1.0).abs() < 0.05, "{stagger}: CD {dnear}");
    }
}
