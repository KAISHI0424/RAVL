//! T036: the section type keeps the airfoil's full shape, thickness and
//! outline, not just the camber line. `SectionShape` (T203) holds AVL's
//! slope, thickness and upper/lower outline at every station; this checks,
//! on every section of every AVL sample file, that the outline really is
//! the shape: the two surfaces lie one thickness apart, straight above and
//! below the camber line for `AFILE`/`AIRFOIL` and across it (normal to
//! the camber line) for `NACA`, and that the shapes carry real thickness.

use volar_geom::section::{SectionKind, SectionShape, section_shape};
use volar_io::avl::parse_avl_in;
use volar_testdata::workspace_root;

/// Every section shape of every sample `.avl` file, labelled with its file
/// and line, and the files or sections it could not take (labelled).
fn sample_shapes() -> (Vec<(String, SectionShape)>, Vec<String>) {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    let (mut out, mut skipped) = (Vec::new(), Vec::new());
    for name in names {
        let bytes = std::fs::read(dir.join(&name)).unwrap();
        let src = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let Ok(file) = parse_avl_in(&src, &dir) else {
            skipped.push(name);
            continue;
        };
        for s in &file.surfaces {
            for sec in &s.sections {
                let label = format!("{name} line {}", sec.line);
                match section_shape(sec, &dir) {
                    Ok(shape) => out.push((label, shape)),
                    Err(_) => skipped.push(label),
                }
            }
        }
    }
    (out, skipped)
}

#[test]
fn every_sample_section_keeps_its_outline_one_thickness_apart() {
    let (shapes, skipped) = sample_shapes();
    assert_eq!(skipped, SKIPPED);
    let mut kinds = [0usize; 3];
    let mut thick = 0;
    for (label, s) in &shapes {
        let n = s.stations();
        for field in [
            &s.slope,
            &s.thickness,
            &s.x_lower,
            &s.z_lower,
            &s.x_upper,
            &s.z_upper,
        ] {
            assert_eq!(field.len(), n, "{label}");
        }
        // Stations run from the leading to the trailing edge.
        assert_eq!((s.x[0], s.x[n - 1]), (0.0, 1.0), "{label}");
        assert!(s.x.windows(2).all(|w| w[0] < w[1]), "{label}");
        for i in 0..n {
            let dx = s.x_upper[i] - s.x_lower[i];
            let dz = s.z_upper[i] - s.z_lower[i];
            let t = s.thickness[i];
            match s.kind {
                SectionKind::Flat => {
                    assert_eq!([t, dx, dz], [0.0; 3], "{label} station {i}");
                }
                SectionKind::Airfoil => {
                    assert_eq!(dx, 0.0, "{label} station {i}");
                    assert!((dz - t).abs() <= 1e-15, "{label} station {i}: {dz} vs {t}");
                }
                SectionKind::Naca => {
                    let gap = (dx * dx + dz * dz).sqrt();
                    assert!((gap - t.abs()).abs() <= 1e-15, "{label} station {i}");
                    // Upper above lower, across the camber line.
                    assert!(dz >= 0.0, "{label} station {i}");
                }
            }
        }
        kinds[s.kind as usize] += 1;
        if s.thickness.iter().any(|&t| t > 0.01) {
            thick += 1;
        }
    }
    // Pin what the samples hold, so a lost section or kind shows up.
    assert_eq!(shapes.len(), EXPECTED.0, "sections");
    assert_eq!(kinds, EXPECTED.1, "flat, NACA, airfoil sections");
    assert_eq!(thick, EXPECTED.2, "sections thicker than 1 % chord");
}

/// Sample files VOLAR refuses (as AVL does) or sections it can't shape.
const SKIPPED: [&str; 0] = [];

/// (sections, [flat, NACA, airfoil], sections thicker than 1 % chord).
const EXPECTED: (usize, [usize; 3], usize) = (520, [269, 71, 180], 178);
