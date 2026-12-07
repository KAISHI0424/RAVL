//! T100: the spanwise shear and bending moment of the `VM` command
//! (`OUTVM`, getvm.f) against AVL's own listing in full precision
//! (`reference/outputs/<case>/mrf/vm-1.txt`, T360) for the first run case
//! of the six solver samples.
//!
//! Two checks: RAVL's own spanloading from a solve at the state AVL
//! printed, and AVL's own spanloading (the `c_cl` column of
//! `mrf/fs-1.txt`) through RAVL's integration, which isolates the
//! integration rule from the solver.

use ravl_aero::{
    AxisOptions, OperatingPoint, References, ShearStation, SurfaceShear, references, shear_bending,
    solve,
};
use ravl_geom::Vec3;
use ravl_geom::input::load_avl_bytes;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{Case, RunFile, load};
use ravl_io::run::tables::Parameter;
use ravl_testdata::{
    CommandFormat, MrfFile, SOLVER_CASES, command_output, reference_case, runs_dir,
};

const DTR: f64 = std::f64::consts::PI / 180.0;
/// The limit with RAVL's own spanloading, as a part of a surface's
/// largest shear or moment (of the listing's for a surface without load).
const TOL: f64 = 1e-12;
/// The limit with AVL's spanloading, which the listing gives to 16 digits.
const TOL_AVL_LOAD: f64 = 1e-14;

fn load_case(name: &str) -> (Case, Mesh) {
    let dir = runs_dir();
    let path = dir.join(format!("{name}.avl"));
    let case = load(&path).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let latin1 = ravl_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap_or_else(|e| panic!("{name}: {e}"));
    (case, mesh)
}

/// The state of run case 1 as AVL printed it.
fn printed_point(case: &Case, st: &MrfFile, what: &str) -> OperatingPoint {
    let s = |k: &str| st.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    OperatingPoint {
        alpha: s("Alpha") * DTR,
        beta: s("Beta") * DTR,
        wrot: Vec3::new(
            dir * s("pb/2V") * 2.0 / refs.bref,
            s("qc/2V") * 2.0 / refs.cref,
            dir * s("rb/2V") * 2.0 / refs.bref,
        ),
        delcon: st.controls.iter().map(|c| c.1).collect(),
        mach: s("Mach"),
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        cdref: match &case.run {
            RunFile::Read { tables, .. } => tables.parval[0][Parameter::Cd0 as usize],
            _ => case.avl.header.cdp_used(),
        },
    }
}

/// The numbers before the `|` of an MRF line.
fn numbers(line: &str) -> Vec<f64> {
    line.split('|')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|t| t.parse().unwrap_or_else(|e| panic!("{line:?}: {e}")))
        .collect()
}

/// AVL's VM listing: per surface (name, curve).
fn avl_listing(name: &str) -> Vec<(String, SurfaceShear)> {
    let text = command_output(name, CommandFormat::Mrf, "vm").unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        &lines[..3],
        ["VM", "VERSION 1.0", "Shear/q and Bending Moment/q vs Y"]
    );
    assert!(lines[4].ends_with("| Mach, alpha, CLtot, beta, Sref, Bref"));
    let n_surfaces = numbers(lines[5])[0] as usize;
    assert!(lines[5].ends_with("| # surfaces"));
    let station = |line: &str, end: &str| {
        assert!(
            line.ends_with(&format!("| 2Y/Bref, Vz/(q*Sref), Mx/(q*Bref*Sref){end}")),
            "{name}: {line:?}"
        );
        let v = numbers(line);
        assert_eq!(v.len(), 3, "{name}: {line:?}");
        ShearStation {
            y: v[0],
            shear: v[1],
            moment: v[2],
        }
    };
    let mut out = Vec::new();
    let mut k = 6;
    for n in 1..=n_surfaces {
        assert_eq!(lines[k], "SURFACE", "{name} line {k}");
        let title = lines[k + 1].trim_end().to_string();
        let head = numbers(lines[k + 2]);
        assert_eq!(head[0] as usize, n, "{name}");
        let nj = head[1] as usize;
        let range = numbers(lines[k + 3]);
        assert!(lines[k + 3].ends_with("| 2Ymin/Bref, 2Ymax/Bref"));
        let root = station(lines[k + 4], " : root");
        let strips = (0..nj).map(|j| station(lines[k + 5 + j], "")).collect();
        let tip = station(lines[k + 5 + nj], " : tip");
        out.push((
            title,
            SurfaceShear {
                y_min: range[0],
                y_max: range[1],
                root,
                strips,
                tip,
            },
        ));
        k += 6 + nj;
    }
    assert_eq!(k, lines.len(), "{name}: lines after the last surface");
    out
}

/// AVL's own spanloading: the `c_cl` column of every strip line of the
/// FS listing, in strip order.
fn avl_spanloading(name: &str) -> Vec<f64> {
    let text = command_output(name, CommandFormat::Mrf, "fs").unwrap();
    let header =
        "j, Xle, Yle, Zle, Chord, Area, c_cl, ai, cl_perp, cl, cd, cdv, cm_c/4, cm_LE, C.P.x/c";
    let mut out = Vec::new();
    let mut in_strips = false;
    for line in text.lines() {
        if line == header {
            in_strips = true;
        } else if line == "SURFACE" {
            in_strips = false;
        } else if in_strips {
            let v = numbers(line);
            assert_eq!(v.len(), 15, "{name}: {line:?}");
            assert_eq!(v[0] as usize, out.len() + 1, "{name}: strip order");
            out.push(v[6]);
        }
    }
    out
}

fn stations(s: &SurfaceShear) -> Vec<ShearStation> {
    let mut v = vec![s.root];
    v.extend(&s.strips);
    v.push(s.tip);
    v
}

/// Compares one surface's curve; `listing` holds the listing's largest
/// shear and moment. Returns the worst error.
fn compare(
    what: &str,
    got: &SurfaceShear,
    want: &SurfaceShear,
    listing: (f64, f64),
    tol: f64,
) -> Result<f64, String> {
    let (g, w) = (stations(got), stations(want));
    if g.len() != w.len() {
        return Err(format!("{what}: {} stations, AVL {}", g.len(), w.len()));
    }
    let peak = |f: fn(&ShearStation) -> f64, top: f64| {
        let own = w.iter().fold(0.0f64, |m, s| m.max(f(s).abs()));
        // A surface without load holds rounding noise: measure it by the
        // listing's largest value, and a listing without any load in
        // absolute terms.
        if own > 1e-10 * top {
            own
        } else if top > 0.0 {
            top
        } else {
            1.0
        }
    };
    let scales = [
        1.0,
        1.0,
        1.0,
        peak(|s| s.shear, listing.0),
        peak(|s| s.moment, listing.1),
    ];
    let mut worst = 0.0f64;
    let mut check = |name: &str, a: f64, b: f64, scale: f64| {
        let err = (a - b).abs() / scale;
        if err.is_nan() || err > tol {
            return Err(format!("{what} {name}: {a:e} vs {b:e} (error {err:e})"));
        }
        worst = worst.max(err);
        Ok(())
    };
    check("2Ymin/Bref", got.y_min, want.y_min, scales[0])?;
    check("2Ymax/Bref", got.y_max, want.y_max, scales[1])?;
    for (k, (a, b)) in g.iter().zip(&w).enumerate() {
        check(&format!("station {k} y"), a.y, b.y, scales[2])?;
        check(&format!("station {k} shear"), a.shear, b.shear, scales[3])?;
        check(
            &format!("station {k} moment"),
            a.moment,
            b.moment,
            scales[4],
        )?;
    }
    Ok(worst)
}

/// The listing's largest shear and moment.
fn listing_peaks(listing: &[(String, SurfaceShear)]) -> (f64, f64) {
    let all: Vec<ShearStation> = listing.iter().flat_map(|s| stations(&s.1)).collect();
    (
        all.iter().fold(0.0f64, |m, s| m.max(s.shear.abs())),
        all.iter().fold(0.0f64, |m, s| m.max(s.moment.abs())),
    )
}

/// Runs both checks on one sample; returns (surfaces, stations, worst
/// error with RAVL's load, worst with AVL's load).
fn check_sample(name: &str) -> (usize, usize, f64, f64) {
    let (case, mesh) = load_case(name);
    let refs = references(&case.avl.header);
    let avl = avl_listing(name);
    let peaks = listing_peaks(&avl);
    // testdes is a flat wing at zero angle of attack: no load at all.
    assert_eq!(peaks.0 > 0.0 && peaks.1 > 0.0, name != "testdes", "{name}");
    assert_eq!(avl.len(), mesh.surfaces.len(), "{name}");

    let st = &reference_case(name).unwrap().stability[0];
    let p = printed_point(&case, st, name);
    let sol = solve(&case.avl, &mesh, &p, &vec![0.0; mesh.n_designs]).unwrap();
    let cnc: Vec<f64> = sol.strips.iter().map(|s| s.cnc).collect();
    let ours = shear_bending(&mesh, &cnc, refs);

    let avl_cnc = avl_spanloading(name);
    assert_eq!(avl_cnc.len(), mesh.strips.len(), "{name}");
    let from_avl = shear_bending(&mesh, &avl_cnc, refs);

    let (mut worst, mut worst_avl, mut n_stations) = (0.0f64, 0.0f64, 0);
    for (k, (title, want)) in avl.iter().enumerate() {
        let what = format!("{name} surface {} ({title})", k + 1);
        assert_eq!(mesh.surfaces[k].name.trim_end(), title, "{what}");
        worst =
            worst.max(compare(&what, &ours[k], want, peaks, TOL).unwrap_or_else(|e| panic!("{e}")));
        worst_avl = worst_avl.max(
            compare(&what, &from_avl[k], want, peaks, TOL_AVL_LOAD)
                .unwrap_or_else(|e| panic!("AVL's load: {e}")),
        );
        n_stations += want.strips.len() + 2;
        // The tip carries nothing, exactly.
        assert_eq!((want.tip.shear, want.tip.moment), (0.0, 0.0), "{what}");
        assert_eq!(
            (ours[k].tip.shear.abs(), ours[k].tip.moment.abs()),
            (0.0, 0.0),
            "{what}"
        );
    }
    (avl.len(), n_stations, worst, worst_avl)
}

#[test]
fn the_six_solver_samples_give_avls_vm_listing() {
    use rayon::prelude::*;
    let results: Vec<(usize, usize, f64, f64)> = SOLVER_CASES
        .par_iter()
        .map(|name| check_sample(name))
        .collect();
    let surfaces: usize = results.iter().map(|r| r.0).sum();
    let n_stations: usize = results.iter().map(|r| r.1).sum();
    let worst = results.iter().fold(0.0f64, |m, r| m.max(r.2));
    let worst_avl = results.iter().fold(0.0f64, |m, r| m.max(r.3));
    eprintln!(
        "{surfaces} surfaces, {n_stations} stations; worst {worst:e} with RAVL's spanloading, {worst_avl:e} with AVL's"
    );
    assert_eq!((surfaces, n_stations), COVERED);
}

/// Surfaces and stations (root, strips, tip) over the six samples.
const COVERED: (usize, usize) = (34, 489);

/// What the comparison catches, on vanilla: a shifted number, and the two
/// places where AVL's rule is not the textbook one.
#[test]
fn a_wrong_curve_is_caught() {
    let name = "vanilla";
    let (case, mesh) = load_case(name);
    let refs = references(&case.avl.header);
    let avl = avl_listing(name);
    let peaks = listing_peaks(&avl);
    let cnc = avl_spanloading(name);
    let good = shear_bending(&mesh, &cnc, refs);
    let wing = &avl[0].1;
    assert!(compare(name, &good[0], wing, peaks, TOL_AVL_LOAD).is_ok());

    // One number moved by ten times the limit.
    for which in 0..3 {
        let mut bad = good[0].clone();
        let mid = bad.strips.len() / 2;
        match which {
            0 => bad.strips[mid].shear += 10.0 * TOL * wing.root.shear,
            1 => bad.root.moment += 10.0 * TOL * wing.root.moment,
            _ => bad.strips[mid].y += 10.0 * TOL,
        }
        assert!(
            compare(name, &bad, wing, peaks, TOL).is_err(),
            "shift {which}"
        );
    }
    // The spanloading of another strip order (the mirror wing's) fails.
    let mut swapped = cnc.clone();
    swapped.reverse();
    let bad = shear_bending(&mesh, &swapped, refs);
    assert!(compare(name, &bad[0], wing, peaks, TOL).is_err());

    // AVL's root step is half the mean width of the first two strips,
    // not half the first strip's own width: with the wing's cosine
    // spacing the textbook value is visibly different.
    let first = mesh.surfaces[0].first_strip;
    let (w0, w1) = (mesh.strips[first].width, mesh.strips[first + 1].width);
    assert!((w0 - w1).abs() > 0.1 * w0, "unequal strips at the root");
    let v0 = wing.strips[0].shear * refs.sref;
    let textbook = (v0 + cnc[first] * 0.5 * w0) / refs.sref;
    let avls = (v0 + cnc[first] * 0.5 * (0.5 * (w0 + w1))) / refs.sref;
    assert!((avls - wing.root.shear).abs() < 1e-13 * wing.root.shear);
    assert!((textbook - wing.root.shear).abs() > 1e-3 * wing.root.shear);
}

/// A flat rectangular wing with equal strips and a constant spanloading:
/// AVL's rule in numbers that can be checked by hand.
#[test]
fn a_constant_load_on_equal_strips_by_hand() {
    let text = "\
Flat wing
0.0
0 0 0.0
8.0 1.0 8.0
0.0 0.0 0.0
SURFACE
Wing
1 1.0 4 0.0
SECTION
0.0 0.0 0.0 1.0 0.0
SECTION
0.0 4.0 0.0 1.0 0.0
";
    let dir = runs_dir();
    let file = load_avl_bytes(text.as_bytes(), &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    assert_eq!((mesh.surfaces.len(), mesh.strips.len()), (1, 4));
    let refs = References {
        sref: 8.0,
        cref: 1.0,
        bref: 8.0,
    };
    // Four strips of width 1 with spanloading 2.
    let s = &shear_bending(&mesh, &[2.0; 4], refs)[0];
    assert_eq!((s.y_min, s.y_max), (0.0, 1.0));
    let y: Vec<f64> = s.strips.iter().map(|p| p.y).collect();
    assert_eq!(y, [0.125, 0.375, 0.625, 0.875]);
    // From the tip: the first step is half a strip with no load at the
    // tip end (shear 0.5 * (2 + 0) / 2 * 0.5 = 0.5), then one strip each
    // (+2), and half a step more to the root (+1).
    let shear: Vec<f64> = s.strips.iter().map(|p| p.shear * 8.0).collect();
    assert_eq!(shear, [6.5, 4.5, 2.5, 0.5]);
    assert_eq!(s.root.shear * 8.0, 7.5);
    // Moments: trapezoids of the shear over the same steps.
    let moment: Vec<f64> = s.strips.iter().map(|p| p.moment * 64.0).collect();
    assert_eq!(moment, [10.625, 5.125, 1.625, 0.125]);
    assert_eq!(s.root.moment * 64.0, 10.625 + 0.5 * (7.5 + 6.5) * 0.5);
    assert_eq!((s.root.y, s.tip.y), (0.0, 1.0));
    assert_eq!((s.tip.shear, s.tip.moment), (0.0, 0.0));
    // The curve is linear in the load.
    let twice = &shear_bending(&mesh, &[4.0; 4], refs)[0];
    for (a, b) in s.strips.iter().zip(&twice.strips) {
        assert_eq!((2.0 * a.shear, 2.0 * a.moment), (b.shear, b.moment));
    }
    // One value per strip, or a panic.
    assert!(std::panic::catch_unwind(|| shear_bending(&mesh, &[2.0; 3], refs)).is_err());
}
