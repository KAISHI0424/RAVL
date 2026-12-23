//! T603: the closed mesh of one wing surface from its `.avl` sections. A
//! rectangular NACA 0012 wing's volume is its section area times its span
//! (exactly the polygon's, which is the trapezoid rule on the thickness,
//! 0.268 % under the analytic NACA area); every sample surface whose sections all
//! have thickness meshes closed and outward, and the others are refused
//! with the section's line and reason.

use std::collections::HashMap;

use volar_geom::loft::{IndexedMesh, WingMeshError, wing_mesh};
use volar_geom::naca::naca4;
use volar_geom::outline::{OutlineError, closed_outline};
use volar_io::avl::parse_avl_in;
use volar_testdata::workspace_root;

fn check_closed(m: &IndexedMesh) -> Result<(), String> {
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    for &[a, b, c] in &m.triangles {
        if a == b || b == c || a == c {
            return Err("degenerate triangle".into());
        }
        for e in [(a, b), (b, c), (c, a)] {
            *edges.entry(e).or_insert(0) += 1;
        }
    }
    for (&(p, q), &n) in &edges {
        if n != 1 || edges.get(&(q, p)) != Some(&1) {
            return Err(format!("edge {p}->{q}"));
        }
    }
    let (v, e, f) = (m.vertices.len(), edges.len() / 2, m.triangles.len());
    if v + f != e + 2 {
        return Err(format!("V {v} E {e} F {f}"));
    }
    Ok(())
}

fn wing(sections: &str, extra: &str) -> String {
    format!(
        "Test wing\n0.0\n0 0 0.0\n10.0 2.0 5.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 10 1.0\n{extra}{sections}"
    )
}

const RECT: &str =
    "SECTION\n0.0 0.0 0.0 2.0 0.0\nNACA\n0012\nSECTION\n0.0 5.0 0.0 2.0 0.0\nNACA\n0012\n";

#[test]
fn rectangular_naca_0012_wing_volume() {
    let file = parse_avl_in(&wing(RECT, ""), std::path::Path::new(".")).unwrap();
    let m = wing_mesh(&file.surfaces[0], std::path::Path::new(".")).unwrap();
    check_closed(&m).unwrap();
    let (c, b) = (2.0, 5.0);
    let section = closed_outline(&naca4(12, [0.0, 1.0]).into())
        .unwrap()
        .signed_area();
    assert!((m.volume() - section * c * c * b).abs() <= 1e-12 * m.volume());
    // The published thickness integrates to
    // 10 t (0.2969 (2/3) - 0.1260/2 - 0.3516/3 + 0.2843/4 - 0.1015/5) c^2.
    let t = 0.12;
    let analytic =
        10.0 * t * (0.2969 * 2.0 / 3.0 - 0.1260 / 2.0 - 0.3516 / 3.0 + 0.2843 / 4.0 - 0.1015 / 5.0);
    // 50 equally spaced stations: the section is the trapezoid rule on the
    // thickness (vertical offsets, no camber), which falls short of the
    // integral by 0.268 % (the sqrt(x) nose).
    let yt = |x: f64| {
        5.0 * t
            * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
                - 0.1015 * x.powi(4))
    };
    let trapezoid: f64 = (0..49)
        .map(|i| {
            let (x0, x1) = (f64::from(i) / 49.0, f64::from(i + 1) / 49.0);
            (x1 - x0) * (yt(x0) + yt(x1))
        })
        .sum();
    assert!(
        (section - trapezoid).abs() <= 1e-15,
        "{section} vs {trapezoid}"
    );
    let rel = (analytic - section) / analytic;
    assert!((rel - 2.681_257_8e-3).abs() <= 1e-10, "{rel:e}");
    assert!((m.volume() - analytic * c * c * b).abs() <= 2.7e-3 * analytic * c * c * b);
}

#[test]
fn scale_translate_and_angle_move_the_mesh() {
    let base = parse_avl_in(&wing(RECT, ""), std::path::Path::new(".")).unwrap();
    let moved = parse_avl_in(
        &wing(
            RECT,
            "SCALE\n2.0 1.0 1.0\nTRANSLATE\n1.0 2.0 3.0\nANGLE\n10.0\n",
        ),
        std::path::Path::new("."),
    )
    .unwrap();
    let m0 = wing_mesh(&base.surfaces[0], std::path::Path::new(".")).unwrap();
    let m1 = wing_mesh(&moved.surfaces[0], std::path::Path::new(".")).unwrap();
    check_closed(&m1).unwrap();
    assert_eq!(m0.vertices.len(), m1.vertices.len());
    // x scale 2 scales the chord (both x and z of the section) by 2: the
    // volume grows 4 times; the incidence turn and the offset keep it.
    assert!((m1.volume() - 4.0 * m0.volume()).abs() <= 1e-12 * m1.volume());
    // The leading edge of the first section moves to the translation.
    let le = m1.vertices[0];
    assert!((le - volar_geom::Vec3::new(1.0, 2.0, 3.0)).length() <= 1e-15);
}

#[test]
fn a_flat_section_is_refused_with_its_line() {
    let src = "SECTION\n0.0 0.0 0.0 2.0 0.0\nNACA\n0012\nSECTION\n0.0 5.0 0.0 2.0 0.0\n";
    let file = parse_avl_in(&wing(src, ""), std::path::Path::new(".")).unwrap();
    let e = wing_mesh(&file.surfaces[0], std::path::Path::new(".")).unwrap_err();
    assert_eq!(
        e,
        WingMeshError::Outline {
            section: 1,
            line: 14,
            error: OutlineError::NoThickness
        }
    );
    assert_eq!(
        e.to_string(),
        "section at line 14: section has no thickness"
    );
}

#[test]
fn every_sample_surface() {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let (mut meshed, mut flat, mut other) = (Vec::new(), 0, Vec::new());
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let src = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        for s in &file.surfaces {
            let label = format!("{name} {}", s.name);
            match wing_mesh(s, &dir) {
                Ok(m) => {
                    check_closed(&m)
                        .map_err(|e| format!("{label}: {e}"))
                        .unwrap();
                    assert!(m.volume() > 0.0, "{label}");
                    meshed.push(label);
                }
                Err(WingMeshError::Outline {
                    error: OutlineError::NoThickness,
                    ..
                }) => flat += 1,
                Err(e) => other.push(format!("{label}: {e}")),
            }
        }
    }
    assert_eq!(other, Vec::<String>::new());
    assert_eq!((meshed.len(), flat), EXPECTED, "{meshed:?}");
}

/// (surfaces meshed closed, surfaces with a flat section): the 29 wings
/// and tails of the samples that give every section an airfoil.
const EXPECTED: (usize, usize) = (29, 92);
