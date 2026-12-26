//! Vortex-lattice mesh types: surfaces, strips, vortex elements, bodies and
//! body nodes.
//!
//! These types hold what AVL keeps in the `SURF_*`, `STRP_*`, `VRTX_*` and
//! `BODY_*` common blocks of `AVL.INC` after `MAKESURF`, `MAKEBODY` and
//! `ENCALC` have run. Only geometry lives here: forces, circulations and
//! their sensitivities belong to the solver.
//!
//! AVL counts from 1; VOLAR counts from 0. An AVL index `IFRST(N) = 1` is
//! `first_vortex = 0` here.
//!
//! AVL stores every surface's strips, and every strip's vortex elements, as
//! one contiguous block of the global arrays. [`Mesh::validate`] checks that
//! layout so later code can rely on it.

use std::fmt;
use std::ops::Range;

use crate::Vec3;

/// One lifting surface (`SURF_*` common blocks, indexed by surface `N`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct Surface {
    /// Surface name from the `.avl` file (`STITLE(N)`).
    pub name: String,
    /// Number of strips along the span (`NJ(N)`).
    pub n_span: usize,
    /// Number of vortex elements along the chord of every strip (`NK(N)`).
    pub n_chord: usize,
    /// Index of the surface's first vortex element (`IFRST(N)`, minus 1).
    pub first_vortex: usize,
    /// Index of the surface's first strip (`JFRST(N)`, minus 1).
    pub first_strip: usize,
    /// True for a surface made by `YDUPLICATE` (`IMAGS(N) = -1`): edge 2 of
    /// its strips lies at the root. False for `IMAGS(N) = 1`.
    pub reflected: bool,
    /// Component index for `COMPONENT` / `INDEX` grouping (`LNCOMP(N)`).
    pub component: i32,
    /// True if the surface sheds a wake (`LFWAKE(N)`, `NOWAKE` clears it).
    pub sheds_wake: bool,
    /// True if the surface sees the freestream alpha and beta (`LFALBE(N)`,
    /// `NOALBE` clears it).
    pub sees_freestream: bool,
    /// True if the surface counts in the total loads (`LFLOAD(N)`, `NOLOAD`
    /// clears it).
    pub in_total_loads: bool,
    /// True if the surface was built from the full airfoil x range
    /// (`LRANGE(N)`).
    pub full_airfoil_range: bool,
    /// The strip edge each `SECTION` sits on, counted from 0 at the first
    /// section (`ICNTSEC`, minus 1): edge `k` is strip `k`'s first edge and
    /// strip `k - 1`'s second one. An interval without strips puts two
    /// sections on one edge; an image has its parent's.
    #[cfg_attr(feature = "json", serde(default))]
    pub section_edges: Vec<usize>,
    /// Surface area (`SSURF(N)`).
    pub area: f64,
    /// Average chord (`CAVESURF(N)`).
    pub mean_chord: f64,
}

/// Hinge data of one control variable on one strip.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct StripHinge {
    /// Hinge axis used to rotate the normal vectors (`VHINGE(:,J,N)`).
    pub axis: Vec3,
    /// A point on the hinge line, for hinge moments (`PHINGE(:,J,N)`).
    pub point: Vec3,
    /// Sign applied to the hinge vector of a reflected surface
    /// (`VREFL(J,N)`, the `SgnDup` of the `CONTROL` line).
    pub duplicate_sign: f64,
}

/// One chordwise strip (`STRP_*` common blocks, indexed by strip `J`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct Strip {
    /// Index of the surface that holds this strip (`LSSURF(J)`, minus 1).
    pub surface: usize,
    /// Index of the strip's first vortex element (`IJFRST(J)`, minus 1).
    pub first_vortex: usize,
    /// Number of vortex elements in the strip (`NVSTRP(J)`).
    pub n_vortices: usize,
    /// Leading-edge point of the strip's centre line (`RLE(:,J)`).
    pub le: Vec3,
    /// Chord of the strip's centre line (`CHORD(J)`).
    pub chord: f64,
    /// Leading-edge point of the left edge (`RLE1(:,J)`).
    pub le_left: Vec3,
    /// Chord of the left edge (`CHORD1(J)`).
    pub chord_left: f64,
    /// Leading-edge point of the right edge (`RLE2(:,J)`).
    pub le_right: Vec3,
    /// Chord of the right edge (`CHORD2(J)`).
    pub chord_right: f64,
    /// Width of the strip in the y-z plane (`WSTRIP(J)`).
    pub width: f64,
    /// Leading-edge sweep slope (`TANLE(J)`).
    pub tan_le: f64,
    /// Trailing-edge sweep slope (`TANTE(J)`).
    pub tan_te: f64,
    /// Viscous polar `CL0, CD0, CL1, CD1, CL2, CD2` from `CDCL`
    /// (`CLCD(:,J)`).
    pub polar: [f64; 6],
    /// Spanwise unit vector for the perpendicular velocity (`ESS(:,J)`).
    pub spanwise: Vec3,
    /// y component of the strip normal in the Trefftz plane (`ENSY(J)`).
    pub trefftz_normal_y: f64,
    /// z component of the strip normal in the Trefftz plane (`ENSZ(J)`).
    pub trefftz_normal_z: f64,
    /// Strip reference point (`XSREF(J)`, `YSREF(J)`, `ZSREF(J)`).
    pub reference_point: Vec3,
    /// Incidence (twist) angle in radians (`AINC(J)`).
    pub incidence: f64,
    /// Incidence at the left and right edges (`AINC1(J)`, `AINC2(J)`).
    pub incidence_edges: [f64; 2],
    /// d(incidence)/d(design variable), radians per unit, per design
    /// variable (`AINC_G(J,:)`); an image strip has its parent's.
    #[cfg_attr(feature = "json", serde(default))]
    pub incidence_g: Vec<f64>,
    /// True if the strip is outside the fluid and turned off
    /// (`LSTRIPOFF(J)`).
    pub off: bool,
    /// True if the strip has viscous drag data (`LVISCSTRP(J)`).
    pub viscous: bool,
    /// True if the left and right edges are `SECTION`s (`LJ1SECT(J)`,
    /// `LJ2SECT(J)`).
    pub edge_is_section: [bool; 2],
    /// Hinge data per control variable (`VHINGE`, `PHINGE`, `VREFL`).
    pub hinges: Vec<StripHinge>,
}

impl Strip {
    /// The left and right ends of the bound leg of the strip's first vortex
    /// element in `mesh`, the strip's own mesh. A strip without vortex
    /// elements (`Nchordwise` 0) has none: its leading edge's ends stand in.
    /// AVL reads its vortex tables there at the entry after the strips
    /// before, a later surface's vortex or an entry no vortex set (T1312).
    ///
    /// # Panics
    /// If the strip has vortex elements that `mesh` doesn't hold.
    #[must_use]
    pub fn first_leg(&self, mesh: &Mesh) -> (Vec3, Vec3) {
        if self.n_vortices == 0 {
            return (self.le_left, self.le_right);
        }
        let v = &mesh.vortices[self.first_vortex];
        (v.left, v.right)
    }
}

/// Aft node of one edge of a vortex element, with the airfoil's real
/// thickness there (`VRTX_S` common block, used for `CPOML` output and kept
/// for STL export).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct AftNode {
    /// x and y of the node (`XYN1(:,I)` or `XYN2(:,I)`).
    pub xy: [f64; 2],
    /// z of the lower surface (`ZLON1(I)` or `ZLON2(I)`).
    pub z_lower: f64,
    /// z of the upper surface (`ZUPN1(I)` or `ZUPN2(I)`).
    pub z_upper: f64,
}

/// One horseshoe vortex element (`VRTX_*` common blocks, indexed by `I`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct VortexElement {
    /// Left end of the bound leg (`RV1(:,I)`).
    pub left: Vec3,
    /// Right end of the bound leg (`RV2(:,I)`).
    pub right: Vec3,
    /// Midpoint of the bound leg (`RV(:,I)`).
    pub center: Vec3,
    /// Control point (`RC(:,I)`).
    pub control_point: Vec3,
    /// Source point (`RS(:,I)`).
    pub source_point: Vec3,
    /// Chord of the element (`DXV(I)`).
    pub dx: f64,
    /// Chord of the strip that holds the element (`CHORDV(I)`).
    pub strip_chord: f64,
    /// Camber slope at the bound leg (`SLOPEV(I)`).
    pub slope_vortex: f64,
    /// Camber slope at the control point (`SLOPEC(I)`).
    pub slope_control: f64,
    /// Normal at the control point (`ENC(:,I)`).
    pub normal_control: Vec3,
    /// Normal at the bound leg (`ENV(:,I)`).
    pub normal_vortex: Vec3,
    /// d(normal angle)/d(control) per control variable (`DCONTROL(I,:)`).
    pub control_gain: Vec<f64>,
    /// Derivative of the control-point normal per control variable
    /// (`ENC_D(:,I,:)`).
    pub normal_control_d: Vec<Vec3>,
    /// Derivative of the bound-leg normal per control variable
    /// (`ENV_D(:,I,:)`).
    pub normal_vortex_d: Vec<Vec3>,
    /// Derivative of the control-point normal per design variable
    /// (`ENC_G(:,I,:)`).
    #[cfg_attr(feature = "json", serde(default))]
    pub normal_control_g: Vec<Vec3>,
    /// Derivative of the bound-leg normal per design variable
    /// (`ENV_G(:,I,:)`).
    #[cfg_attr(feature = "json", serde(default))]
    pub normal_vortex_g: Vec<Vec3>,
    /// Component index (`LVCOMP(I)`).
    pub component: i32,
    /// True if V·n = 0 is enforced at the control point (`LVNC(I)`).
    pub enforce_flow_tangency: bool,
    /// True if the control point sees the freestream alpha and beta
    /// (`LVALBE(I)`).
    pub sees_freestream: bool,
    /// Aft nodes of the left and right edges with airfoil thickness
    /// (`XYN1/ZLON1/ZUPN1` and `XYN2/ZLON2/ZUPN2`).
    pub aft_nodes: [AftNode; 2],
}

/// One slender body (`BODY_*` common blocks, indexed by body `L`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct Body {
    /// Body name from the `.avl` file (`BTITLE(L)`).
    pub name: String,
    /// Index of the body's first source-line node (`LFRST(L)`, minus 1).
    pub first_node: usize,
    /// Number of source-line nodes (`NL(L)`).
    pub n_nodes: usize,
    /// Body length (`ELBDY(L)`).
    pub length: f64,
    /// Body surface area (`SRFBDY(L)`).
    pub surface_area: f64,
    /// Body volume (`VOLBDY(L)`).
    pub volume: f64,
    /// True if AVL writes one node slot right after this body that belongs
    /// to no body: `BDUPL`'s loop over `NVB+1` nodes after a `YDUPLICATE`
    /// image (see [`crate::body::BodyImage::stray_node`]). The next body
    /// starts one slot later.
    pub stray_after: bool,
}

/// One node of a body's source line (`RL(:,I)`, `RADL(I)`).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct BodyNode {
    /// Node position (`RL(:,I)`).
    pub point: Vec3,
    /// Body radius at the node (`RADL(I)`).
    pub radius: f64,
}

/// The whole vortex-lattice mesh, laid out like AVL's global arrays.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct Mesh {
    /// Number of control variables (`NCONTROL`).
    pub n_controls: usize,
    /// Number of design variables (`NDESIGN`).
    #[cfg_attr(feature = "json", serde(default))]
    pub n_designs: usize,
    /// Surfaces (`NSURF` of them).
    pub surfaces: Vec<Surface>,
    /// Strips (`NSTRIP`).
    pub strips: Vec<Strip>,
    /// Vortex elements (`NVOR`).
    pub vortices: Vec<VortexElement>,
    /// Bodies (`NBODY`).
    pub bodies: Vec<Body>,
    /// Source-line nodes of all bodies (`NLNODE`).
    pub body_nodes: Vec<BodyNode>,
}

/// A layout error found by [`Mesh::validate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeshError {
    /// A surface's strips do not start where the previous surface's end.
    SurfaceStrips {
        surface: usize,
        expected: usize,
        found: usize,
    },
    /// A surface's vortex elements do not start where the previous ones end.
    SurfaceVortices {
        surface: usize,
        expected: usize,
        found: usize,
    },
    /// The surfaces do not account for every strip.
    StripCount { expected: usize, found: usize },
    /// A strip names the wrong surface.
    StripSurface {
        strip: usize,
        expected: usize,
        found: usize,
    },
    /// A strip's vortex elements are not where its surface puts them.
    StripVortices {
        strip: usize,
        expected: usize,
        found: usize,
    },
    /// A strip's element count differs from its surface's `n_chord`.
    StripLength {
        strip: usize,
        expected: usize,
        found: usize,
    },
    /// The strips do not account for every vortex element.
    VortexCount { expected: usize, found: usize },
    /// A strip has hinge data for the wrong number of controls.
    StripHinges {
        strip: usize,
        expected: usize,
        found: usize,
    },
    /// A vortex element has gains for the wrong number of controls.
    VortexControls {
        vortex: usize,
        expected: usize,
        found: usize,
    },
    /// A strip has incidence sensitivities for the wrong number of design
    /// variables.
    StripDesigns {
        strip: usize,
        expected: usize,
        found: usize,
    },
    /// A vortex element has normal sensitivities for the wrong number of
    /// design variables.
    VortexDesigns {
        vortex: usize,
        expected: usize,
        found: usize,
    },
    /// A body's nodes do not start where the previous body's end.
    BodyNodes {
        body: usize,
        expected: usize,
        found: usize,
    },
    /// The bodies do not account for every body node.
    BodyNodeCount { expected: usize, found: usize },
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use MeshError::*;
        match *self {
            SurfaceStrips {
                surface,
                expected,
                found,
            } => write!(
                f,
                "surface {surface}: first strip is {found}, expected {expected}"
            ),
            SurfaceVortices {
                surface,
                expected,
                found,
            } => write!(
                f,
                "surface {surface}: first vortex element is {found}, expected {expected}"
            ),
            StripCount { expected, found } => {
                write!(
                    f,
                    "the surfaces hold {expected} strips, the mesh has {found}"
                )
            }
            StripSurface {
                strip,
                expected,
                found,
            } => write!(
                f,
                "strip {strip}: belongs to surface {found}, expected {expected}"
            ),
            StripVortices {
                strip,
                expected,
                found,
            } => write!(
                f,
                "strip {strip}: first vortex element is {found}, expected {expected}"
            ),
            StripLength {
                strip,
                expected,
                found,
            } => write!(
                f,
                "strip {strip}: has {found} vortex elements, expected {expected}"
            ),
            VortexCount { expected, found } => write!(
                f,
                "the strips hold {expected} vortex elements, the mesh has {found}"
            ),
            StripHinges {
                strip,
                expected,
                found,
            } => write!(
                f,
                "strip {strip}: has hinge data for {found} controls, expected {expected}"
            ),
            VortexControls {
                vortex,
                expected,
                found,
            } => write!(
                f,
                "vortex element {vortex}: has gains for {found} controls, expected {expected}"
            ),
            StripDesigns {
                strip,
                expected,
                found,
            } => write!(
                f,
                "strip {strip}: has incidence sensitivities for {found} design variables, expected {expected}"
            ),
            VortexDesigns {
                vortex,
                expected,
                found,
            } => write!(
                f,
                "vortex element {vortex}: has normal sensitivities for {found} design variables, expected {expected}"
            ),
            BodyNodes {
                body,
                expected,
                found,
            } => write!(f, "body {body}: first node is {found}, expected {expected}"),
            BodyNodeCount { expected, found } => {
                write!(f, "the bodies hold {expected} nodes, the mesh has {found}")
            }
        }
    }
}

impl std::error::Error for MeshError {}

/// Why a model has no wake lag for the rate terms though one of its surfaces
/// lies behind another (T2761; [`Mesh::no_wake_lag`]): they all share one
/// component. Its text is the note `volar check` and the editor show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoWakeLag {
    /// The surfaces' component (`COMPONENT`).
    pub component: i32,
    /// How many surfaces share it, images included.
    pub surfaces: usize,
    /// The (upstream, downstream) surface names of
    /// [`Mesh::unlagged_pairs`], each once.
    pub pairs: Vec<(String, String)>,
}

impl NoWakeLag {
    /// The pairs as `UPSTREAM:DOWNSTREAM`, or `None` when a name holds a
    /// character that would split or end the option's text.
    #[must_use]
    pub fn options(&self) -> Option<Vec<String>> {
        let plain = |s: &str| !s.is_empty() && !s.contains([':', ',', '"', '\\']);
        let given = |(a, b): &(String, String)| (plain(a) && plain(b)).then(|| format!("{a}:{b}"));
        self.pairs.iter().map(given).collect()
    }

    /// The advice when [`NoWakeLag::options`] can't hold the names.
    fn own_components(&self) -> String {
        let behind = |(a, b): &(String, String)| format!("\"{b}\" behind \"{a}\"");
        let list: Vec<String> = self.pairs.iter().map(behind).collect();
        format!(
            "give the surfaces behind others a COMPONENT of their own ({})",
            list.join(", ")
        )
    }

    /// The sweep file's `lag_pairs = [...]` line that names the pairs (T2770),
    /// or `None` when a name holds a character it can't take.
    #[must_use]
    pub fn sweep_key(&self) -> Option<String> {
        let list: Vec<String> = self.options()?.iter().map(|p| format!("\"{p}\"")).collect();
        Some(format!("lag_pairs = [{}]", list.join(", ")))
    }

    /// The note for a sweep file with `rate_terms = true` (T2765), whose
    /// `lag_pairs` key takes the pairs; in place of its `lag` key when it
    /// has one (`with_lag`), as a sweep file takes only one of them (T2770).
    #[must_use]
    pub fn sweep_note(&self, with_lag: bool) -> String {
        let advice = match self.sweep_key() {
            Some(key) if with_lag => format!("give {key} in place of lag"),
            Some(key) => format!("add {key}"),
            None => self.own_components(),
        };
        format!(
            "all {} surfaces of the model share COMPONENT {}, so rate_terms finds no wake lag between them; {advice}",
            self.surfaces, self.component
        )
    }
}

/// T2765: [`NoWakeLag::sweep_note`] for a sweep file that asks for the rate
/// terms without naming lag pairs, whose model file `model` has no wake lag
/// between its surfaces; `None` also for a model that doesn't load.
#[must_use]
pub fn sweep_lag_note(
    sweep: &volar_io::sweep::SweepFile,
    model: &std::path::Path,
) -> Option<String> {
    sweep_no_wake_lag(sweep, model).map(|n| n.sweep_note(sweep.mode_system.lag.is_some()))
}

/// What [`sweep_lag_note`] writes out (T2766): the surfaces of a sweep's
/// model that `rate_terms = true` finds no wake lag between.
#[must_use]
pub fn sweep_no_wake_lag(
    sweep: &volar_io::sweep::SweepFile,
    model: &std::path::Path,
) -> Option<NoWakeLag> {
    let options = &sweep.mode_system;
    if options.rate_terms != Some(true) || !options.lag_pairs.is_empty() {
        return None;
    }
    let bytes = std::fs::read(model).ok()?;
    let dir = model.parent().unwrap_or(std::path::Path::new(""));
    let file = crate::input::load_avl_bytes(&bytes, dir).ok()?;
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let mesh = Mesh::from_avl(&file, dir, latin1).ok()?;
    mesh.no_wake_lag()
}

impl std::fmt::Display for NoWakeLag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "all {} surfaces share COMPONENT {}, so --rate-terms finds no wake lag between them; ",
            self.surfaces, self.component
        )?;
        match self.options() {
            Some(list) => {
                let list = list.join(",");
                let quote = if list.contains(' ') { "\"" } else { "" };
                write!(f, "add --lag-pairs {quote}{list}{quote}")
            }
            None => f.write_str(&self.own_components()),
        }
    }
}

impl Mesh {
    /// The `(upstream, downstream)` surface pairs whose downwash arrives
    /// late (T1337; VOLAR's own, not in AVL): surfaces of different
    /// components with a control point of the second behind a bound vortex
    /// of the first in x, by upstream then downstream index. They are the
    /// pairs `volar_aero::lag::lag_distances` gives distances for.
    #[must_use]
    pub fn lagging_surfaces(&self) -> Vec<(usize, usize)> {
        // Each surface's foremost bound vortex and aftmost control point.
        let ends: Vec<(f64, f64)> = self
            .surfaces
            .iter()
            .map(|s| {
                let own = s.first_vortex..s.first_vortex + s.n_span * s.n_chord;
                self.vortices[own]
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                        (lo.min(v.center.x), hi.max(v.control_point.x))
                    })
            })
            .collect();
        let mut out = Vec::new();
        for (i, si) in self.surfaces.iter().enumerate() {
            for (j, sj) in self.surfaces.iter().enumerate() {
                if i != j && si.component != sj.component && ends[j].1 > ends[i].0 {
                    out.push((i, j));
                }
            }
        }
        out
    }

    /// For a model whose surfaces all share one component, the
    /// `(upstream, downstream)` pairs one would name to give it a wake lag
    /// (T2761; VOLAR's own, not in AVL): the downstream surface starts
    /// behind the upstream one's last control point and their spans, each
    /// with its `YDUPLICATE` image, meet in y. Each downstream surface is
    /// paired with the widest such surface ahead of it (a wing, not the
    /// fuselage strips), by downstream index; images are not listed. Empty when the model has several
    /// components ([`Mesh::lagging_surfaces`] finds its pairs then).
    #[must_use]
    pub fn unlagged_pairs(&self) -> Vec<(usize, usize)> {
        let one = |w: &[Surface]| w[0].component == w[1].component;
        if !self.surfaces.windows(2).all(one) {
            return Vec::new();
        }
        struct Extent {
            surface: usize,
            front: f64,
            back: f64,
            y: [f64; 2],
        }
        impl Extent {
            fn width(&self) -> f64 {
                self.y[1] - self.y[0]
            }
        }
        let mut whole: Vec<Extent> = Vec::new();
        for (s, surface) in self.surfaces.iter().enumerate() {
            if !surface.reflected || whole.is_empty() {
                whole.push(Extent {
                    surface: s,
                    front: f64::INFINITY,
                    back: f64::NEG_INFINITY,
                    y: [f64::INFINITY, f64::NEG_INFINITY],
                });
            }
            let e = whole.last_mut().expect("one was just pushed");
            for v in &self.vortices[self.surface_vortices(s)] {
                e.front = e.front.min(v.center.x);
                e.back = e.back.max(v.control_point.x);
                e.y = [e.y[0].min(v.center.y), e.y[1].max(v.center.y)];
            }
        }
        whole
            .iter()
            .filter_map(|down| {
                whole
                    .iter()
                    .filter(|up| {
                        down.front > up.back && up.y[0] <= down.y[1] && down.y[0] <= up.y[1]
                    })
                    .reduce(|a, b| if b.width() > a.width() { b } else { a })
                    .map(|up| (up.surface, down.surface))
            })
            .collect()
    }

    /// The model's [`NoWakeLag`], if any: [`Mesh::unlagged_pairs`] by name.
    #[must_use]
    pub fn no_wake_lag(&self) -> Option<NoWakeLag> {
        let name = |s: usize| self.surfaces[s].name.trim_end_matches(' ').to_string();
        let mut pairs: Vec<(String, String)> = Vec::new();
        for (up, down) in self.unlagged_pairs() {
            let pair = (name(up), name(down));
            if !pairs.contains(&pair) {
                pairs.push(pair);
            }
        }
        (!pairs.is_empty()).then(|| NoWakeLag {
            component: self.surfaces[0].component,
            surfaces: self.surfaces.len(),
            pairs,
        })
    }

    /// The surface that surface `s` is the `YDUPLICATE` image of (AVL's
    /// `SDUPL` puts an image right after it), `None` for one of the file's own.
    pub fn image_of(&self, s: usize) -> Option<usize> {
        self.surfaces[s].reflected.then(|| s - 1)
    }

    /// Strips of surface `s`, as indices into [`Mesh::strips`].
    pub fn surface_strips(&self, s: usize) -> Range<usize> {
        let surf = &self.surfaces[s];
        surf.first_strip..surf.first_strip + surf.n_span
    }

    /// Vortex elements of surface `s`, as indices into [`Mesh::vortices`].
    pub fn surface_vortices(&self, s: usize) -> Range<usize> {
        let surf = &self.surfaces[s];
        surf.first_vortex..surf.first_vortex + surf.n_span * surf.n_chord
    }

    /// Vortex elements of strip `j`, as indices into [`Mesh::vortices`].
    pub fn strip_vortices(&self, j: usize) -> Range<usize> {
        let strip = &self.strips[j];
        strip.first_vortex..strip.first_vortex + strip.n_vortices
    }

    /// Source-line nodes of body `b`, as indices into [`Mesh::body_nodes`].
    pub fn body_nodes_of(&self, b: usize) -> Range<usize> {
        let body = &self.bodies[b];
        body.first_node..body.first_node + body.n_nodes
    }

    /// Checks that the mesh is laid out like AVL's arrays: every surface's
    /// strips and every strip's elements form one block, the blocks follow
    /// each other without gaps, and per-control data has `n_controls`
    /// entries (per-design data `n_designs`). Returns the first problem
    /// found.
    pub fn validate(&self) -> Result<(), MeshError> {
        use MeshError::*;
        let mut next_strip = 0;
        let mut next_vortex = 0;
        for (s, surf) in self.surfaces.iter().enumerate() {
            if surf.first_strip != next_strip {
                return Err(SurfaceStrips {
                    surface: s,
                    expected: next_strip,
                    found: surf.first_strip,
                });
            }
            if surf.first_vortex != next_vortex {
                return Err(SurfaceVortices {
                    surface: s,
                    expected: next_vortex,
                    found: surf.first_vortex,
                });
            }
            for j in next_strip..next_strip + surf.n_span {
                let Some(strip) = self.strips.get(j) else {
                    return Err(StripCount {
                        expected: next_strip + surf.n_span,
                        found: self.strips.len(),
                    });
                };
                if strip.surface != s {
                    return Err(StripSurface {
                        strip: j,
                        expected: s,
                        found: strip.surface,
                    });
                }
                if strip.first_vortex != next_vortex {
                    return Err(StripVortices {
                        strip: j,
                        expected: next_vortex,
                        found: strip.first_vortex,
                    });
                }
                if strip.n_vortices != surf.n_chord {
                    return Err(StripLength {
                        strip: j,
                        expected: surf.n_chord,
                        found: strip.n_vortices,
                    });
                }
                if strip.hinges.len() != self.n_controls {
                    return Err(StripHinges {
                        strip: j,
                        expected: self.n_controls,
                        found: strip.hinges.len(),
                    });
                }
                if strip.incidence_g.len() != self.n_designs {
                    return Err(StripDesigns {
                        strip: j,
                        expected: self.n_designs,
                        found: strip.incidence_g.len(),
                    });
                }
                next_vortex += strip.n_vortices;
            }
            next_strip += surf.n_span;
        }
        if self.strips.len() != next_strip {
            return Err(StripCount {
                expected: next_strip,
                found: self.strips.len(),
            });
        }
        if self.vortices.len() != next_vortex {
            return Err(VortexCount {
                expected: next_vortex,
                found: self.vortices.len(),
            });
        }
        for (i, v) in self.vortices.iter().enumerate() {
            for found in [
                v.control_gain.len(),
                v.normal_control_d.len(),
                v.normal_vortex_d.len(),
            ] {
                if found != self.n_controls {
                    return Err(VortexControls {
                        vortex: i,
                        expected: self.n_controls,
                        found,
                    });
                }
            }
            for found in [v.normal_control_g.len(), v.normal_vortex_g.len()] {
                if found != self.n_designs {
                    return Err(VortexDesigns {
                        vortex: i,
                        expected: self.n_designs,
                        found,
                    });
                }
            }
        }
        let mut next_node = 0;
        for (b, body) in self.bodies.iter().enumerate() {
            if body.first_node != next_node {
                return Err(BodyNodes {
                    body: b,
                    expected: next_node,
                    found: body.first_node,
                });
            }
            next_node += body.n_nodes + usize::from(body.stray_after);
        }
        if self.body_nodes.len() != next_node {
            return Err(BodyNodeCount {
                expected: next_node,
                found: self.body_nodes.len(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn surface(n_span: usize, n_chord: usize, first_strip: usize, first_vortex: usize) -> Surface {
        Surface {
            name: "Wing".into(),
            n_span,
            n_chord,
            first_vortex,
            first_strip,
            reflected: false,
            component: 0,
            sheds_wake: true,
            sees_freestream: true,
            in_total_loads: true,
            full_airfoil_range: true,
            section_edges: vec![0, n_span],
            area: 1.0,
            mean_chord: 1.0,
        }
    }

    fn strip(surface: usize, first_vortex: usize, n_vortices: usize, n_controls: usize) -> Strip {
        Strip {
            surface,
            first_vortex,
            n_vortices,
            le: Vec3::ZERO,
            chord: 1.0,
            le_left: Vec3::ZERO,
            chord_left: 1.0,
            le_right: Vec3::Y,
            chord_right: 1.0,
            width: 1.0,
            tan_le: 0.0,
            tan_te: 0.0,
            polar: [0.0; 6],
            spanwise: Vec3::Y,
            trefftz_normal_y: 0.0,
            trefftz_normal_z: 1.0,
            reference_point: Vec3::ZERO,
            incidence: 0.0,
            incidence_edges: [0.0; 2],
            incidence_g: vec![0.0; N_DESIGNS],
            off: false,
            viscous: false,
            edge_is_section: [true, true],
            hinges: vec![
                StripHinge {
                    axis: Vec3::Y,
                    point: Vec3::ZERO,
                    duplicate_sign: 1.0,
                };
                n_controls
            ],
        }
    }

    /// Design variables of the test meshes.
    const N_DESIGNS: usize = 2;

    fn vortex(n_controls: usize) -> VortexElement {
        let node = AftNode {
            xy: [1.0, 0.0],
            z_lower: 0.0,
            z_upper: 0.0,
        };
        VortexElement {
            left: Vec3::ZERO,
            right: Vec3::Y,
            center: Vec3::new(0.0, 0.5, 0.0),
            control_point: Vec3::new(0.5, 0.5, 0.0),
            source_point: Vec3::new(0.25, 0.5, 0.0),
            dx: 1.0,
            strip_chord: 1.0,
            slope_vortex: 0.0,
            slope_control: 0.0,
            normal_control: Vec3::Z,
            normal_vortex: Vec3::Z,
            control_gain: vec![0.0; n_controls],
            normal_control_d: vec![Vec3::ZERO; n_controls],
            normal_vortex_d: vec![Vec3::ZERO; n_controls],
            normal_control_g: vec![Vec3::ZERO; N_DESIGNS],
            normal_vortex_g: vec![Vec3::ZERO; N_DESIGNS],
            component: 0,
            enforce_flow_tangency: true,
            sees_freestream: true,
            aft_nodes: [node; 2],
        }
    }

    /// A mesh laid out exactly like AVL's arrays.
    fn build(shapes: &[(usize, usize)], bodies: &[usize], n_controls: usize) -> Mesh {
        let mut mesh = Mesh {
            n_controls,
            n_designs: N_DESIGNS,
            ..Mesh::default()
        };
        for (s, &(n_span, n_chord)) in shapes.iter().enumerate() {
            mesh.surfaces.push(surface(
                n_span,
                n_chord,
                mesh.strips.len(),
                mesh.vortices.len(),
            ));
            for _ in 0..n_span {
                mesh.strips
                    .push(strip(s, mesh.vortices.len(), n_chord, n_controls));
                for _ in 0..n_chord {
                    mesh.vortices.push(vortex(n_controls));
                }
            }
        }
        for &n in bodies {
            mesh.bodies.push(Body {
                name: "Fuse".into(),
                first_node: mesh.body_nodes.len(),
                n_nodes: n,
                length: 1.0,
                surface_area: 1.0,
                volume: 1.0,
                stray_after: false,
            });
            for _ in 0..n {
                mesh.body_nodes.push(BodyNode {
                    point: Vec3::ZERO,
                    radius: 0.1,
                });
            }
        }
        mesh
    }

    #[test]
    fn avl_layout_is_valid_and_ranges_follow_it() {
        let mesh = build(&[(4, 3), (2, 5), (1, 1)], &[3, 2], 2);
        assert_eq!(mesh.validate(), Ok(()));
        assert_eq!(mesh.surface_strips(0), 0..4);
        assert_eq!(mesh.surface_strips(1), 4..6);
        assert_eq!(mesh.surface_strips(2), 6..7);
        assert_eq!(mesh.surface_vortices(0), 0..12);
        assert_eq!(mesh.surface_vortices(1), 12..22);
        assert_eq!(mesh.surface_vortices(2), 22..23);
        assert_eq!(mesh.strip_vortices(0), 0..3);
        assert_eq!(mesh.strip_vortices(3), 9..12);
        assert_eq!(mesh.strip_vortices(4), 12..17);
        assert_eq!(mesh.strip_vortices(6), 22..23);
        assert_eq!(mesh.body_nodes_of(0), 0..3);
        assert_eq!(mesh.body_nodes_of(1), 3..5);
        assert_eq!(Mesh::default().validate(), Ok(()));
    }

    #[test]
    fn empty_surfaces_and_short_bodies_are_valid_like_in_avl() {
        // AVL loads a surface with no strips or no chordwise elements and a
        // body with fewer than two nodes (T608).
        let mesh = build(&[(0, 3), (3, 0), (2, 2), (0, 0)], &[0, 1, 2], 1);
        assert_eq!(mesh.validate(), Ok(()));
        assert_eq!(mesh.surface_strips(0), 0..0);
        assert_eq!(mesh.surface_strips(1), 0..3);
        assert_eq!(mesh.surface_vortices(1), 0..0);
        assert_eq!(mesh.strip_vortices(2), 0..0);
        assert_eq!(mesh.surface_strips(2), 3..5);
        assert_eq!(mesh.surface_vortices(2), 0..4);
        assert_eq!(mesh.surface_strips(3), 5..5);
        assert_eq!(mesh.body_nodes_of(0), 0..0);
        assert_eq!(mesh.body_nodes_of(1), 0..1);
        assert_eq!(mesh.body_nodes_of(2), 1..3);
    }

    #[test]
    fn every_layout_error_is_found_with_its_exact_message() {
        let good = build(&[(2, 2), (2, 3)], &[3, 2], 1);
        type Mutation = Box<dyn Fn(&mut Mesh)>;
        let cases: Vec<(Mutation, &str)> = vec![
            (
                Box::new(|m| m.surfaces[1].first_strip = 3),
                "surface 1: first strip is 3, expected 2",
            ),
            (
                Box::new(|m| m.surfaces[1].first_vortex = 5),
                "surface 1: first vortex element is 5, expected 4",
            ),
            (
                Box::new(|m| m.surfaces[0].n_chord = 0),
                "strip 0: has 2 vortex elements, expected 0",
            ),
            (
                Box::new(|m| {
                    m.surfaces[0].n_span = 0;
                }),
                "surface 1: first strip is 2, expected 0",
            ),
            (
                Box::new(|m| {
                    m.strips.pop();
                }),
                "the surfaces hold 4 strips, the mesh has 3",
            ),
            (
                Box::new(|m| {
                    let extra = m.strips[3].clone();
                    m.strips.push(extra);
                }),
                "the surfaces hold 4 strips, the mesh has 5",
            ),
            (
                Box::new(|m| m.strips[2].surface = 0),
                "strip 2: belongs to surface 0, expected 1",
            ),
            (
                Box::new(|m| m.strips[1].first_vortex = 1),
                "strip 1: first vortex element is 1, expected 2",
            ),
            (
                Box::new(|m| m.strips[3].n_vortices = 2),
                "strip 3: has 2 vortex elements, expected 3",
            ),
            (
                Box::new(|m| {
                    m.vortices.pop();
                }),
                "the strips hold 10 vortex elements, the mesh has 9",
            ),
            (
                Box::new(|m| m.strips[0].hinges.clear()),
                "strip 0: has hinge data for 0 controls, expected 1",
            ),
            (
                Box::new(|m| m.vortices[7].control_gain.push(1.0)),
                "vortex element 7: has gains for 2 controls, expected 1",
            ),
            (
                Box::new(|m| m.vortices[3].normal_control_d.clear()),
                "vortex element 3: has gains for 0 controls, expected 1",
            ),
            (
                Box::new(|m| m.vortices[4].normal_vortex_d.push(Vec3::X)),
                "vortex element 4: has gains for 2 controls, expected 1",
            ),
            (
                Box::new(|m| {
                    m.strips[2].incidence_g.pop();
                }),
                "strip 2: has incidence sensitivities for 1 design variables, expected 2",
            ),
            (
                Box::new(|m| m.n_designs = 3),
                "strip 0: has incidence sensitivities for 2 design variables, expected 3",
            ),
            (
                Box::new(|m| m.vortices[6].normal_control_g.push(Vec3::X)),
                "vortex element 6: has normal sensitivities for 3 design variables, expected 2",
            ),
            (
                Box::new(|m| m.vortices[9].normal_vortex_g.clear()),
                "vortex element 9: has normal sensitivities for 0 design variables, expected 2",
            ),
            (
                Box::new(|m| m.bodies[1].first_node = 2),
                "body 1: first node is 2, expected 3",
            ),
            (
                Box::new(|m| m.bodies[0].stray_after = true),
                "body 1: first node is 3, expected 4",
            ),
            (
                Box::new(|m| {
                    m.bodies[1].stray_after = true;
                }),
                "the bodies hold 6 nodes, the mesh has 5",
            ),
            (
                Box::new(|m| m.bodies[1].n_nodes = 1),
                "the bodies hold 4 nodes, the mesh has 5",
            ),
            (
                Box::new(|m| {
                    m.body_nodes.pop();
                }),
                "the bodies hold 5 nodes, the mesh has 4",
            ),
        ];
        for (mutate, message) in cases {
            let mut mesh = good.clone();
            mutate(&mut mesh);
            let err = mesh.validate().expect_err(message);
            assert_eq!(err.to_string(), message);
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(500))]

        #[test]
        fn built_meshes_validate_and_ranges_tile_the_arrays(
            shapes in prop::collection::vec((1usize..8, 1usize..6), 0..6),
            bodies in prop::collection::vec(2usize..6, 0..3),
            n_controls in 0usize..4,
        ) {
            let mesh = build(&shapes, &bodies, n_controls);
            prop_assert_eq!(mesh.validate(), Ok(()));
            // Ranges tile the global arrays with no gap and no overlap.
            let mut v = 0;
            let mut j = 0;
            for s in 0..mesh.surfaces.len() {
                let strips = mesh.surface_strips(s);
                prop_assert_eq!(strips.start, j);
                for jj in strips.clone() {
                    let r = mesh.strip_vortices(jj);
                    prop_assert_eq!(r.start, v);
                    v = r.end;
                }
                prop_assert_eq!(mesh.surface_vortices(s), mesh.surfaces[s].first_vortex..v);
                j = strips.end;
            }
            prop_assert_eq!(j, mesh.strips.len());
            prop_assert_eq!(v, mesh.vortices.len());
            let total: usize = bodies.iter().sum();
            prop_assert_eq!(mesh.body_nodes.len(), total);
        }

        #[test]
        fn shifting_any_first_index_is_caught(
            shapes in prop::collection::vec((1usize..6, 1usize..5), 1..5),
            pick in any::<prop::sample::Index>(),
            which in 0usize..3,
            delta in 1usize..4,
        ) {
            let mut mesh = build(&shapes, &[3], 1);
            match which {
                0 => {
                    let s = pick.index(mesh.surfaces.len());
                    mesh.surfaces[s].first_strip += delta;
                }
                1 => {
                    let s = pick.index(mesh.surfaces.len());
                    mesh.surfaces[s].first_vortex += delta;
                }
                _ => {
                    let j = pick.index(mesh.strips.len());
                    mesh.strips[j].first_vortex += delta;
                }
            }
            prop_assert!(mesh.validate().is_err());
        }
    }
}
