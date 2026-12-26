//! T1345: every strip's thickness ratio for Korn's critical Mach
//! (`volar_aero::compress::strip_thickness_ratios`).
//!
//! - A wing of NACA 0012, 0012 and 0018 sections (and its image): the
//!   inner panel's strips hold the 0012 shape's largest thickness (to an
//!   ulp: the blend of two equal values), the outer panel's the two sections blended with the strips'
//!   `CDCL` weights to 1e-15; the shapes' ratios are the NACA ones to
//!   their station sampling (0.12 and 0.18 within 2e-3), the image strips
//!   their originals' bit for bit.
//! - Flat sections (no airfoil) give 0 on every strip.
//! - test.avl (SD7037 from sd7037.dat beside it): one ratio per strip of
//!   its mesh, each the largest `TASEC` of its two sections' shapes; the
//!   wing's are the airfoil's 9.2 % within 0.3 %.

use volar_aero::compress::{section_thickness_ratio, strip_thickness_ratios};
use volar_aero::polar::strip_weights;
use volar_geom::mesh::Mesh;
use volar_geom::section::section_shape;
use volar_testdata::{runs_dir, workspace_root};

fn wing(sections: &str) -> volar_io::avl::AvlFile {
    let src = format!(
        "Wing test\n0.0\n0 0 0.0\n4.0 1.0 4.0\n0 0 0\n0.0\n\
         SURFACE\nWing\n4 1.0 8 1.0\nYDUPLICATE\n0.0\n{sections}"
    );
    volar_io::avl::parse_avl(&src).unwrap()
}

#[test]
fn naca_panels_blend_linearly() {
    let file = wing(
        "SECTION\n0 0 0 1 0\nNACA\n0012\n\
         SECTION\n0 1 0 1 0\nNACA\n0012\n\
         SECTION\n0 2 0 1 0\nNACA\n0018\n",
    );
    let dir = runs_dir();
    let secs = &file.surfaces[0].sections;
    let t: Vec<f64> = secs
        .iter()
        .map(|s| section_thickness_ratio(&section_shape(s, &dir).unwrap()))
        .collect();
    assert_eq!(t[0].to_bits(), t[1].to_bits());
    assert!((t[0] - 0.12).abs() < 2e-3, "{}", t[0]);
    assert!((t[2] - 0.18).abs() < 2e-3, "{}", t[2]);
    let got = strip_thickness_ratios(&file, &dir).unwrap();
    let weights = strip_weights(&file).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    assert_eq!(got.len(), mesh.strips.len());
    assert_eq!(got.len(), 16, "8 strips and their images");
    let (mut inner, mut outer) = (0, 0);
    for (j, (r, w)) in got.iter().zip(&weights).enumerate() {
        if w.section == 0 {
            // (1 - frac) t + frac t: t to an ulp.
            assert!((r - t[0]).abs() <= 1e-16, "strip {j}: {r}");
            inner += 1;
        } else {
            let want = (1.0 - w.frac) * t[1] + w.frac * t[2];
            assert!((r - want).abs() <= 1e-15, "strip {j}: {r} {want}");
            assert!(*r > t[1] && *r < t[2], "strip {j}");
            outer += 1;
        }
    }
    assert_eq!((inner, outer), (8, 8));
    for k in 0..8 {
        assert_eq!(got[k].to_bits(), got[k + 8].to_bits(), "image of {k}");
    }
}

#[test]
fn flat_sections_are_zero() {
    let file = wing("SECTION\n0 0 0 1 0\nSECTION\n0 2 0 1 0\n");
    let got = strip_thickness_ratios(&file, &runs_dir()).unwrap();
    assert_eq!(got.len(), 16);
    assert!(got.iter().all(|r| r.to_bits() == 0.0f64.to_bits()));
}

#[test]
fn test_avl_has_the_airfoils_ratio() {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join("test.avl")).unwrap();
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    let mesh = Mesh::from_avl(&file, &dir, false).unwrap();
    let got = strip_thickness_ratios(&file, &dir).unwrap();
    assert_eq!(got.len(), mesh.strips.len());
    let weights = strip_weights(&file).unwrap();
    let mut wing = 0;
    for (j, (r, w)) in got.iter().zip(&weights).enumerate() {
        let secs = &file.surfaces[w.surface].sections;
        let at = |k: usize| section_thickness_ratio(&section_shape(&secs[k], &dir).unwrap());
        let want = (1.0 - w.frac) * at(w.section) + w.frac * at(w.section + 1);
        assert_eq!(r.to_bits(), want.to_bits(), "strip {j}");
        if file.surfaces[w.surface].name.trim() == "Wing" {
            assert!((r - 0.092).abs() < 3e-3, "strip {j}: {r}");
            wing += 1;
        }
    }
    assert!(wing > 0);
}

/// T3107: an airfoil AVL stops or hangs on, in a file parsed without the
/// loader's checks, is refused in the loader's words with its place; every
/// other recorded shape scenario has its ratios.
#[test]
fn a_shape_avl_does_not_take() {
    let dir = workspace_root().join("tests/data/avl-quirks/shape-warn");
    let mut refused = Vec::new();
    let mut files = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "avl") {
            continue;
        }
        files += 1;
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        let parsed = volar_io::avl::parse_avl_in(&text, &dir).unwrap();
        let loaded = volar_geom::input::load_avl_bytes(&bytes, &dir);
        match strip_thickness_ratios(&parsed, &dir) {
            Ok(r) => {
                assert!(r.iter().all(|t| t.is_finite()), "{name}");
                // Refused for its body alone, or not at all.
                let body = |e: &volar_io::lexer::LexError| e.message.starts_with("body shape: ");
                assert!(loaded.as_ref().err().is_none_or(body), "{name}");
            }
            Err(e) => {
                let (place, words) = e.split_once(": ").unwrap();
                assert!(place.contains(" section "), "{name}: {place}");
                assert_eq!(words, loaded.unwrap_err().message, "{name}");
                refused.push(name);
            }
        }
    }
    refused.sort();
    let want = ["s09", "s10", "s19", "s20", "s21", "s24", "s25"];
    let short: Vec<&str> = refused.iter().map(|n| &n[..3]).collect();
    assert_eq!((files, short), (25, want.to_vec()));
}
