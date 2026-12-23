//! T310: the lattice views of an assembled mesh carry AVL's `VVOR`
//! arguments. Every vortex of every sample's horseshoe (`RV1`, `RV2`,
//! `LVCOMP`, `CHORDV`), control point (`RC`) and bound midpoint (`RV`)
//! equals the geometry dump `reference/outputs/<case>/geom.txt`: bit for bit
//! on Linux, within 1e-10 of the file's geometry size elsewhere. A mirrored
//! mesh gives the mirrored lattice (property test).

use proptest::prelude::*;
use volar_aero::{bound_points, control_points, horseshoes};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::{Mesh, VortexElement};
use volar_testdata::{outputs_dir, reference_geom, runs_dir};

fn mesh_of(case: &str) -> Mesh {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"))
}

fn same(case: &str, what: &str, got: Vec3, want: [f64; 3], tol: f64) {
    for (k, (g, w)) in [got.x, got.y, got.z].into_iter().zip(want).enumerate() {
        let ok = if volar_testdata::GLIBC_MATH {
            g.to_bits() == w.to_bits() || (g.is_nan() && w.is_nan())
        } else {
            (g - w).abs() <= tol
        };
        assert!(ok, "{case}: {what}[{}]: {g:e} vs {w:e}", k + 1);
    }
}

#[test]
fn every_samples_lattice_is_avls() {
    let (mut cases, mut vortices) = (0, 0);
    for entry in std::fs::read_dir(outputs_dir()).unwrap() {
        let dir = entry.unwrap().path();
        if !dir.join("geom.txt").is_file() {
            continue;
        }
        let case = dir.file_name().unwrap().to_string_lossy().into_owned();
        let d = reference_geom(&case).unwrap();
        let m = mesh_of(&case);
        let tol = 1e-10
            * d.strips
                .iter()
                .flat_map(|s| s.rle1.iter().chain(&s.rle2))
                .fold(1.0f64, |a, x| a.max(x.abs()));
        let (hs, cps, bps) = (horseshoes(&m), control_points(&m), bound_points(&m));
        assert_eq!(
            (hs.len(), cps.len(), bps.len()),
            (d.vortices.len(), d.vortices.len(), d.vortices.len()),
            "{case}"
        );
        for (i, (((h, c), b), w)) in hs.iter().zip(&cps).zip(&bps).zip(&d.vortices).enumerate() {
            let at = |s: &str| format!("vortex {} {s}", i + 1);
            same(&case, &at("RV1"), h.a, w.rv1, tol);
            same(&case, &at("RV2"), h.b, w.rv2, tol);
            same(&case, &at("RC"), c.r, w.rc, tol);
            same(&case, &at("RV"), b.r, w.rv, tol);
            let comp = usize::try_from(h.component).ok();
            assert_eq!(comp, Some(w.component), "{case}: {}", at("LVCOMP"));
            assert_eq!((c.component, b.component), (h.component, h.component));
            let ok = if volar_testdata::GLIBC_MATH {
                h.chord.to_bits() == w.chordv.to_bits()
            } else {
                (h.chord - w.chordv).abs() <= tol
            };
            assert!(ok, "{case}: {}: {} vs {}", at("CHORDV"), h.chord, w.chordv);
            vortices += 1;
        }
        cases += 1;
    }
    assert_eq!(cases, 55);
    assert!(vortices > 20_000, "{vortices}");
}

fn mirrored(v: &VortexElement) -> VortexElement {
    let flip = |p: Vec3| Vec3::new(p.x, -p.y, p.z);
    VortexElement {
        // Mirroring swaps the bound leg's ends, as SDUPL does.
        left: flip(v.right),
        right: flip(v.left),
        center: flip(v.center),
        control_point: flip(v.control_point),
        ..v.clone()
    }
}

proptest! {
    /// The lattice of a mirrored mesh is the mirrored lattice; components
    /// and chords are kept.
    #[test]
    fn a_mirrored_mesh_gives_the_mirrored_lattice(
        pts in prop::collection::vec(
            (prop::array::uniform3(-50.0f64..50.0), prop::array::uniform3(-50.0f64..50.0),
             -3i32..4, 0.01f64..10.0),
            1..12,
        )
    ) {
        let base = mesh_of("plane");
        let mut m = Mesh::default();
        for (k, (a, b, comp, chord)) in pts.iter().enumerate() {
            let mut v = base.vortices[k % base.vortices.len()].clone();
            v.left = Vec3::from_array(*a);
            v.right = Vec3::from_array(*b);
            v.center = (v.left + v.right) * 0.5;
            v.control_point = v.center + Vec3::new(0.25 * chord, 0.0, 0.0);
            v.component = *comp;
            v.strip_chord = *chord;
            m.vortices.push(v);
        }
        let mut mm = m.clone();
        mm.vortices = m.vortices.iter().map(mirrored).collect();
        let flip = |p: Vec3| Vec3::new(p.x, -p.y, p.z);
        for (h, g) in horseshoes(&m).iter().zip(horseshoes(&mm)) {
            prop_assert_eq!(g.a, flip(h.b));
            prop_assert_eq!(g.b, flip(h.a));
            prop_assert_eq!((g.component, g.chord), (h.component, h.chord));
        }
        for (c, g) in control_points(&m).iter().zip(control_points(&mm)) {
            prop_assert_eq!(g.r, flip(c.r));
            prop_assert_eq!(g.component, c.component);
        }
        for (c, g) in bound_points(&m).iter().zip(bound_points(&mm)) {
            prop_assert_eq!(g.r, flip(c.r));
        }
    }
}
