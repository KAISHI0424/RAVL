//! The normalwash influence (AIC) matrix of a mesh, as AVL's `SETUP`
//! assembles it before factoring (T078).
//!
//! Row `i` is control point `i`'s equation, column `j` vortex `j`:
//! `AICN(i,j) = WC_GAM(:,i,j) . ENC(:,i)`, the normalwash at control point
//! `i` from a unit circulation on horseshoe `j` (images included, `VVOR`).
//! On a surface that sheds no wake (`NOWAKE`), the trailing-edge row of each
//! strip is replaced by `sum(Gamma) = 0` over that strip's vortices (ones on
//! the strip, zeros elsewhere) and loses its V.n equation (`LVNC` false).

use ravl_geom::mesh::Mesh;
use ravl_io::avl::{Header, VortexCore};

use crate::influence::{CoreSize, ImagePlanes, vvor, vvor_par};
use crate::lattice::{control_points, horseshoes};

/// The image planes of a file's header as AVL's `INPUT` keeps them: the
/// flags reduced to their sign, `YSYM` = 0.
// Ported from AVL 3.52 ainput.f: INPUT (YSYM = 0, IYSYM/IZSYM signs)
pub fn image_planes(header: &Header) -> ImagePlanes {
    ImagePlanes {
        iysym: header.y_symmetry().flag(),
        ysym: 0.0,
        izsym: header.z_symmetry().flag(),
        zsym: header.zsym,
    }
}

/// The vortex core sizes: the file's `CORE` line, or AVL's defaults
/// (`VRCOREC` 0, `VRCOREW` 2).
pub fn core_size(header: &Header) -> CoreSize {
    let c = header.core.unwrap_or_default();
    let VortexCore {
        chord_factor,
        width_factor,
        ..
    } = c;
    CoreSize {
        chord_fraction: chord_factor,
        width_fraction: width_factor,
    }
}

/// An assembled AIC matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct Aic {
    /// Size: the number of vortex elements (`NVOR`).
    pub n: usize,
    /// `AICN`, row-major: entry `i * n + j` is `AICN(i+1, j+1)`.
    pub matrix: Vec<f64>,
    /// `LVNC`: true where the row is a V.n equation, false for the
    /// `sum(Gamma) = 0` rows of surfaces that shed no wake.
    pub lvnc: Vec<bool>,
}

impl Aic {
    /// Row `i` (0-based).
    pub fn row(&self, i: usize) -> &[f64] {
        &self.matrix[i * self.n..(i + 1) * self.n]
    }
}

/// The normalwash AIC matrix of `mesh` at Prandtl-Glauert factor `beta`,
/// with the rows computed in parallel (`rayon`); bit-identical to
/// [`normalwash_aic_serial`].
// Ported from AVL 3.52 asetup.f: SETUP (lines 50-90, before LUDCMP)
pub fn normalwash_aic(mesh: &Mesh, beta: f64, planes: &ImagePlanes, core: &CoreSize) -> Aic {
    assemble(mesh, beta, planes, core, true)
}

/// [`normalwash_aic`] on one thread.
pub fn normalwash_aic_serial(mesh: &Mesh, beta: f64, planes: &ImagePlanes, core: &CoreSize) -> Aic {
    assemble(mesh, beta, planes, core, false)
}

fn assemble(mesh: &Mesh, beta: f64, planes: &ImagePlanes, core: &CoreSize, par: bool) -> Aic {
    let hs = horseshoes(mesh);
    let cps = control_points(mesh);
    let n = hs.len();
    let wc = if par {
        vvor_par(beta, planes, core, &hs, &cps, false)
    } else {
        vvor(beta, planes, core, &hs, &cps, false)
    };
    // AICN(I,J) = WC_GAM(1,I,J)*ENC(1,I) + WC_GAM(2,I,J)*ENC(2,I)
    //           + WC_GAM(3,I,J)*ENC(3,I), added left to right.
    let mut matrix = Vec::with_capacity(n * n);
    for (i, v) in mesh.vortices.iter().enumerate() {
        let e = v.normal_control;
        matrix.extend(
            wc[i * n..(i + 1) * n]
                .iter()
                .map(|w| w.x * e.x + w.y * e.y + w.z * e.z),
        );
    }
    let mut lvnc = vec![true; n];
    for s in mesh.surfaces.iter().filter(|s| !s.sheds_wake) {
        for st in &mesh.strips[s.first_strip..s.first_strip + s.n_span] {
            let first = st.first_vortex;
            let te = first + st.n_vortices - 1;
            let row = &mut matrix[te * n..(te + 1) * n];
            row.fill(0.0);
            row[first..=te].fill(1.0);
            lvnc[te] = false;
        }
    }
    Aic { n, matrix, lvnc }
}
