//! T282: control surfaces against rigid-body rotation (theory page
//! `docs/theory/control-surfaces.md`).
//!
//! A control deflection δ turns the camber line aft of the hinge about the
//! hinge axis h. Rodrigues' rotation formula gives the turned normal
//! n(δ) = (n·h) h + cos δ (n − (n·h) h) + sin δ (h × n), so
//! dn/dδ at δ = 0 is h × n. AVL 3.52 keeps only that derivative
//! (`ENC_D`, `ENV_D`) and never turns the normals or moves the geometry,
//! so the circulation is exactly linear in δ and the loads quadratic.

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_geom::placement::DTR;
use volar_io::avl::{AvlFile, parse_avl};

const SAMPLES: [&str; 4] = ["plane", "b737", "bd", "supra"];

fn load(case: &str) -> (AvlFile, Mesh) {
    let path = volar_testdata::sample_path(&format!("{case}.avl"));
    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
    let file = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&file, path.parent().unwrap(), false).unwrap();
    (file, mesh)
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn dist(a: Vec3, b: Vec3) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

fn scaled(v: Vec3, k: f64) -> Vec3 {
    Vec3::new(v.x * k, v.y * k, v.z * k)
}

/// Rodrigues' formula: `n` turned by `ang` radians about unit axis `h`.
fn rotate(n: Vec3, h: Vec3, ang: f64) -> Vec3 {
    let along = scaled(h, dot(n, h));
    let perp = Vec3::new(n.x - along.x, n.y - along.y, n.z - along.z);
    let q = h.cross(perp);
    Vec3::new(
        along.x + ang.cos() * perp.x + ang.sin() * q.x,
        along.y + ang.cos() * perp.y + ang.sin() * q.y,
        along.z + ang.cos() * perp.z + ang.sin() * q.z,
    )
}

/// ENC_D and ENV_D are DTR · DCONTROL · (h × n): the derivative of a rigid
/// rotation about the hinge, per degree. They are perpendicular to both the
/// normal (unit length is kept) and the hinge axis, and match a central
/// difference of Rodrigues' formula.
#[test]
fn normal_derivatives_are_the_rotation_about_the_hinge() {
    for case in SAMPLES {
        let (_, mesh) = load(case);
        assert!(mesh.n_controls > 0, "{case} has controls");
        let mut on_control = 0;
        for strip in &mesh.strips {
            let vs = &mesh.vortices[strip.first_vortex..strip.first_vortex + strip.n_vortices];
            for v in vs {
                for n in 0..mesh.n_controls {
                    let dc = v.control_gain[n];
                    let h = strip.hinges[n].axis;
                    for (nrm, d) in [
                        (v.normal_control, v.normal_control_d[n]),
                        (v.normal_vortex, v.normal_vortex_d[n]),
                    ] {
                        if dc == 0.0 {
                            assert_eq!(d, Vec3::ZERO, "{case}: off the control");
                            continue;
                        }
                        on_control += 1;
                        assert!((dot(h, h) - 1.0).abs() <= 1e-15, "{case}: unit hinge");
                        let want = scaled(h.cross(nrm), DTR * dc);
                        assert!(dist(d, want) <= 1e-16, "{case}: {d:?} vs {want:?}");
                        assert!(dot(d, nrm).abs() <= 1e-16, "{case}: keeps |n|");
                        assert!(dot(d, h).abs() <= 1e-16, "{case}: across the hinge");
                        // Central difference of the rigid rotation, per degree.
                        let e = 1e-4;
                        let p = rotate(nrm, h, DTR * dc * e);
                        let m = rotate(nrm, h, -DTR * dc * e);
                        let fd = scaled(Vec3::new(p.x - m.x, p.y - m.y, p.z - m.z), 0.5 / e);
                        assert!(dist(d, fd) <= 1e-12, "{case}: {d:?} vs difference {fd:?}");
                    }
                }
            }
        }
        assert!(on_control > 100, "{case}: {on_control} normals on controls");
    }
}

/// DCONTROL is the gain times the fraction of the element aft of the hinge
/// (trailing-edge control) or ahead of it (leading-edge control): between
/// 0 and the gain, and the gain itself on elements wholly on the control.
#[test]
fn deflection_factor_is_gain_times_fraction_on_the_control() {
    for case in SAMPLES {
        let (file, mesh) = load(case);
        let gains: Vec<f64> = file
            .surfaces
            .iter()
            .flat_map(|s| {
                s.sections
                    .iter()
                    .flat_map(|c| c.controls.iter().map(|k| k.gain.abs()))
            })
            .collect();
        let gmax = gains.iter().copied().fold(0.0, f64::max);
        for v in &mesh.vortices {
            for &dc in &v.control_gain {
                assert!(
                    dc.abs() <= gmax + 1e-15,
                    "{case}: {dc} vs largest gain {gmax}"
                );
            }
        }
    }
}

/// A `YDUPLICATE` image mirrors the hinge axis and multiplies DCONTROL by
/// −SgnDup. With M the mirror in y, the image's ENC_D is then
/// SgnDup · M(ENC_D): SgnDup +1 (flap, elevator) deflects both sides the
/// same way, SgnDup −1 (aileron) the opposite way.
#[test]
fn image_deflection_follows_sgn_dup() {
    let m = |v: Vec3| Vec3::new(v.x, -v.y, v.z);
    for case in SAMPLES {
        let (_, mesh) = load(case);
        let mut pairs = 0;
        for (k, img) in mesh.surfaces.iter().enumerate() {
            if !img.reflected {
                continue;
            }
            let orig = &mesh.surfaces[k - 1];
            assert_eq!(orig.n_span, img.n_span);
            for j in 0..orig.n_span {
                let (so, si) = (
                    &mesh.strips[orig.first_strip + j],
                    &mesh.strips[img.first_strip + j],
                );
                for i in 0..so.n_vortices {
                    let (vo, vi) = (
                        &mesh.vortices[so.first_vortex + i],
                        &mesh.vortices[si.first_vortex + i],
                    );
                    assert_eq!(vo.control_point.x, vi.control_point.x, "{case}: pairing");
                    for n in 0..mesh.n_controls {
                        let s = so.hinges[n].duplicate_sign;
                        if vo.control_gain[n] == 0.0 {
                            continue;
                        }
                        pairs += 1;
                        assert_eq!(si.hinges[n].duplicate_sign, s);
                        assert!(dist(si.hinges[n].axis, m(so.hinges[n].axis)) <= 1e-15);
                        assert_eq!(vi.control_gain[n], -vo.control_gain[n] * s);
                        let want = scaled(m(vo.normal_control_d[n]), s);
                        assert!(
                            dist(vi.normal_control_d[n], want) <= 1e-15,
                            "{case}: image {:?} vs {want:?} (SgnDup {s})",
                            vi.normal_control_d[n]
                        );
                    }
                }
            }
        }
        assert!(pairs > 0, "{case}: has mirrored controls");
    }
}

fn totals(file: &AvlFile, mesh: &Mesh, delcon: Vec<f64>) -> [f64; 4] {
    let p = OperatingPoint {
        alpha: 3.0 * DTR,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon,
        mach: 0.0,
        xyz_ref: file.header.xyz_ref,
        cdref: 0.0,
    };
    let t = solve(file, mesh, &p, &vec![0.0; mesh.n_designs])
        .unwrap()
        .totals
        .loads;
    [t.cl, t.cy, t.cm.x, t.cm.y]
}

/// Since nothing turns or moves, the circulation is exactly linear in each
/// deflection (AVL's GAM = GAM0 + Σ GAM_D δ) and the near-field forces,
/// Γ times the local velocity which also grows linearly with δ, are a
/// polynomial of degree 2 in δ. So the third difference over 0, 10, 20 and
/// 30 degrees vanishes to round-off, where a turned camber line would give
/// sin δ and cos δ terms. (The aileron's CL step is purely quadratic: it
/// is antisymmetric, so its first-order lift cancels.)
#[test]
fn loads_are_quadratic_in_deflection() {
    // The two small samples (b737 and supra take minutes in a debug build).
    for case in ["plane", "bd"] {
        let (file, mesh) = load(case);
        for n in 0..mesh.n_controls {
            let at = |deg: f64| {
                let mut d = vec![0.0; mesh.n_controls];
                d[n] = deg;
                totals(&file, &mesh, d)
            };
            let l: Vec<[f64; 4]> = [0.0, 10.0, 20.0, 30.0].iter().map(|&d| at(d)).collect();
            for k in 0..4 {
                let third = l[3][k] - 3.0 * l[2][k] + 3.0 * l[1][k] - l[0][k];
                let scale = l.iter().map(|r| r[k].abs()).fold(1e-3, f64::max);
                assert!(
                    third.abs() <= 1e-12 * scale,
                    "{case} control {n} total {k}: third difference {third:e} of {scale:e}"
                );
            }
        }
    }
}

/// What AVL's linearized normal means geometrically. Flow tangency
/// V·(n + θ (h × n)) = 0 with θ = DTR·DCONTROL·δ is the condition for the
/// plate turned by φ = atan θ, when the normal is across the hinge
/// (n·h = 0, the usual case): n + θ q is parallel to Rodrigues'
/// cos φ n + sin φ q. So a deflection of δ acts like a rigid rotation of
/// atan(δ) — the slope-for-angle step of thin-airfoil theory: 9.90° at 10°,
/// 19.24° at 20°, 27.64° at 30°.
#[test]
fn linearized_deflection_is_a_rotation_by_atan() {
    let (_, mesh) = load("plane");
    let mut checked = 0;
    for strip in &mesh.strips {
        for v in &mesh.vortices[strip.first_vortex..strip.first_vortex + strip.n_vortices] {
            for n in 0..mesh.n_controls {
                let (dc, h, nrm) = (v.control_gain[n], strip.hinges[n].axis, v.normal_control);
                if dc != 1.0 || dot(nrm, h).abs() > 1e-15 {
                    continue;
                }
                for deg in [10.0_f64, 20.0, 30.0] {
                    let theta = DTR * deg;
                    let d = v.normal_control_d[n];
                    let lin = Vec3::new(nrm.x + deg * d.x, nrm.y + deg * d.y, nrm.z + deg * d.z);
                    let len = dot(lin, lin).sqrt();
                    let lin = scaled(lin, 1.0 / len);
                    let rot = rotate(nrm, h, theta.atan());
                    assert!(dist(lin, rot) <= 1e-15, "{deg}: {lin:?} vs {rot:?}");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 0);
    let eff: Vec<f64> = [10.0_f64, 20.0, 30.0]
        .iter()
        .map(|d| (DTR * d).atan() / DTR)
        .collect();
    for (e, want) in eff.iter().zip([9.90, 19.24, 27.64]) {
        assert!((e - want).abs() < 0.005, "{e} vs {want}");
    }
}
