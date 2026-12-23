//! T261: the strip axes of AVL's ENCALC against AVL's own. Probe
//! `encalc_input` runs AVL 3.52's INPUT and then ENCALC (`SAXFR` 0.25, no
//! deflections), one process per file, on the 95 files of probe
//! `vortex_input` and the 18 `controls-geom` files, and prints per strip
//! `ESS`, `ENSY`, `ENSZ`, `XSREF`, `YSREF`, `ZSREF` and per vortex `ENC`,
//! `ENV`.
//!
//! VOLAR's `strip_axes` of each strip's vortices (`surface_vortices`, and
//! `image_vortices` for the `YDUPLICATE` images) must match on every
//! printed strip: bit for bit on Linux, 1e-12 (unit vectors) and 1e-10 of
//! the surface's size (points) elsewhere; NaN where AVL prints NaN.

use std::collections::BTreeMap;

use volar_geom::input::{control_counts, control_slots, design_counts, design_slots};
use volar_geom::normals::{
    SAXFR, design_derivatives, design_terms, normal_derivatives, strip_axes, vortex_normals,
};
use volar_geom::section::section_shape;
use volar_geom::strips::{
    Strip, StripControl, StripControls, Vortex, avl_surfaces, image_controls, image_strips,
    image_vortices, surface_area, surface_camber_slopes, surface_controls,
    surface_design_gradients, surface_strips, surface_vortices,
};
use volar_io::avl::parse_avl_in;
use volar_testdata::{probe_text, workspace_root};

struct Surf {
    imags: i32,
    jfrst: usize,
    nj: usize,
}

#[derive(Default)]
struct FileRun {
    label: String,
    name: String,
    surfs: Vec<Surf>,
    /// Strip j -> (IJFRST, NVSTRP, ESS, ENSY, ENSZ, SREF).
    axes: BTreeMap<usize, (usize, usize, [f64; 8])>,
    /// Surface n -> LNCOMP, LFWAKE, LFALBE, LFLOAD.
    flags: BTreeMap<usize, (i32, [bool; 3])>,
    /// Strip j -> LSSURF.
    lssurf: BTreeMap<usize, usize>,
    /// Vortex i -> LVNC, LVALBE, LVCOMP.
    vflags: BTreeMap<usize, (bool, bool, i32)>,
    /// Surface n -> SSURF, CAVESURF.
    areas: BTreeMap<usize, [f64; 2]>,
    /// (Vortex i, control n) -> ENC_D, ENV_D (printed when not all zero).
    derivs: BTreeMap<(usize, usize), [f64; 6]>,
    /// Vortex i -> ENC, ENV.
    normals: BTreeMap<usize, [f64; 6]>,
    /// Strip j -> AINC_G(j, 1..NDESIGN).
    ainc_g: BTreeMap<usize, Vec<f64>>,
    /// (Vortex i, design n) -> ENC_G, ENV_G (printed when not all zero).
    gderivs: BTreeMap<(usize, usize), [f64; 6]>,
}

fn num(s: &str) -> f64 {
    s.parse().unwrap_or_else(|_| panic!("bad number {s}"))
}

/// The labels of the probe's T608 files, left to mesh_assembly.rs.
const T608_LABELS: [&str; 3] = ["nvmax/", "nspan-zero/", "no-bfile/"];

fn runs() -> (usize, Vec<FileRun>) {
    let text = probe_text("encalc_input").unwrap();
    let mut tried = 0;
    let mut out: Vec<FileRun> = Vec::new();
    let mut skip = false;
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let n = |k: usize| f[k].parse::<usize>().unwrap();
        if f.first() == Some(&"TRY") {
            // T608's files (strips without vortices, surfaces without
            // strips) are checked through the mesh in mesh_assembly.rs.
            skip = T608_LABELS.iter().any(|l| f[1].starts_with(l));
        }
        if skip {
            tried += usize::from(f.first() == Some(&"TRY"));
            continue;
        }
        match f.first() {
            Some(&"TRY") => tried += 1,
            Some(&"FILE") => {
                assert_eq!(f[2], "0", "{line}");
                let (label, name) = f[1].split_once('/').unwrap();
                out.push(FileRun {
                    label: label.to_string(),
                    name: name.to_string(),
                    ..Default::default()
                });
            }
            Some(&"SURF") => {
                let r = out.last_mut().unwrap();
                assert_eq!(n(1), r.surfs.len() + 1);
                r.surfs.push(Surf {
                    imags: f[2].parse().unwrap(),
                    jfrst: n(3),
                    nj: n(4),
                });
            }
            Some(&"A") => {
                let r = out.last_mut().unwrap();
                assert_eq!(f.len(), 12, "{line}");
                let mut v = [0.0; 8];
                for (k, s) in f[4..12].iter().enumerate() {
                    v[k] = num(s);
                }
                assert!(r.axes.insert(n(1), (n(2), n(3), v)).is_none(), "{line}");
            }
            Some(&"SS") => {
                let r = out.last_mut().unwrap();
                assert_eq!(f.len(), 4, "{line}");
                assert!(
                    r.areas.insert(n(1), [num(f[2]), num(f[3])]).is_none(),
                    "{line}"
                );
            }
            Some(&"FL") => {
                let r = out.last_mut().unwrap();
                let t = |k: usize| f[k] == "T";
                let v = (f[2].parse().unwrap(), [t(3), t(4), t(5)]);
                assert!(r.flags.insert(n(1), v).is_none(), "{line}");
            }
            Some(&"LS") => {
                let r = out.last_mut().unwrap();
                assert!(r.lssurf.insert(n(1), n(2)).is_none(), "{line}");
            }
            Some(&"NF") => {
                let r = out.last_mut().unwrap();
                let v = (f[2] == "T", f[3] == "T", f[4].parse().unwrap());
                assert!(r.vflags.insert(n(1), v).is_none(), "{line}");
            }
            Some(&"ND") => {
                let r = out.last_mut().unwrap();
                assert_eq!(f.len(), 9, "{line}");
                let mut v = [0.0; 6];
                for (k, x) in f[3..9].iter().enumerate() {
                    v[k] = num(x);
                }
                assert!(r.derivs.insert((n(1), n(2)), v).is_none(), "{line}");
            }
            Some(&"G") => {
                let r = out.last_mut().unwrap();
                let v = f[2..].iter().map(|x| num(x)).collect();
                assert!(r.ainc_g.insert(n(1), v).is_none(), "{line}");
            }
            Some(&"NG") => {
                let r = out.last_mut().unwrap();
                assert_eq!(f.len(), 9, "{line}");
                let mut v = [0.0; 6];
                for (k, x) in f[3..9].iter().enumerate() {
                    v[k] = num(x);
                }
                assert!(r.gderivs.insert((n(1), n(2)), v).is_none(), "{line}");
            }
            Some(&"N") => {
                let r = out.last_mut().unwrap();
                assert_eq!(f.len(), 8, "{line}");
                let mut v = [0.0; 6];
                for (k, s) in f[2..8].iter().enumerate() {
                    v[k] = num(s);
                }
                assert!(r.normals.insert(n(1), v).is_none(), "{line}");
            }
            _ => {}
        }
    }
    (tried, out)
}

fn same(a: f64, b: f64, tol: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        a.is_nan() && b.is_nan()
    } else if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= tol
    }
}

fn dir_of(label: &str) -> std::path::PathBuf {
    match label {
        "runs" => workspace_root().join("reference/avl-3.52/runs"),
        l => workspace_root().join("tests/data/avl-quirks").join(l),
    }
}

/// Every surface's vortices in AVL's order: each surface from the file,
/// then its image.
fn all_vortices(r: &FileRun) -> Vec<Vec<Vec<Vortex>>> {
    let dir = dir_of(&r.label);
    let src = std::fs::read_to_string(dir.join(&r.name))
        .unwrap()
        .replace("\r\n", "\n");
    let file = parse_avl_in(&src, &dir).unwrap_or_else(|e| panic!("{}: {e}", r.name));
    let mut real = file.surfaces.iter();
    let mut out: Vec<Vec<Vec<Vortex>>> = Vec::new();
    let mut ydup = None;
    for avl in &r.surfs {
        if avl.imags == 1 {
            let s = real.next().unwrap();
            ydup = s.y_duplicate;
            out.push(surface_vortices(s).unwrap());
        } else {
            let prev = out.last().unwrap();
            out.push(image_vortices(prev, ydup.take().unwrap()));
        }
    }
    assert!(real.next().is_none(), "{}", r.name);
    out
}

const NAMES: [&str; 8] = [
    "ESSx", "ESSy", "ESSz", "ENSY", "ENSZ", "XSREF", "YSREF", "ZSREF",
];

#[test]
fn every_strip_axis_matches_avl() {
    let (tried, runs) = runs();
    assert_eq!((tried, runs.len()), (151, 134));
    let (mut compared, mut images, mut nan) = (0, 0, 0);
    for r in &runs {
        let vort = all_vortices(r);
        for (avl, vs) in r.surfs.iter().zip(&vort) {
            assert_eq!(vs.len(), avl.nj, "{}", r.name);
            let size = r
                .axes
                .range(avl.jfrst..avl.jfrst + avl.nj)
                .flat_map(|(_, v)| v.2[5..].iter())
                .filter(|x| x.is_finite())
                .fold(1.0f64, |m, x| m.max(x.abs()));
            for (k, strip) in vs.iter().enumerate() {
                let j = avl.jfrst + k;
                let Some(&(_, nv, w)) = r.axes.get(&j) else {
                    continue;
                };
                assert_eq!(nv, strip.len(), "{} strip {j}", r.name);
                let a = strip_axes(strip, SAXFR);
                let g = [
                    a.ess.x, a.ess.y, a.ess.z, a.ensy, a.ensz, a.sref.x, a.sref.y, a.sref.z,
                ];
                for (m, (x, y)) in g.iter().zip(&w).enumerate() {
                    let tol = if m < 5 { 1e-12 } else { 1e-10 * size };
                    assert!(
                        same(*x, *y, tol),
                        "{} strip {j} {} {x:e} vs AVL {y:e}",
                        r.name,
                        NAMES[m]
                    );
                    compared += 1;
                }
                images += usize::from(avl.imags == -1);
                nan += usize::from(w.iter().any(|x| x.is_nan()));
            }
        }
    }
    let printed: usize = runs.iter().map(|r| r.axes.len()).sum();
    assert_eq!(compared, printed * 8);
    assert!(images > 200, "{images}");
    assert!(nan > 0, "{nan}");
}

/// One surface's strips, vortices and camber slopes, in AVL's order.
type SurfaceData = Vec<(Strip, Vec<Vortex>, Vec<[f64; 2]>)>;

/// Every surface's strips, vortices and slopes in AVL's order (each surface
/// from the file, then its image), and the number of design variables.
fn all_data(r: &FileRun) -> (Vec<SurfaceData>, usize) {
    let dir = dir_of(&r.label);
    let src = std::fs::read_to_string(dir.join(&r.name))
        .unwrap()
        .replace("\r\n", "\n");
    let file = parse_avl_in(&src, &dir).unwrap();
    let mut real = file.surfaces.iter();
    let mut out: Vec<SurfaceData> = Vec::new();
    let mut ydup = None;
    for avl in &r.surfs {
        if avl.imags == 1 {
            let s = real.next().unwrap();
            ydup = s.y_duplicate;
            let shapes: Vec<_> = s
                .sections
                .iter()
                .map(|sec| section_shape(sec, &dir).unwrap())
                .collect();
            let strips = surface_strips(s).unwrap();
            let vort = surface_vortices(s).unwrap();
            let slopes = surface_camber_slopes(s, &shapes).unwrap();
            out.push(
                strips
                    .into_iter()
                    .zip(vort)
                    .zip(slopes)
                    .map(|((a, b), c)| (a, b, c))
                    .collect(),
            );
        } else {
            let prev = out.last().unwrap();
            let y = ydup.take().unwrap();
            let strips: Vec<Strip> = prev.iter().map(|d| d.0).collect();
            let vort: Vec<Vec<Vortex>> = prev.iter().map(|d| d.1.clone()).collect();
            let img = image_strips(&strips, y)
                .into_iter()
                .zip(image_vortices(&vort, y))
                .zip(prev.iter().map(|d| d.2.clone()))
                .map(|((a, b), c)| (a, b, c))
                .collect();
            out.push(img);
        }
    }
    (out, file.design_names().len())
}

/// T262: the normals ENC and ENV at no deflection, on every printed vortex
/// (images included): bit for bit on Linux, 1e-12 elsewhere.
#[test]
fn every_vortex_normal_matches_avl() {
    let (_, runs) = runs();
    let (mut compared, mut images, mut cambered) = (0, 0, 0);
    for r in &runs {
        let (data, n_designs) = all_data(r);
        let zeros = vec![0.0; n_designs];
        for (avl, surf) in r.surfs.iter().zip(&data) {
            assert_eq!(surf.len(), avl.nj, "{}", r.name);
            for (k, (strip, vs, sl)) in surf.iter().enumerate() {
                let j = avl.jfrst + k;
                let Some(&(ijfrst, _, _)) = r.axes.get(&j) else {
                    continue;
                };
                let axes = strip_axes(vs, SAXFR);
                let got = vortex_normals(strip.ainc, &zeros, &axes, vs, sl);
                assert_eq!(got.len(), vs.len());
                for (iv, g) in got.iter().enumerate() {
                    let Some(w) = r.normals.get(&(ijfrst + iv)) else {
                        continue;
                    };
                    let gv = [g.enc.x, g.enc.y, g.enc.z, g.env.x, g.env.y, g.env.z];
                    for (m, (x, y)) in gv.iter().zip(w).enumerate() {
                        assert!(
                            same(*x, *y, 1e-12),
                            "{} strip {j} vortex {} {} {x:e} vs AVL {y:e}",
                            r.name,
                            iv + 1,
                            ["ENCx", "ENCy", "ENCz", "ENVx", "ENVy", "ENVz"][m]
                        );
                        compared += 1;
                    }
                    images += usize::from(avl.imags == -1);
                    cambered += usize::from(sl[iv][0] != 0.0);
                }
            }
        }
    }
    let printed: usize = runs.iter().map(|r| r.normals.len()).sum();
    assert_eq!(compared, printed * 6);
    assert!(images > 500, "{images}");
    assert!(cambered > 1000, "{cambered}");
}

/// T268: every surface's area `SSURF` and mean chord `CAVESURF` (images
/// get their surface's), bit for bit on Linux, 1e-12 relative elsewhere.
#[test]
fn every_surface_area_matches_avl() {
    let (_, runs) = runs();
    let (mut surfaces, mut images, mut zero_width) = (0, 0, 0);
    for r in &runs {
        let (data, _) = all_data(r);
        assert_eq!(r.areas.len(), r.surfs.len(), "{}", r.name);
        let mut real = (0.0, 0.0);
        for (n, (avl, surf)) in r.surfs.iter().zip(&data).enumerate() {
            let strips: Vec<Strip> = surf.iter().map(|d| d.0).collect();
            let got = if avl.imags == 1 {
                real = surface_area(&strips);
                real
            } else {
                images += 1;
                real
            };
            let w = r.areas[&(n + 1)];
            for (m, (x, y)) in [got.0, got.1].iter().zip(&w).enumerate() {
                assert!(
                    same(*x, *y, 1e-12 * (1.0 + y.abs())),
                    "{} surface {} {} {x:e} vs AVL {y:e}",
                    r.name,
                    n + 1,
                    ["SSURF", "CAVESURF"][m]
                );
            }
            zero_width += usize::from(strips.iter().all(|s| s.width == 0.0));
            surfaces += 1;
        }
    }
    assert_eq!(surfaces, 268 + 23 + 10 + 9 + 2);
    assert!(images > 80, "{images}");
    // A surface without strips (Nspan 0): AVL sets CAVESURF to 0, not 0/0.
    assert_eq!(zero_width, 1);
}

/// T267: the surface flags in AVL's numbering (component, wake, alpha-beta,
/// load), each strip's surface number and each printed vortex's flags,
/// exactly, on every file including the `flags` scenario files (`NOWAKE`,
/// `NOALBE`, `NOLOAD`, `COMPONENT`/`INDEX`, default components counting
/// the images before them).
#[test]
fn every_surface_flag_matches_avl() {
    let (_, runs) = runs();
    let (mut surfaces, mut vortices, mut custom) = (0, 0, 0);
    let mut off = [0usize; 3];
    for r in &runs {
        let dir = dir_of(&r.label);
        let src = std::fs::read_to_string(dir.join(&r.name))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        let got = avl_surfaces(&file);
        assert_eq!(got.len(), r.surfs.len(), "{}", r.name);
        for (n, (g, avl)) in got.iter().zip(&r.surfs).enumerate() {
            let what = format!("{} surface {}", r.name, n + 1);
            assert_eq!(g.image, avl.imags == -1, "{what}");
            let (comp, [wake, albe, load]) = r.flags[&(n + 1)];
            assert_eq!(
                (g.component, g.wake, g.albe, g.load),
                (comp, wake, albe, load),
                "{what}"
            );
            custom += usize::from(comp != i32::try_from(n + 1).unwrap());
            off[0] += usize::from(!wake);
            off[1] += usize::from(!albe);
            off[2] += usize::from(!load);
            for j in avl.jfrst..avl.jfrst + avl.nj {
                if let Some(&ls) = r.lssurf.get(&j) {
                    assert_eq!(ls, n + 1, "{what}: strip {j}");
                }
                let Some(&(ijfrst, nv, _)) = r.axes.get(&j) else {
                    continue;
                };
                for i in ijfrst..ijfrst + nv {
                    if let Some(&v) = r.vflags.get(&i) {
                        assert_eq!(v, (g.wake, g.albe, g.component), "{what}: vortex {i}");
                        vortices += 1;
                    }
                }
            }
            surfaces += 1;
        }
    }
    let printed: usize = runs.iter().map(|r| r.vflags.len()).sum();
    assert_eq!(vortices, printed);
    assert_eq!(surfaces, 312);
    // Components that are not the surface's own number (images, COMPONENT,
    // and surfaces after an image), and surfaces with each flag off.
    assert!(custom > 50, "{custom}");
    assert!(off.iter().all(|&k| k >= 2), "{off:?}");
}

/// Every surface's control data in AVL's order (images included), padded
/// with AVL's starting zeros for variables declared later.
fn all_controls(r: &FileRun) -> (Vec<Vec<StripControls>>, usize) {
    let dir = dir_of(&r.label);
    let src = std::fs::read_to_string(dir.join(&r.name))
        .unwrap()
        .replace("\r\n", "\n");
    let file = parse_avl_in(&src, &dir).unwrap();
    let numbers = control_slots(&file);
    let counts = control_counts(&file);
    let total = counts.last().copied().unwrap_or(0);
    let pad = |mut sc: Vec<StripControls>| {
        for c in &mut sc {
            c.controls.resize(total, StripControl::NONE);
            for d in &mut c.deflection {
                d.resize(total, 0.0);
            }
        }
        sc
    };
    let mut out = Vec::new();
    for (k, s) in file.surfaces.iter().enumerate() {
        let sc = surface_controls(s, &numbers[k], counts[k]).unwrap();
        if let Some(y) = s.y_duplicate {
            let img = image_controls(&sc, y);
            out.push(pad(sc));
            out.push(pad(img));
        } else {
            out.push(pad(sc));
        }
    }
    (out, total)
}

/// T264: the control derivatives ENC_D and ENV_D of every printed vortex
/// and control variable (images included): bit for bit on Linux, 1e-12
/// elsewhere; zero exactly where AVL's are.
#[test]
fn every_normal_derivative_matches_avl() {
    let (_, runs) = runs();
    let (mut nonzero, mut zero, mut images) = (0, 0, 0);
    for r in &runs {
        let (data, n_designs) = all_data(r);
        let (controls, total) = all_controls(r);
        assert_eq!(controls.len(), data.len(), "{}", r.name);
        let zeros = vec![0.0; n_designs];
        for ((avl, surf), sc) in r.surfs.iter().zip(&data).zip(&controls) {
            for (k, ((strip, vs, sl), c)) in surf.iter().zip(sc).enumerate() {
                let j = avl.jfrst + k;
                let Some(&(ijfrst, _, _)) = r.axes.get(&j) else {
                    continue;
                };
                let axes = strip_axes(vs, SAXFR);
                let normals = vortex_normals(strip.ainc, &zeros, &axes, vs, sl);
                let got = normal_derivatives(&normals, c);
                for (iv, per) in got.iter().enumerate() {
                    let i = ijfrst + iv;
                    if !r.normals.contains_key(&i) {
                        continue;
                    }
                    assert_eq!(per.len(), total);
                    for (n, [enc_d, env_d]) in per.iter().enumerate() {
                        let g = [enc_d.x, enc_d.y, enc_d.z, env_d.x, env_d.y, env_d.z];
                        match r.derivs.get(&(i, n + 1)) {
                            Some(w) => {
                                for (m, (x, y)) in g.iter().zip(w).enumerate() {
                                    assert!(
                                        same(*x, *y, 1e-12),
                                        "{} strip {j} vortex {} control {} {} {x:e} vs AVL {y:e}",
                                        r.name,
                                        iv + 1,
                                        n + 1,
                                        [
                                            "ENC_Dx", "ENC_Dy", "ENC_Dz", "ENV_Dx", "ENV_Dy",
                                            "ENV_Dz"
                                        ][m]
                                    );
                                }
                                nonzero += 1;
                                images += usize::from(avl.imags == -1);
                            }
                            None => {
                                assert!(
                                    g.iter().all(|x| *x == 0.0),
                                    "{} vortex {i}: {g:?}",
                                    r.name
                                );
                                zero += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    let printed: usize = runs.iter().map(|r| r.derivs.len()).sum();
    assert_eq!(nonzero, printed);
    assert!(nonzero > 1000, "{nonzero}");
    assert!(images > 300, "{images}");
    assert!(zero > 5000, "{zero}");
}

/// Every surface's strip incidence sensitivities `AINC_G` in AVL's order
/// (images copy theirs), padded with AVL's starting zeros for variables
/// declared after the surface.
fn all_ainc_g(r: &FileRun) -> (Vec<Vec<Vec<f64>>>, usize) {
    let dir = dir_of(&r.label);
    let src = std::fs::read_to_string(dir.join(&r.name))
        .unwrap()
        .replace("\r\n", "\n");
    let file = parse_avl_in(&src, &dir).unwrap();
    let numbers = design_slots(&file);
    let counts = design_counts(&file);
    let total = counts.last().copied().unwrap_or(0);
    assert_eq!(total, file.design_names().len(), "{}", r.name);
    let mut out = Vec::new();
    for (k, s) in file.surfaces.iter().enumerate() {
        let mut g = surface_design_gradients(s, &numbers[k], counts[k]).unwrap();
        for x in &mut g {
            assert_eq!(x.len(), counts[k]);
            x.resize(total, 0.0);
        }
        if s.y_duplicate.is_some() {
            out.push(g.clone());
        }
        out.push(g);
    }
    (out, total)
}

/// T263: each printed strip's `AINC_G` and each printed vortex's design
/// sensitivities `ENC_G`, `ENV_G` (images included), on every file with
/// design variables (the `designs` scenario files: both ends, one end,
/// repeated lines, prefix names, images, weights, scaled chords, variables
/// declared after a surface): bit for bit on Linux, 1e-12 elsewhere; zero
/// exactly where AVL's are.
#[test]
fn every_design_sensitivity_matches_avl() {
    let (_, runs) = runs();
    let (mut strips, mut nonzero, mut zero, mut images, mut files) = (0, 0, 0, 0, 0);
    for r in &runs {
        let (data, n_designs) = all_data(r);
        let (gains, total) = all_ainc_g(r);
        assert_eq!(total, n_designs);
        if total == 0 {
            assert!(r.ainc_g.is_empty() && r.gderivs.is_empty(), "{}", r.name);
            continue;
        }
        files += 1;
        let zeros = vec![0.0; n_designs];
        for ((avl, surf), sg) in r.surfs.iter().zip(&data).zip(&gains) {
            assert_eq!(sg.len(), surf.len(), "{}", r.name);
            for (k, ((strip, vs, sl), g)) in surf.iter().zip(sg).enumerate() {
                let j = avl.jfrst + k;
                let Some(&(ijfrst, _, _)) = r.axes.get(&j) else {
                    continue;
                };
                let w = &r.ainc_g[&j];
                assert_eq!(w.len(), total, "{} strip {j}", r.name);
                for (n, (x, y)) in g.iter().zip(w).enumerate() {
                    assert!(
                        same(*x, *y, 1e-12),
                        "{} strip {j} AINC_G {} {x:e} vs AVL {y:e}",
                        r.name,
                        n + 1
                    );
                }
                strips += 1;
                let axes = strip_axes(vs, SAXFR);
                let got = design_derivatives(strip.ainc, &zeros, g, &axes, vs, sl);
                assert_eq!(got.len(), vs.len());
                for (iv, per) in got.iter().enumerate() {
                    let i = ijfrst + iv;
                    if !r.normals.contains_key(&i) {
                        continue;
                    }
                    assert_eq!(per.len(), total);
                    for (n, [enc_g, env_g]) in per.iter().enumerate() {
                        let gv = [enc_g.x, enc_g.y, enc_g.z, env_g.x, env_g.y, env_g.z];
                        match r.gderivs.get(&(i, n + 1)) {
                            Some(w) => {
                                for (m, (x, y)) in gv.iter().zip(w).enumerate() {
                                    assert!(
                                        same(*x, *y, 1e-12),
                                        "{} strip {j} vortex {} design {} {} {x:e} vs AVL {y:e}",
                                        r.name,
                                        iv + 1,
                                        n + 1,
                                        [
                                            "ENC_Gx", "ENC_Gy", "ENC_Gz", "ENV_Gx", "ENV_Gy",
                                            "ENV_Gz"
                                        ][m]
                                    );
                                }
                                nonzero += 1;
                                images += usize::from(avl.imags == -1);
                            }
                            None => {
                                assert!(
                                    gv.iter().all(|x| *x == 0.0),
                                    "{} vortex {i} design {}: {gv:?}",
                                    r.name,
                                    n + 1
                                );
                                zero += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    let printed: usize = runs.iter().map(|r| r.gderivs.len()).sum();
    assert_eq!(nonzero, printed);
    assert_eq!(strips, runs.iter().map(|r| r.ainc_g.len()).sum::<usize>());
    assert_eq!(files, 21);
    assert!(nonzero > 400, "{nonzero}");
    assert!(images > 50, "{images}");
    assert!(zero > 20, "{zero}");
}

/// The runs of probe `encalc_deldes` (T265): the files with design
/// variables, deflected by DELDES(n) = n + 2.
fn deldes_runs() -> (usize, Vec<FileRun>) {
    let text = probe_text("encalc_deldes").unwrap();
    let mut tried = 0;
    let mut out: Vec<FileRun> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let n = |k: usize| f[k].parse::<usize>().unwrap();
        let six = |from: usize| {
            let mut v = [0.0; 6];
            for (k, x) in f[from..from + 6].iter().enumerate() {
                v[k] = num(x);
            }
            v
        };
        match f.first() {
            Some(&"TRY") => tried += 1,
            Some(&"FILE") => {
                assert_eq!(f[2], "0", "{line}");
                let (label, name) = f[1].split_once('/').unwrap();
                out.push(FileRun {
                    label: label.to_string(),
                    name: name.to_string(),
                    ..Default::default()
                });
            }
            Some(&"SURF") => {
                let r = out.last_mut().unwrap();
                assert_eq!(n(1), r.surfs.len() + 1);
                r.surfs.push(Surf {
                    imags: f[2].parse().unwrap(),
                    jfrst: n(3),
                    nj: n(4),
                });
            }
            Some(&"A") => {
                assert_eq!(f.len(), 4, "{line}");
                let r = out.last_mut().unwrap();
                assert!(r.axes.insert(n(1), (n(2), n(3), [0.0; 8])).is_none());
            }
            Some(&"N") => {
                assert_eq!(f.len(), 8, "{line}");
                let r = out.last_mut().unwrap();
                assert!(r.normals.insert(n(1), six(2)).is_none(), "{line}");
            }
            Some(&"NG") => {
                assert_eq!(f.len(), 9, "{line}");
                let r = out.last_mut().unwrap();
                assert!(r.gderivs.insert((n(1), n(2)), six(3)).is_none());
            }
            _ => {}
        }
    }
    (tried, out)
}

/// T265: with design deflections DELDES(n) = n + 2, the normals ENC, ENV
/// and their design sensitivities ENC_G, ENV_G of every printed vortex of
/// the 16 files with design variables (images included): bit for bit on
/// Linux, 1e-12 elsewhere; ENC_G and ENV_G zero exactly where AVL's are.
/// The normals must differ from the undeflected ones of `encalc_input`
/// wherever a strip has a nonzero design term.
#[test]
fn every_deflected_design_normal_matches_avl() {
    let (tried, runs) = deldes_runs();
    assert_eq!((tried, runs.len()), (16, 16));
    let (_, plain) = runs_by_name();
    let (mut normals, mut nonzero, mut zero, mut moved, mut images) = (0, 0, 0, 0, 0);
    for r in &runs {
        let (data, n_designs) = all_data(r);
        let (gains, total) = all_ainc_g(r);
        assert_eq!(total, n_designs);
        assert!(total > 0, "{}", r.name);
        let deldes: Vec<f64> = (1..=total).map(|n| (n + 2) as f64).collect();
        let before = &plain[&(r.label.clone(), r.name.clone())];
        for ((avl, surf), sg) in r.surfs.iter().zip(&data).zip(&gains) {
            for (k, ((strip, vs, sl), g)) in surf.iter().zip(sg).enumerate() {
                let j = avl.jfrst + k;
                let Some(&(ijfrst, _, _)) = r.axes.get(&j) else {
                    continue;
                };
                let terms = design_terms(g, &deldes);
                let axes = strip_axes(vs, SAXFR);
                let nv = vortex_normals(strip.ainc, &terms, &axes, vs, sl);
                let dg = design_derivatives(strip.ainc, &terms, g, &axes, vs, sl);
                for (iv, (nrm, per)) in nv.iter().zip(&dg).enumerate() {
                    let i = ijfrst + iv;
                    let Some(w) = r.normals.get(&i) else {
                        continue;
                    };
                    let gv = [
                        nrm.enc.x, nrm.enc.y, nrm.enc.z, nrm.env.x, nrm.env.y, nrm.env.z,
                    ];
                    for (m, (x, y)) in gv.iter().zip(w).enumerate() {
                        assert!(
                            same(*x, *y, 1e-12),
                            "{} strip {j} vortex {} {} {x:e} vs AVL {y:e}",
                            r.name,
                            iv + 1,
                            ["ENCx", "ENCy", "ENCz", "ENVx", "ENVy", "ENVz"][m]
                        );
                    }
                    normals += 1;
                    images += usize::from(avl.imags == -1);
                    if terms.iter().any(|t| *t != 0.0) {
                        assert_ne!(Some(w), before.normals.get(&i), "{} vortex {i}", r.name);
                        moved += 1;
                    }
                    for (n, [enc_g, env_g]) in per.iter().enumerate() {
                        let gv = [enc_g.x, enc_g.y, enc_g.z, env_g.x, env_g.y, env_g.z];
                        match r.gderivs.get(&(i, n + 1)) {
                            Some(w) => {
                                for (m, (x, y)) in gv.iter().zip(w).enumerate() {
                                    assert!(
                                        same(*x, *y, 1e-12),
                                        "{} vortex {i} design {} component {m} {x:e} vs AVL {y:e}",
                                        r.name,
                                        n + 1
                                    );
                                }
                                nonzero += 1;
                            }
                            None => {
                                assert!(gv.iter().all(|x| *x == 0.0), "{} vortex {i}", r.name);
                                zero += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    let printed: usize = runs.iter().map(|r| r.normals.len()).sum();
    assert_eq!(normals, printed);
    let printed_g: usize = runs.iter().map(|r| r.gderivs.len()).sum();
    assert_eq!(nonzero, printed_g);
    assert!(moved > 300, "{moved}");
    assert!(images > 50, "{images}");
    assert!(zero > 20, "{zero}");
}

/// The runs of probe `encalc_input`, by (label, name).
fn runs_by_name() -> (usize, BTreeMap<(String, String), FileRun>) {
    let (tried, runs) = runs();
    let map = runs
        .into_iter()
        .map(|r| ((r.label.clone(), r.name.clone()), r))
        .collect();
    (tried, map)
}

mod props {
    use proptest::prelude::*;
    use volar_geom::Vec3;
    use volar_geom::normals::{design_derivatives, strip_axes, vortex_normals};
    use volar_geom::strips::{Strip, image_vortices, strip_vortices};

    fn v3() -> impl Strategy<Value = Vec3> {
        (-20.0f64..20.0, -20.0f64..20.0, -20.0f64..20.0).prop_map(|(x, y, z)| Vec3::new(x, y, z))
    }

    proptest! {
        /// ENC_G is the derivative of ENC with the design angle: a finite
        /// difference of `vortex_normals` with design term `ainc_g * h`
        /// agrees to O(h); so does ENV_G where the two camber slopes are
        /// equal (AVL's ENV_G uses ENC's stretch, exact only then).
        #[test]
        fn design_derivative_is_the_normal_slope(
            le1 in v3(), le2 in v3(), c in 0.1f64..5.0, n in 1i32..8,
            ainc in -0.5f64..0.5, slope in -0.3f64..0.3, g in -2.0f64..2.0,
        ) {
            prop_assume!(((le2.y - le1.y).powi(2) + (le2.z - le1.z).powi(2)).sqrt() > 1e-1);
            let le = (le1 + le2) * 0.5;
            let s = Strip {
                le1, le2, le, chord1: c, chord2: c, chord: c,
                width: 1.0, tan_le: 0.0, tan_te: 0.0, ainc1: 0.0, ainc2: 0.0,
                ainc: 0.0, section: 0, frac: 0.5,
            };
            let v = strip_vortices(&s, n, 1.0, 1.0);
            let a = strip_axes(&v, 0.25);
            let sl = vec![[slope, slope]; v.len()];
            let d = design_derivatives(ainc, &[0.0], &[g], &a, &v, &sl);
            let h = 1e-6;
            let p = vortex_normals(ainc, &[g * h], &a, &v, &sl);
            let m = vortex_normals(ainc, &[-g * h], &a, &v, &sl);
            for k in 0..v.len() {
                let fd = (p[k].enc - m[k].enc) * (0.5 / h);
                let fv = (p[k].env - m[k].env) * (0.5 / h);
                prop_assert!((fd - d[k][0][0]).length() <= 1e-6 * (1.0 + g.abs()));
                prop_assert!((fv - d[k][0][1]).length() <= 1e-6 * (1.0 + g.abs()));
            }
        }

        /// ESS and (0, ENSY, ENSZ) are unit vectors and perpendicular; the
        /// reference point lies on the bound-leg middles' line; a mirror
        /// image's axis is the mirrored axis run the other way (x and z
        /// change sign, y stays).
        #[test]
        fn axes_are_orthonormal_and_mirror(
            le1 in v3(), le2 in v3(), c1 in 0.1f64..5.0, c2 in 0.1f64..5.0,
            n in 1i32..20, saxfr in 0.0f64..1.0, ydup in -5.0f64..5.0,
        ) {
            prop_assume!(((le2.y - le1.y).powi(2) + (le2.z - le1.z).powi(2)).sqrt() > 1e-3);
            let le = (le1 + le2) * 0.5;
            let s = Strip {
                le1, le2, le, chord1: c1, chord2: c2, chord: 0.5 * (c1 + c2),
                width: 1.0, tan_le: 0.0, tan_te: 0.0, ainc1: 0.0, ainc2: 0.0,
                ainc: 0.0, section: 0, frac: 0.5,
            };
            let v = strip_vortices(&s, n, 1.0, 1.0);
            let a = strip_axes(&v, saxfr);
            prop_assert!((a.ess.length() - 1.0).abs() <= 1e-14);
            prop_assert!((a.ensy.hypot(a.ensz) - 1.0).abs() <= 1e-14);
            prop_assert!((a.ess.y * a.ensy + a.ess.z * a.ensz).abs() <= 1e-14);
            prop_assert!((a.sref.y - le.y).abs() <= 1e-12 * (1.0 + le.y.abs()));
            let img = image_vortices(&[v], ydup);
            let b = strip_axes(&img[0], saxfr);
            let tol = 1e-12;
            prop_assert!((b.ess.x + a.ess.x).abs() <= tol);
            prop_assert!((b.ess.y - a.ess.y).abs() <= tol);
            prop_assert!((b.ess.z + a.ess.z).abs() <= tol);
            prop_assert!((b.sref.y - (2.0 * ydup - a.sref.y)).abs() <= 1e-12 * (1.0 + a.sref.y.abs() + ydup.abs()));
        }
    }
}

/// T315: `Mesh::from_avl` carries every strip's `AINC_G` and every vortex's
/// `ENC_G`, `ENV_G` as AVL's ENCALC leaves them (the probe's rows, images
/// and variables declared after a surface included), on every file of
/// probe `encalc_input` with design variables: bit for bit on Linux, 1e-12
/// elsewhere; zero exactly where AVL prints none; files without designs
/// get empty lists.
#[test]
fn the_mesh_carries_avls_design_sensitivities() {
    let (_, runs) = runs();
    let (mut strips, mut nonzero, mut files) = (0, 0, 0);
    for r in &runs {
        let dir = dir_of(&r.label);
        let bytes = std::fs::read(dir.join(&r.name)).unwrap();
        let latin1 = volar_io::text::decode(&bytes).latin1;
        let file = volar_geom::input::load_avl_bytes(&bytes, &dir)
            .unwrap_or_else(|e| panic!("{}: {e}", r.name));
        let mesh = volar_geom::mesh::Mesh::from_avl(&file, &dir, latin1)
            .unwrap_or_else(|e| panic!("{}: {e}", r.name));
        let total = mesh.n_designs;
        assert_eq!(total, file.design_names().len(), "{}", r.name);
        if total == 0 {
            assert!(r.ainc_g.is_empty() && r.gderivs.is_empty(), "{}", r.name);
            assert!(mesh.strips.iter().all(|s| s.incidence_g.is_empty()));
            assert!(
                mesh.vortices
                    .iter()
                    .all(|v| v.normal_control_g.is_empty() && v.normal_vortex_g.is_empty())
            );
            continue;
        }
        files += 1;
        for (&j, w) in &r.ainc_g {
            let g = &mesh.strips[j - 1].incidence_g;
            assert_eq!(g.len(), w.len(), "{} strip {j}", r.name);
            for (n, (x, y)) in g.iter().zip(w).enumerate() {
                assert!(
                    same(*x, *y, 1e-12),
                    "{} strip {j} AINC_G {} {x:e} vs AVL {y:e}",
                    r.name,
                    n + 1
                );
            }
            strips += 1;
        }
        for &i in r.normals.keys() {
            let v = &mesh.vortices[i - 1];
            assert_eq!(v.normal_control_g.len(), total);
            assert_eq!(v.normal_vortex_g.len(), total);
            for n in 0..total {
                let (c, w) = (v.normal_control_g[n], v.normal_vortex_g[n]);
                let gv = [c.x, c.y, c.z, w.x, w.y, w.z];
                match r.gderivs.get(&(i, n + 1)) {
                    Some(want) => {
                        for (m, (x, y)) in gv.iter().zip(want).enumerate() {
                            assert!(
                                same(*x, *y, 1e-12),
                                "{} vortex {i} design {} component {m}: {x:e} vs AVL {y:e}",
                                r.name,
                                n + 1
                            );
                        }
                        nonzero += 1;
                    }
                    None => assert!(
                        gv.iter().all(|x| *x == 0.0),
                        "{} vortex {i} design {}: {gv:?}",
                        r.name,
                        n + 1
                    ),
                }
            }
        }
    }
    assert_eq!(files, 21);
    assert_eq!(strips, runs.iter().map(|r| r.ainc_g.len()).sum::<usize>());
    assert_eq!(nonzero, runs.iter().map(|r| r.gderivs.len()).sum::<usize>());
}

/// T309: `Mesh::set_design_deflections` on a built mesh. With
/// DELDES(n) = n + 2 it gives the `encalc_deldes` probe's ENC, ENV, ENC_G
/// and ENV_G on every printed vortex of its 16 files (bit for bit on
/// Linux, 1e-12 elsewhere; ENC_G and ENV_G zero exactly where AVL's are);
/// with zero deflections it gives `Mesh::from_avl`'s normals, control
/// derivatives and design sensitivities bit for bit, and setting the
/// deflections back to zero restores them.
#[test]
fn mesh_design_deflections_match_avl() {
    let (tried, runs) = deldes_runs();
    assert_eq!((tried, runs.len()), (16, 16));
    let bits = |m: &volar_geom::mesh::Mesh| -> Vec<u64> {
        let mut out = Vec::new();
        for v in &m.vortices {
            let vecs = [v.normal_control, v.normal_vortex]
                .into_iter()
                .chain(v.normal_control_d.iter().copied())
                .chain(v.normal_vortex_d.iter().copied())
                .chain(v.normal_control_g.iter().copied())
                .chain(v.normal_vortex_g.iter().copied());
            for x in vecs {
                out.extend([x.x.to_bits(), x.y.to_bits(), x.z.to_bits()]);
            }
        }
        out
    };
    let (mut normals, mut nonzero, mut zero) = (0, 0, 0);
    for r in &runs {
        let dir = dir_of(&r.label);
        let bytes = std::fs::read(dir.join(&r.name)).unwrap();
        let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
        let built = volar_geom::mesh::Mesh::from_avl(&file, &dir, false).unwrap();
        let mut m = built.clone();
        m.set_design_deflections(&vec![0.0; m.n_designs]);
        assert_eq!(bits(&m), bits(&built), "{}: zero deflections", r.name);
        let deldes: Vec<f64> = (1..=m.n_designs).map(|n| (n + 2) as f64).collect();
        assert!(!deldes.is_empty(), "{}", r.name);
        m.set_design_deflections(&deldes);
        assert_ne!(bits(&m), bits(&built), "{}", r.name);
        for (&i, w) in &r.normals {
            let v = &m.vortices[i - 1];
            let got = [
                v.normal_control.x,
                v.normal_control.y,
                v.normal_control.z,
                v.normal_vortex.x,
                v.normal_vortex.y,
                v.normal_vortex.z,
            ];
            for (k, (x, y)) in got.iter().zip(w).enumerate() {
                assert!(
                    same(*x, *y, 1e-12),
                    "{} vortex {i} normal {k}: {x:e} vs AVL {y:e}",
                    r.name
                );
            }
            normals += 1;
            for n in 0..m.n_designs {
                let (c, e) = (v.normal_control_g[n], v.normal_vortex_g[n]);
                let got = [c.x, c.y, c.z, e.x, e.y, e.z];
                match r.gderivs.get(&(i, n + 1)) {
                    Some(w) => {
                        for (k, (x, y)) in got.iter().zip(w).enumerate() {
                            assert!(
                                same(*x, *y, 1e-12),
                                "{} vortex {i} design {} component {k}: {x:e} vs AVL {y:e}",
                                r.name,
                                n + 1
                            );
                        }
                        nonzero += 1;
                    }
                    None => {
                        assert!(got.iter().all(|x| *x == 0.0), "{} vortex {i}", r.name);
                        zero += 1;
                    }
                }
            }
        }
        m.set_design_deflections(&vec![0.0; m.n_designs]);
        assert_eq!(bits(&m), bits(&built), "{}: back to zero", r.name);
    }
    assert_eq!(normals, runs.iter().map(|r| r.normals.len()).sum::<usize>());
    assert_eq!(nonzero, runs.iter().map(|r| r.gderivs.len()).sum::<usize>());
    assert!(zero > 20, "{zero}");
}
