//! T068: strip and vortex counts per sample against AVL's log. For every
//! sample and scenario file AVL 3.52 loads (`tests/data/load-summary.txt`,
//! its summary after `LOAD`), the strips and vortex elements RAVL actually
//! builds (`Mesh::from_avl`, and the per-surface builders `surface_strips`
//! and `surface_vortices` with their `YDUPLICATE` images) add up to AVL's
//! " N Strips" and " N Vortices", and the solid surfaces to " N Solid
//! surfaces". (T254's summary text counts strips times `Nchordwise`; this
//! test counts the elements that exist.)

use std::collections::BTreeMap;
use std::path::PathBuf;

use ravl_geom::input::load_avl_bytes;
use ravl_geom::mesh::Mesh;
use ravl_geom::strips::{image_strips, image_vortices, surface_strips, surface_vortices};
use ravl_testdata::workspace_root;

/// AVL's counts from one summary: surfaces, strips, vortices. `None` for a
/// count AVL printed as `****` (over 9999).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Counts {
    surfaces: Option<usize>,
    strips: Option<usize>,
    vortices: Option<usize>,
}

/// File (as `runs/x.avl` or `<folder>/x.avl`) -> AVL's counts, for the files
/// AVL loaded.
fn avl_counts() -> BTreeMap<String, Counts> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/load-summary.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out = BTreeMap::new();
    let mut current: Option<(String, Vec<String>)> = None;
    let finish = |c: Option<(String, Vec<String>)>, out: &mut BTreeMap<String, Counts>| {
        let Some((name, lines)) = c else { return };
        if lines.is_empty() {
            return;
        }
        let count = |label: &str| -> Option<usize> {
            let l = lines
                .iter()
                .find(|l| l.ends_with(label))
                .unwrap_or_else(|| panic!("{name}: no '{label}' line"));
            let n = l.strip_suffix(label).unwrap();
            // AVL's I5: four columns after a blank, `****` when too big.
            assert_eq!(n.len(), 5, "{name}: {l:?}");
            let n = n.trim();
            (n != "****").then(|| n.parse().unwrap())
        };
        let c = Counts {
            surfaces: count(" Solid surfaces"),
            strips: count(" Strips"),
            vortices: count(" Vortices"),
        };
        assert!(out.insert(name, c).is_none());
    };
    for line in text.lines().skip(1) {
        if let Some(name) = line.strip_prefix("== ") {
            finish(current.take(), &mut out);
            current = Some((name.to_string(), Vec::new()));
        } else {
            current.as_mut().unwrap().1.push(line.to_string());
        }
    }
    finish(current, &mut out);
    out
}

fn path_of(name: &str) -> PathBuf {
    match name.strip_prefix("runs/") {
        Some(rest) => workspace_root().join("reference/avl-3.52/runs").join(rest),
        None => workspace_root().join("tests/data/avl-quirks").join(name),
    }
}

/// `got` against AVL's printed count (`None`: AVL printed `****`).
fn same(got: usize, avl: Option<usize>) -> bool {
    match avl {
        Some(n) => got == n,
        None => got > 9999,
    }
}

#[test]
fn strip_and_vortex_counts_match_avl_on_every_sample() {
    let all = avl_counts();
    let (mut checked, mut runs, mut images, mut big) = (0, 0, 0, 0);
    let (mut total_strips, mut total_vortices) = (0usize, 0usize);
    let mut not_loaded = Vec::new();
    let (mut meshed, mut no_mesh, mut invalid) = (0, Vec::new(), Vec::new());
    let mut bad = Vec::new();
    for (name, avl) in &all {
        let path = path_of(name);
        let dir = path.parent().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let Ok(file) = load_avl_bytes(&bytes, dir) else {
            not_loaded.push(name.clone());
            continue;
        };
        let latin1 = ravl_io::text::decode(&bytes).latin1;
        let mesh = Mesh::from_avl(&file, dir, latin1);

        // The per-surface builders, with images, counted on their own.
        let (mut surfaces, mut strips, mut vortices) = (0, 0, 0);
        for s in &file.surfaces {
            let st = surface_strips(s).unwrap();
            let vs = surface_vortices(s).unwrap();
            assert_eq!(vs.len(), st.len(), "{name}: {}", s.name);
            let n_vor: usize = vs.iter().map(Vec::len).sum();
            let mut add = |st: usize, nv: usize| {
                surfaces += 1;
                strips += st;
                vortices += nv;
            };
            add(st.len(), n_vor);
            if let Some(y) = s.y_duplicate {
                let ist = image_strips(&st, y);
                let ivs = image_vortices(&vs, y);
                add(ist.len(), ivs.iter().map(Vec::len).sum());
                images += 1;
            }
        }
        // The mesh holds the same elements.
        match mesh {
            Ok(mesh) => {
                if let Err(e) = mesh.validate() {
                    invalid.push(format!("{name}: {e:?}"));
                }
                assert_eq!(
                    (mesh.surfaces.len(), mesh.strips.len(), mesh.vortices.len()),
                    (surfaces, strips, vortices),
                    "{name}"
                );
                meshed += 1;
            }
            Err(e) => no_mesh.push(format!("{name}: {e}")),
        }
        let ok = same(surfaces, avl.surfaces)
            && same(strips, avl.strips)
            && same(vortices, avl.vortices);
        if !ok {
            bad.push(format!(
                "{name}: RAVL {surfaces} surfaces, {strips} strips, {vortices} vortices; \
                 AVL {avl:?}"
            ));
        }
        checked += 1;
        runs += usize::from(name.starts_with("runs/"));
        big += usize::from(avl.vortices.is_none());
        total_strips += strips;
        total_vortices += vortices;
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    println!(
        "{checked} files ({runs} samples), {images} image surfaces, {total_strips} strips, \
         {total_vortices} vortices, {big} with **** vortices, {meshed} meshed; not loaded: \
         {not_loaded:?}\nno mesh: {no_mesh:#?}\ninvalid: {invalid:#?}"
    );
    // Every file AVL loaded and RAVL loads (as in T254): all 55 samples.
    assert_eq!(runs, 55);
    assert_eq!(checked, 442);
    assert_eq!((meshed, images, big), (440, 249, 2));
    // AVL loads these, and the counts above match it, but RAVL's mesh
    // refuses a surface without chordwise vortices ...
    assert_eq!(
        no_mesh,
        [
            "nvmax/b16_zero_chord_ydup.avl: surface Tail: no chordwise vortices (Nchordwise is 0)",
            "nvmax/b17_negative_chord_ydup.avl: surface Tail: no chordwise vortices (Nchordwise is 0)",
        ]
    );
    // ... and its layout check calls a body with fewer than two nodes short
    // and a surface with no strips empty. Both are T608.
    assert_eq!(
        invalid,
        [
            "empty-bodies/e01_nbody0.avl: ShortBody { body: 0, found: 0 }",
            "empty-bodies/e02_nbody0_ydup.avl: ShortBody { body: 0, found: 0 }",
            "empty-bodies/e03_nbody0_ydup_after_ydup_body.avl: ShortBody { body: 2, found: 0 }",
            "empty-bodies/e04_nbody_minus1.avl: ShortBody { body: 0, found: 0 }",
            "empty-bodies/e05_nbody_minus1_ydup.avl: ShortBody { body: 0, found: 0 }",
            "empty-bodies/e06_nbody_minus5_ydup.avl: ShortBody { body: 0, found: 0 }",
            "empty-bodies/e07_nbody0_ydup_then_body.avl: ShortBody { body: 0, found: 0 }",
            "empty-bodies/e08_nbody1_ydup.avl: ShortBody { body: 0, found: 1 }",
            "empty-bodies/e09_nbody0_ydup_offset_plane.avl: ShortBody { body: 0, found: 0 }",
            "empty-bodies/e10_nbody0_no_bfile_ydup.avl: ShortBody { body: 0, found: 0 }",
            "no-bfile/n06_zero_strip_surface.avl: EmptySurface { surface: 0 }",
            "nspan-negative/g01_first_m1.avl: EmptySurface { surface: 0 }",
            "nspan-negative/g09_rounds_to_zero.avl: EmptySurface { surface: 0 }",
            "nspan-negative/g10_minus_half.avl: EmptySurface { surface: 0 }",
            "nspan-surface/u_nsm3_sec2.avl: EmptySurface { surface: 0 }",
            "nspan-zero/z04_all.avl: EmptySurface { surface: 0 }",
        ]
    );
    // AVL loads these and RAVL refuses them (T219): negative section Nspan.
    assert_eq!(
        not_loaded,
        [
            "nspan-negative/g02_first_m5.avl",
            "nspan-negative/g04_middle_m5.avl",
            "nspan-negative/g06_last_interval_m5.avl"
        ]
    );
}
