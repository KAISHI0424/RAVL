//! What AVL's arrays keep of one configuration when a second is read
//! (T2786): its top-level `LOAD` builds the new surfaces over the old ones.
//!
//! `MAKESURF` and `SDUPL` build a surface as soon as the file's next
//! `SURFACE` or `BODY` starts, and set the control and design data only of
//! the variables declared so far ([`crate::input::control_counts`],
//! [`crate::input::design_counts`]). In a fresh AVL the others are zero
//! there. After a `LOAD` they still hold what the configurations before put
//! at the same strip and vortex numbers, so the control derivatives of the
//! new model take in parts of the old one: `bd` loaded over `plane` has
//! CLd01 = 0.021375, a fresh `bd` 0.008081. The forces at zero deflection
//! don't notice.
//!
//! The same `LOAD` runs `ENCALC` before `VARINI` clears the design changes
//! (`DELDES`), so what `DE` set in the old configuration stays in the
//! normals of the new one's design variables of the same numbers.

use volar_io::avl::AvlFile;

use crate::Vec3;
use crate::input::{control_counts, design_counts};
use crate::mesh::{Mesh, StripHinge};
use crate::strips::avl_surfaces;

/// AVL's `VHINGE`, `PHINGE`, `VREFL`, `AINC_G` (per strip), `DCONTROL` (per
/// vortex) and `DELDES` as the configurations read so far left them. A new one
/// holds the zeros of a fresh AVL.
#[derive(Debug, Clone, Default)]
pub struct ControlArrays {
    hinges: Vec<Vec<StripHinge>>,
    incidence_g: Vec<Vec<f64>>,
    gains: Vec<Vec<f64>>,
    deldes: Vec<f64>,
}

const NO_HINGE: StripHinge = StripHinge {
    axis: Vec3::ZERO,
    point: Vec3::ZERO,
    duplicate_sign: 0.0,
};

/// One strip's or vortex's data of a surface built with `set` variables
/// declared: those are kept in `kept`, the later ones come from it.
fn overlay<T: Copy>(kept: &mut Vec<T>, new: &mut [T], set: usize, zero: T) {
    if kept.len() < new.len() {
        kept.resize(new.len(), zero);
    }
    let (n, set) = (new.len(), set.min(new.len()));
    kept[..set].copy_from_slice(&new[..set]);
    new[set..].copy_from_slice(&kept[set..n]);
}

/// Entry `i` of `rows`, added empty where it is new.
fn row<T: Clone>(rows: &mut Vec<Vec<T>>, i: usize) -> &mut Vec<T> {
    if rows.len() <= i {
        rows.resize(i + 1, Vec::new());
    }
    &mut rows[i]
}

impl ControlArrays {
    /// Reads `file`, whose [`Mesh::from_avl`] is `mesh`, into the arrays:
    /// `mesh` gets the leftovers of the configurations read before, and
    /// its normals and their derivatives are computed again with them and
    /// with the design changes `deldes` (one per design variable of the
    /// configuration used until now), which are then zero (`VARINI`).
    /// Reading the same configuration once more changes nothing else.
    ///
    /// # Panics
    /// If `mesh` is not of `file`.
    // Ported from AVL 3.52 amake.f: MAKESURF (DO N = 1, NCONTROL and NDESIGN: the counts so far)
    // Ported from AVL 3.52 amake.f: SDUPL (the same for the image)
    // Ported from AVL 3.52 avl.f: AVL (LOAD: ENCALC, then VARINI)
    pub fn read(&mut self, file: &AvlFile, mesh: &mut Mesh, deldes: &[f64]) {
        let (controls, designs) = (control_counts(file), design_counts(file));
        let surfaces = avl_surfaces(file);
        assert_eq!(surfaces.len(), mesh.surfaces.len(), "the mesh of the file");
        for (j, strip) in mesh.strips.iter_mut().enumerate() {
            let surface = surfaces[strip.surface].surface;
            let (nc, nd) = (controls[surface], designs[surface]);
            overlay(row(&mut self.hinges, j), &mut strip.hinges, nc, NO_HINGE);
            overlay(
                row(&mut self.incidence_g, j),
                &mut strip.incidence_g,
                nd,
                0.0,
            );
            let first = strip.first_vortex;
            for (i, v) in mesh.vortices[first..first + strip.n_vortices]
                .iter_mut()
                .enumerate()
            {
                overlay(
                    row(&mut self.gains, first + i),
                    &mut v.control_gain,
                    nc,
                    0.0,
                );
            }
        }
        let n = deldes.len().max(mesh.n_designs).max(self.deldes.len());
        self.deldes.resize(n, 0.0);
        self.deldes[..deldes.len()].copy_from_slice(deldes);
        mesh.set_design_deflections(&self.deldes);
        self.deldes[..mesh.n_designs].fill(0.0);
    }
}
