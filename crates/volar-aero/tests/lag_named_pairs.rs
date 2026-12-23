//! T1321: lag pairs chosen by surface name, whatever the `COMPONENT`s
//! (`lag::lag_distances_named`, `lag::lag_distances_between`; VOLAR's own
//! option). b737 puts every surface in COMPONENT 1, so `lag_distances`
//! finds no pair and its alpha-dot terms are zero. With the pairs
//! Wing -> Stab and Wing -> Fin its Cm per alpha-hat is negative. Etkin
//! and Reid's tail-lag estimate from b737's own lattice (the stabilizer's
//! downwash gradient and in-situ lift slope, the lag from the wing's to
//! the stabilizer's quarter chord) is what VOLAR gives with that one lag
//! for every pair (1e-9); with each vortex's own lag VOLAR's value is 1.57
//! times it, because the stabilizer's lagged wash comes, weighted, from
//! 89 ft ahead rather than 53 ft (the swept wing's inboard vortices).
//! The numbers are pinned (1e-8 relative). Without
//! the option nothing changes: on plane the pairs `lag_distances` finds,
//! given back by index, equal it bit for bit. T1335: naming the pairs the
//! COMPONENT rule finds on plane (WING -> STAB, FIN; STAB -> FIN; FIN ->
//! STAB) and supra (both wing parts -> Stab, Fin; Stab -> Fin) gives its
//! pairs bit for bit, in any order of the names.

mod common;

use volar_aero::exec::{OperatingPoint, Prepared};
use volar_aero::lag::{
    alpha_dot_derivatives, alpha_dot_derivatives_with, lag_distances, lag_distances_between,
    lag_distances_named, lag_gamma, lag_normalwash, surface_normalwash, surfaces_named,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;

fn level(mesh: &Mesh, h: &volar_io::avl::Header) -> OperatingPoint {
    OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![0.0; mesh.n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: 0.0,
    }
}

/// Every vortex index of the surfaces `which`.
fn rows_of(mesh: &Mesh, which: &[usize]) -> Vec<usize> {
    which
        .iter()
        .flat_map(|&i| {
            let s = &mesh.surfaces[i];
            s.first_vortex..s.first_vortex + s.n_span * s.n_chord
        })
        .collect()
}

#[test]
fn b737_lags_its_tail_with_named_pairs() {
    let (case, mesh) = common::load_case("b737");
    let (avl, h) = (&case.avl, &case.avl.header);
    let p = Prepared::new(avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let pt = level(&mesh, h);
    let deldes = vec![0.0; mesh.n_designs];

    // Without the option: no pair, no lag terms.
    assert!(lag_distances(&mesh).is_empty());
    let none = alpha_dot_derivatives(&p, avl, &mesh, &pt, &deldes).unwrap();
    assert_eq!(none.cm[1], 0.0);
    assert_eq!(none.cl, 0.0);

    let wing = surfaces_named(&mesh, "Wing");
    let stab = surfaces_named(&mesh, "Stab");
    let fin = surfaces_named(&mesh, "Fin");
    assert_eq!((wing.len(), stab.len(), fin.len()), (2, 2, 1));
    let pairs = lag_distances_named(&mesh, &[("Wing", "Stab"), ("Wing", "Fin")]).unwrap();
    let got: Vec<(usize, usize)> = pairs.iter().map(|q| (q.upstream, q.downstream)).collect();
    let mut want = Vec::new();
    for &w in &wing {
        want.extend(stab.iter().chain(&fin).map(|&t| (w, t)));
    }
    want.sort_unstable();
    let mut sorted = got.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, want);
    let d = alpha_dot_derivatives_with(&p, avl, &mesh, &pt, &deldes, &pairs).unwrap();
    assert!(d.cm[1] < 0.0 && d.cl > 0.0, "{d:?}");

    // Etkin and Reid: Cm_alphadot = -2 a_t V_H (l_t / c) deps.
    let n = mesh.vortices.len();
    let stab_rows = rows_of(&mesh, &stab);
    let on_stab: Vec<bool> = (0..n).map(|k| stab_rows.contains(&k)).collect();
    let cm_of = |dw: &[f64]| {
        let rhs: Vec<f64> = dw.iter().map(|x| -x).collect();
        let g = p.lu().solve(&rhs).unwrap();
        p.circulation_coefficients(avl, &mesh, &pt, &deldes, &g)
            .unwrap()
            .1[1]
    };
    let parts = surface_normalwash(&mesh, p.aic(), p.unit_gamma(2));
    let wing_wash: Vec<f64> = (0..n)
        .map(|k| {
            if on_stab[k] {
                wing.iter().map(|&w| parts[w][k]).sum()
            } else {
                0.0
            }
        })
        .collect();
    let unit_angle: Vec<f64> = on_stab.iter().map(|&b| f64::from(u8::from(b))).collect();
    let cm_tail = cm_of(&unit_angle);
    let deps = -cm_of(&wing_wash) / cm_tail;
    assert!(deps > 0.05 && deps < 0.8, "{deps}");

    // The stabilizer alone, on b737's references.
    let mut tail = avl.clone();
    tail.surfaces.retain(|s| s.name == "Stab");
    tail.bodies.clear();
    let dir = volar_testdata::workspace_root().join("reference/avl-3.52/runs");
    let tmesh = Mesh::from_avl(&tail, &dir, false).unwrap();
    let tp = Prepared::new(&tail, &tmesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
    let cl_a = tp
        .solve(
            &tail,
            &tmesh,
            &level(&tmesh, h),
            &vec![0.0; tmesh.n_designs],
        )
        .unwrap()
        .totals
        .derivs
        .u[2]
        .cl;
    // Area and area-weighted quarter-chord x of the surfaces `which`.
    let planform = |which: &[usize]| {
        let strips: Vec<_> = mesh
            .strips
            .iter()
            .filter(|s| which.contains(&s.surface))
            .collect();
        let area: f64 = strips.iter().map(|s| s.chord * s.width).sum();
        let x = strips
            .iter()
            .map(|s| (s.le.x + 0.25 * s.chord) * s.chord * s.width)
            .sum::<f64>()
            / area;
        (area, x)
    };
    let (s_t, x_t) = planform(&stab);
    let (_, x_w) = planform(&wing);
    let (sref, c) = (h.sref, h.cref);
    let a_t = cl_a * sref / s_t;
    // The tail volume takes the arm from the reference point; the lag
    // (T1022's l_t, whose wing-tail model had its reference point at the
    // wing's quarter chord) runs from the wing's quarter chord.
    let l_t = x_t - h.xyz_ref[0];
    let l_lag = x_t - x_w;
    let v_h = s_t * l_t / (sref * c);
    let etkin = -2.0 * a_t * v_h * (l_lag / c) * deps;
    // The isolated stabilizer's a_t V_H against the moment per unit
    // stabilizer angle in the full lattice (the in-situ value).
    let cm_insitu = -a_t * v_h;
    assert!(
        (cm_tail - cm_insitu).abs() < 0.03 * cm_insitu.abs(),
        "{cm_tail} {cm_insitu}"
    );
    let insitu = 2.0 * cm_tail * (l_lag / c) * deps;

    // Etkin's assumption, one lag for every pair: VOLAR equals the in-situ
    // estimate to round-off.
    let gu = p.unit_gammas_at(&pt, &deldes);
    let mut flat = pairs.clone();
    for q in &mut flat {
        q.distance.iter_mut().for_each(|x| *x = l_lag);
    }
    let g = lag_gamma(&mesh, p.aic(), p.lu(), &gu[2], &flat, 1.0).unwrap();
    let g: Vec<f64> = g.iter().map(|x| x * 2.0 / c).collect();
    let uniform = p
        .circulation_coefficients(avl, &mesh, &pt, &deldes, &g)
        .unwrap()
        .1[1];
    assert!(
        (uniform - insitu).abs() < 1e-9 * insitu.abs(),
        "{uniform} {insitu}"
    );

    // With each vortex's own lag the stabilizer's lagged wash comes, on
    // average over its rows, from further ahead than the quarter chords.
    let wash = |q: &[volar_aero::lag::LagPair]| -> f64 {
        let dw = lag_normalwash(&mesh, p.aic(), &gu[2], q, 1.0);
        stab_rows.iter().map(|&k| dw[k]).sum()
    };
    let mean_lag = l_lag * wash(&pairs) / wash(&flat);
    eprintln!(
        "b737: deps {deps:.4}, a_t {a_t:.4}, S_t {s_t:.2}, l_t {l_t:.3}, lag {l_lag:.3}, \
         mean lag {mean_lag:.3}, V_H {v_h:.4}: Etkin {etkin:.4}, in situ {insitu:.4}, VOLAR {:.4}",
        d.cm[1]
    );
    let pinned = [
        (d.cm[1], CM_ALPHA_DOT),
        (insitu, CM_IN_SITU),
        (mean_lag, MEAN_LAG),
    ];
    for (got, want) in pinned {
        assert!(
            (got - want).abs() <= 1e-8 * want.abs(),
            "{got:e} vs {want:e}"
        );
    }
    // The ratio follows the lag ratio (within 10 %).
    let r = (d.cm[1] / insitu) / (mean_lag / l_lag);
    assert!((r - 1.0).abs() < 0.1, "{r}");
}

/// b737's Cm per alpha-hat with the Wing -> Stab, Fin pairs, Etkin's
/// in-situ estimate, and the stabilizer's wash-weighted mean lag (ft).
const CM_ALPHA_DOT: f64 = -20.094333434821372;
const CM_IN_SITU: f64 = -12.808843837598857;
const MEAN_LAG: f64 = 89.09176548658348;

#[test]
fn index_pairs_equal_the_component_rule_bit_for_bit() {
    for name in ["plane", "supra", "vanilla"] {
        let (_, mesh) = common::load_case(name);
        let auto = lag_distances(&mesh);
        let idx: Vec<(usize, usize)> = auto.iter().map(|q| (q.upstream, q.downstream)).collect();
        let again = lag_distances_between(&mesh, &idx);
        assert_eq!(again.len(), auto.len(), "{name}");
        for (a, b) in again.iter().zip(&auto) {
            assert_eq!((a.upstream, a.downstream), (b.upstream, b.downstream));
            let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<u64>>();
            assert_eq!(bits(&a.distance), bits(&b.distance), "{name}");
        }
    }
}

#[test]
fn self_pairs_pairs_ahead_and_unknown_names() {
    let (_, mesh) = common::load_case("b737");
    let wing = surfaces_named(&mesh, "Wing");
    let stab = surfaces_named(&mesh, "Stab");
    // A surface with itself, and a tail "upstream" of the wing ahead of it.
    assert!(lag_distances_between(&mesh, &[(wing[0], wing[0])]).is_empty());
    assert!(lag_distances_between(&mesh, &[(stab[0], wing[0])]).is_empty());
    // The given order is kept.
    let two = lag_distances_between(&mesh, &[(wing[1], stab[0]), (wing[0], stab[1])]);
    assert_eq!(
        two.iter()
            .map(|q| (q.upstream, q.downstream))
            .collect::<Vec<_>>(),
        [(wing[1], stab[0]), (wing[0], stab[1])]
    );
    assert!(surfaces_named(&mesh, "wing").is_empty());
    assert_eq!(
        lag_distances_named(&mesh, &[("Wing", "Tail")]),
        Err("no surface named \"Tail\"".to_string())
    );
    assert_eq!(
        lag_distances_named(&mesh, &[("wing", "Stab")]),
        Err("no surface named \"wing\"".to_string())
    );
}

/// The name pairs of `lag_distances`' pairs (an image named as its
/// surface), each once.
fn names_of(mesh: &Mesh) -> Vec<(String, String)> {
    let base = |i: usize| {
        let n = mesh.surfaces[i].name.trim_end_matches(' ');
        n.strip_suffix(" (YDUP)").unwrap_or(n).to_string()
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for q in lag_distances(mesh) {
        let p = (base(q.upstream), base(q.downstream));
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

#[test]
fn naming_the_component_pairs_gives_them_bit_for_bit() {
    for (name, want) in [("plane", 4usize), ("supra", 5)] {
        let (_, mesh) = common::load_case(name);
        let names = names_of(&mesh);
        assert_eq!(names.len(), want, "{name}: {names:?}");
        let refs: Vec<(&str, &str)> = names
            .iter()
            .map(|(u, d)| (u.as_str(), d.as_str()))
            .collect();
        let named = lag_distances_named(&mesh, &refs).unwrap();
        let auto = lag_distances(&mesh);
        assert_eq!(named, auto, "{name}");
        // Any order of the names, and a name pair given twice.
        let mut rev = refs.clone();
        rev.reverse();
        rev.push(refs[0]);
        assert_eq!(lag_distances_named(&mesh, &rev).unwrap(), auto, "{name}");
    }
}
