//! Parser for the solver dumps `reference/outputs/<case>/solver.txt`
//! (written by `tools/gen_solver_dumps.sh` with the driver
//! `tools/solverdump/solverdump.f`, T077): AVL 3.52's normalwash AIC matrix
//! as `SETUP` assembles it (before `LUDCMP`) and the unit-solution
//! circulations of `GUCALC`, with 17 significant digits.
//!
//! Format, one row per line (all indices 1-based, as in AVL):
//!
//! ```text
//! # comment lines
//! SOLVER <ERROR 0/1> <NVOR> <NBODY> <NROWS> <NCONTROL> <NDESIGN> <MACH> <BETM> <XYZREF(3)>
//! LVNC <i> <T/F>                  (every vortex)
//! AICS <i> <sum_j AICN(i,j)> <AICN(i,i)>   (every row, summed in j order)
//! AIC <i> <j> <AICN(i,j)>         (every column of the sampled rows)
//! GAM <i> <GAM_U_0(i,1..6)>       (every vortex)
//! GAMD <n> <i> <GAM_U_D(i,1..6,n)> (every control n, every vortex; T080)
//! GAMG <n> <i> <GAM_U_G(i,1..6,n)> (every design variable n, every vortex; T315)
//! STATE <ALFA> <BETA> <VINF(3)> <WROT(3)>    (GAMSUM's flight state, T081)
//! DELCON <n> <DELCON(n)>          (every control)
//! GAMS <i> <GAM(i)> <GAM_U(i,1..6)>         (every vortex)
//! GAMSD <n> <i> <GAM_D(i,n)>      (every control, every vortex)
//! DELDES <n> <DELDES(n)>          (every design variable)
//! GAMSG <n> <i> <GAM_G(i,n)>      (every design variable, every vortex)
//! SRC <l> <SRC(l)> <DBL(1:3,l)>   (every body node slot)
//! VEL <i> <WC(1:3,i)> <WV(1:3,i)>  (VELSUM at that state, T082; every vortex)
//! VSRD <i> <WCSRD(1:3,i)> <WVSRD(1:3,i)>   (every vortex, only with bodies)
//! VELU <n> <i> <WC_U(1:3,i,n)> <WV_U(1:3,i,n)>   (n = 1..6, sampled rows)
//! VELD <n> <i> <WC_D(1:3,i,n)> <WV_D(1:3,i,n)>   (every control, sampled rows)
//! VELG <n> <i> <WC_G(1:3,i,n)> <WV_G(1:3,i,n)>   (every design, sampled rows)
//! GDSTATE <k> <ALFA> <BETA> <VINF(3)> <WROT(3)>   (GDCALC's flight state k, T316)
//! GDD <k> <n> <i> <GAM_D(i,n)>    (GDCALC at state k: every control, every vortex)
//! GDG <k> <n> <i> <GAM_G(i,n)>    (GDCALC at state k: every design, every vortex)
//! FSTRIP <j> <CFSTRP(3)> <CMSTRP(3)> <CLSTRP> <CDSTRP> <CYSTRP>  (AERO at STATE, T317; every strip)
//! FSPAN <j> <CNC> <CL_LSTRP> <CD_LSTRP> <CMC4_LSTRP> <CA_LSTRP> <CN_LSTRP> <CLT_LSTRP>
//!       <CLA_LSTRP> <CMLE_LSTRP>   (strip-local loading, T322; every strip)
//! FSURF <is> <CFSURF(3)> <CMSURF(3)> <CLSURF> <CDSURF> <CYSURF>  (every surface)
//! FSURFL <is> <CF_LSRF(3)> <CM_LSRF(3)> <CL_LSRF> <CD_LSRF>   (surface-local loads, T357)
//! DCP <i> <DCP(i)> <DCP_U(i,1..6)>   (SFFORC's loading, T318; sampled rows)
//! DCPD <n> <i> <DCP_D(i,n)>       (every control, sampled rows)
//! DCPG <n> <i> <DCP_G(i,n)>       (every design, sampled rows)
//! FSTRU <n> <j> <CFST_U(3)> <CMST_U(3)> <CLST_U> <CDST_U> <CYST_U> <CNC_U>
//!                                 (SFFORC's strip sensitivities, T323: n = 1..6, every strip)
//! FSTRD <n> <j> ... / FSTRG <n> <j> ...   (every control / design, every strip)
//! FSURU <n> <is> <CFS_U(3)> <CMS_U(3)> <CLS_U> <CDS_U> <CYS_U>   (n = 1..6, every surface)
//! FSURD <n> <is> ... / FSURG <n> <is> ...   (every control / design, every surface)
//! FBODY <ib> <CFBDY(3)> <CMBDY(3)> <CLBDY> <CDBDY> <CYBDY>   (BDFORC, T324; every body)
//! DCPB <ib> <l> <DCPB(1:3,l)>     (every body segment's first node)
//! FTOT <CFTOT(3)> <CMTOT(3)> <CLTOT> <CDTOT> <CYTOT> <CDVTOT>   (AERO's totals)
//! FTOTU <n> <CFTOT_U(3)> <CMTOT_U(3)> <CLTOT_U> <CDTOT_U> <CYTOT_U>   (n = 1..6)
//! FTOTD <n> ... / FTOTG <n> ...   (every control / design)
//! BTOTU <n> ...                   (BDFORC alone: the bodies' unit sensitivities, n = 1..6)
//! TPRT <j> <RT1> <RT2> <RTC> <NY> <NZ>   (TPFORC's wake trace of strip j, T327)
//! TPV <j> <GAMS> <VY> <VZ> <DWWAKE>       (strip circulation, trace velocity, T328)
//! TPVU <j> <GAMS_U(1:6)> <VY_U(1:6)> <VZ_U(1:6)>   (after each TPV row)
//! TPFF <CLFF> <CYFF> <CDFF> <SPANEF>      (Trefftz-plane totals, T329)
//! TPFFU|TPFFD|TPFFG <n> ...               (their sensitivities: unit, control, design)
//! DCPN <i> <DCP(i)> <DCP_U(i,1..6)>   (SFFORC with the near-field option LNFLD_WV
//!       on, T356; files with bodies only, sampled rows, last)
//! ```
//!
//! The sampled rows are [`solver_rows`]. Other lines are AVL's own messages,
//! kept as text. The parser is strict: every row has its exact field count,
//! rows come in the order above, numbered in order, with the counts the
//! SOLVER line gives.

use crate::DataError;
use crate::geom::Fields;

/// The samples that have a solver dump: Mach 0 without and with a body
/// (`vanilla`, `plane`, `bd`), Mach 0.78 with surfaces that shed no wake
/// (`b737`), and design variables without and with a body and controls
/// (`testdes`, `supra`).
pub const SOLVER_CASES: [&str; 6] = ["vanilla", "plane", "bd", "b737", "testdes", "supra"];

/// The samples with viscous drag (`CDCL` polars) that also have a solver
/// dump (T085). They are not in [`SOLVER_CASES`], whose counts many tests
/// pin.
pub const VISCOUS_CASES: [&str; 2] = ["testcdcl-section", "testcdcl_surface"];

/// More samples with a solver dump (T815, T816, T817): the samples whose
/// first run case AVL solves without trim (T089), up to 1618 vortices.
/// `h`'s side-velocity unit solution is rounding noise (about 1e-20) that
/// only glibc's libm reproduces, and `gap`'s closely stacked wings amplify
/// libm's last-digit differences to about 3e-12 of the peak velocity off
/// glibc; Kaishi's rules for both (T820, 2026-12-12) are
/// [`crate::noise_unit_floor`] and `gap`'s 1e-11 of peak off glibc.
/// The solver checks (AIC, unit solutions, GAMSUM, VELSUM) run on them too;
/// they are kept apart from [`SOLVER_CASES`], whose counts many tests pin.
pub const EXTRA_SOLVER_CASES: [&str; 42] = [
    "btest",
    "btest2",
    "circle",
    "ellip",
    "ellip2",
    "h0",
    "h05",
    "h10",
    "h20",
    "har",
    "hers",
    "hers-zimg05",
    "hers-zsym05",
    "hershey",
    "sample",
    "square",
    "sub",
    "sweeptest",
    "test",
    "vanilla2",
    "wing",
    // T816: 301 to 800 vortices.
    "asond",
    "asondnaca",
    "al",
    "allegro",
    "h03",
    "suprabad",
    "longwing",
    "ow",
    "h6",
    "ttest",
    "ttest0cam",
    // T817: 960 to 1618 vortices (dumps of 2.3 to 6.7 MB).
    "ellipg",
    "d81",
    "supra-big",
    "hers-gp10",
    "d81t",
    // T820, T835: under Kaishi's rules of 2026-12-12.
    "h",
    "gap",
    // T363: vanilla at Mach 0.3, 0.6 and 0.8 ([`MACH_CASES`]).
    "vanilla-m03",
    "vanilla-m06",
    "vanilla-m08",
];

/// T363: copies of vanilla with the header's Mach set to 0.3, 0.6 and
/// 0.8, in `tests/data/machdumps` ([`crate::solver_case_dir`]), so
/// Prandtl-Glauert is checked through the whole solver chain.
pub const MACH_CASES: [&str; 3] = ["vanilla-m03", "vanilla-m06", "vanilla-m08"];

/// The flight state of a solver dump's GAMSUM rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightState {
    /// `ALFA`, radians.
    pub alpha: f64,
    /// `BETA`, radians.
    pub beta: f64,
    /// `VINF`.
    pub vinf: [f64; 3],
    /// `WROT`.
    pub wrot: [f64; 3],
}

/// One sampled velocity row: (row `i`, 1-based; `WC..(1:3, i)`;
/// `WV..(1:3, i)`).
pub type VelRow = (usize, [f64; 3], [f64; 3]);

/// GDCALC's circulation derivatives at one flight state (T316).
#[derive(Debug, Clone, PartialEq)]
pub struct GdcalcState {
    /// The flight state: alpha, beta (radians), `VINF`, `WROT`.
    pub state: FlightState,
    /// `GAM_D(i, n)`: `gam_d[n][i]`.
    pub gam_d: Vec<Vec<f64>>,
    /// `GAM_G(i, n)`: `gam_g[n][i]`.
    pub gam_g: Vec<Vec<f64>>,
}

/// AVL's forces on one strip or surface at the dump's flight state (T317):
/// body-axis force and moment coefficients (moments about `XYZREF`) and
/// the stability-axis lift, drag and side force.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForceRow {
    /// `CFSTRP(1:3)` or `CFSURF(1:3)`.
    pub cf: [f64; 3],
    /// `CMSTRP(1:3)` or `CMSURF(1:3)`.
    pub cm: [f64; 3],
    /// `CLSTRP` or `CLSURF`.
    pub cl: f64,
    /// `CDSTRP` or `CDSURF`.
    pub cd: f64,
    /// `CYSTRP` or `CYSURF`.
    pub cy: f64,
}

/// SFFORC's strip-local loading on one strip (T322), as the FS print and
/// the spanloading plots use it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpanRow {
    /// `CNC`: spanloading, chord times the normal force coefficient.
    pub cnc: f64,
    /// `CL_LSTRP`: lift in the strip's own lift direction.
    pub cl: f64,
    /// `CD_LSTRP`: drag along the freestream.
    pub cd: f64,
    /// `CMC4_LSTRP`: pitching moment about the quarter chord.
    pub cm_c4: f64,
    /// `CA_LSTRP`: axial force in the strip's incidence frame.
    pub ca: f64,
    /// `CN_LSTRP`: normal force in the strip's incidence frame.
    pub cn: f64,
    /// `CLT_LSTRP`: lift referred to the perpendicular velocity.
    pub cl_perp: f64,
    /// `CLA_LSTRP`: lift referred to the total local velocity.
    pub cl_local: f64,
    /// `CMLE_LSTRP`: moment about the leading edge segment.
    pub cm_le: f64,
}

/// One strip's force sensitivity to one variable (T323): `CFST_*`,
/// `CMST_*` (about `XYZREF`), `CLST_*`, `CDST_*`, `CYST_*` and `CNC_*`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DerivRow {
    /// The force: the body-axis force and moment and the stability-axis
    /// lift, drag and side force.
    pub force: ForceRow,
    /// The spanloading `CNC_*`.
    pub cnc: f64,
}

/// SFFORC's surface-local loads on one surface (T357): referred to the
/// surface's own area and mean chord, moments about its root LE point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceLocalRow {
    /// `CF_LSRF(1:3)`.
    pub cf: [f64; 3],
    /// `CM_LSRF(1:3)`.
    pub cm: [f64; 3],
    /// `CL_LSRF`: along the surface's lift direction.
    pub cl: f64,
    /// `CD_LSRF`: along `VINF`.
    pub cd: f64,
}

/// AERO's totals (T324): the force and moment rows plus the viscous
/// drag `CDVTOT`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TotalRow {
    /// `CFTOT`, `CMTOT`, `CLTOT`, `CDTOT`, `CYTOT`.
    pub force: ForceRow,
    /// `CDVTOT`.
    pub cdv: f64,
}

/// AERO again at the dump's second flight state (T353): GDCALC's second
/// state, with the same deflections and design values as the first.
#[derive(Debug, Clone, PartialEq)]
pub struct SecondState {
    /// The flight state: alpha, beta (radians), `VINF`, `WROT`.
    pub state: FlightState,
    /// The strip forces, strips 1, 2, ... in order (as `FSTRIP`).
    pub strips: Vec<ForceRow>,
    /// The totals (as `FTOT`).
    pub total: Option<TotalRow>,
    /// The totals' unit sensitivities (as `FTOTU`), n = 1..6.
    pub total_u: Vec<ForceRow>,
    /// `DCP(i)` and `DCP_U(i, 1..6)` on the sampled rows (as `DCP`).
    pub dcp: Vec<(usize, f64, [f64; 6])>,
    /// `CHINGE(l)` and `CHINGE_U(l, 1..6)`, every control (T822; empty
    /// without controls).
    pub hinge: Vec<(f64, [f64; 6])>,
    /// TPFORC's `CLFF`, `CYFF`, `CDFF`, `SPANEF` (T823).
    pub far_field: Option<FarFieldRow>,
    /// The totals' control sensitivities (as `FTOTD`, T825).
    pub total_d: Vec<ForceRow>,
    /// The totals' design sensitivities (as `FTOTG`).
    pub total_g: Vec<ForceRow>,
    /// Each body's forces (as `FBODY`, T826).
    pub bodies: Vec<ForceRow>,
    /// Each surface's forces (as `FSURF`, T827).
    pub surfaces: Vec<ForceRow>,
    /// Each strip's spanloading and strip-local loads (as `FSPAN`, T828).
    pub span: Vec<SpanRow>,
    /// Each strip's viscous drag `CDV_LSTRP` (T829; 0 without a polar).
    pub strip_cdv: Vec<f64>,
    /// Each surface's viscous drag `CDVSURF`.
    pub surface_cdv: Vec<f64>,
    /// The totals at the same state with `CDREF = 0.02` (`S3TOT`, T830).
    pub cdref_total: Option<TotalRow>,
    /// Their unit sensitivities (`S3TOTU`).
    pub cdref_total_u: Vec<ForceRow>,
    /// The totals at a third state (alpha 15 deg, beta -10 deg, `WROT` =
    /// (0.2, -0.15, 0.1), no `CDREF`; `S4TOT`, T832).
    pub third_total: Option<TotalRow>,
    /// Their unit sensitivities (`S4TOTU`).
    pub third_total_u: Vec<ForceRow>,
}

/// The rows after `S2STATE`, in order.
const S2_KEYS: [&str; 17] = [
    "S2STRIP", "S2TOT", "S2TOTU", "S2DCP", "S2HINGE", "S2TPFF", "S2TOTD", "S2TOTG", "S2FBODY",
    "S2SURF", "S2SPAN", "S2CDV", "S2CDVS", "S3TOT", "S3TOTU", "S4TOT", "S4TOTU",
];

impl SecondState {
    /// The rows read of each [`S2_KEYS`] kind.
    fn counts(&self) -> [usize; 17] {
        [
            self.strips.len(),
            usize::from(self.total.is_some()),
            self.total_u.len(),
            self.dcp.len(),
            self.hinge.len(),
            usize::from(self.far_field.is_some()),
            self.total_d.len(),
            self.total_g.len(),
            self.bodies.len(),
            self.surfaces.len(),
            self.span.len(),
            self.strip_cdv.len(),
            self.surface_cdv.len(),
            usize::from(self.cdref_total.is_some()),
            self.cdref_total_u.len(),
            usize::from(self.third_total.is_some()),
            self.third_total_u.len(),
        ]
    }
}

/// The rows a complete second state has of each [`S2_KEYS`] kind.
fn second_full(d: &SolverDump, sampled: usize) -> [usize; 17] {
    [
        d.strip_forces.len(),
        1,
        6,
        sampled,
        d.ncontrol,
        1,
        d.ncontrol,
        d.ndesign,
        d.nbody,
        d.surface_forces.len(),
        d.strip_forces.len(),
        d.strip_forces.len(),
        d.surface_forces.len(),
        1,
        6,
        1,
        6,
    ]
}

/// TPFORC's wake trace of one strip (T327): its last vortex's bound-leg
/// ends and control point in PGMAT's axes (alpha = beta = 0), and the
/// Trefftz-plane normal of the trace.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceRow {
    /// `RT1(1:3, j)`.
    pub rt1: [f64; 3],
    /// `RT2(1:3, j)`.
    pub rt2: [f64; 3],
    /// `RTC(1:3, j)`.
    pub rtc: [f64; 3],
    /// `NY = -DZT / DST`.
    pub ny: f64,
    /// `NZ = DYT / DST`.
    pub nz: f64,
}

/// TPFORC's strip circulation and the wake's crossflow velocity at the
/// strip's trace centre (T328), with their unit sensitivities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TraceVelRow {
    /// `GAMS(j)`.
    pub gams: f64,
    /// `VY`.
    pub vy: f64,
    /// `VZ`.
    pub vz: f64,
    /// `DWWAKE(j)`, from AERO's own TPFORC call.
    pub dwwake: f64,
    /// `GAMS_U(j, 1:6)`.
    pub gams_u: [f64; 6],
    /// `VY_U(1:6)`.
    pub vy_u: [f64; 6],
    /// `VZ_U(1:6)`.
    pub vz_u: [f64; 6],
}

/// TPFORC's far-field totals or one of their sensitivities (T329).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FarFieldRow {
    /// `CLFF`.
    pub cl: f64,
    /// `CYFF`.
    pub cy: f64,
    /// `CDFF`.
    pub cd: f64,
    /// `SPANEF`.
    pub spanef: f64,
}

/// One solver dump.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SolverDump {
    /// Vortex count (`NVOR`): the AIC matrix is `nvor` by `nvor`.
    pub nvor: usize,
    /// Body count (`NBODY`).
    pub nbody: usize,
    /// Control variable count (`NCONTROL`).
    pub ncontrol: usize,
    /// Design variable count (`NDESIGN`).
    pub ndesign: usize,
    /// Mach number (`MACH`, the file's `MACH0`).
    pub mach: f64,
    /// Prandtl-Glauert factor `BETM = sqrt(1 - MACH^2)`.
    pub betm: f64,
    /// Moment reference point (`XYZREF`, the file's `XYZREF0`).
    pub xyzref: [f64; 3],
    /// `LVNC(i)`: true if control point `i` has a V.n equation, false for
    /// the trailing-edge row of a strip on a surface that sheds no wake.
    pub lvnc: Vec<bool>,
    /// Each row's sum `AICN(i,1) + ... + AICN(i,NVOR)`, added in order.
    pub row_sums: Vec<f64>,
    /// The diagonal `AICN(i,i)`.
    pub diagonal: Vec<f64>,
    /// The sampled rows: (row, its `nvor` values), rows in [`solver_rows`]
    /// order (1-based).
    pub rows: Vec<(usize, Vec<f64>)>,
    /// `GAM_U_0(i, 1..6)`: circulations for unit u, v, w and unit p, q, r.
    pub gam: Vec<[f64; 6]>,
    /// `GAM_U_D(i, 1..6, n)`: `gam_d[n][i]`, the unit solutions' derivatives
    /// with respect to control variable `n` (0-based here).
    pub gam_d: Vec<Vec<[f64; 6]>>,
    /// `GAM_U_G(i, 1..6, n)`: `gam_g[n][i]`, the unit solutions' derivatives
    /// with respect to design variable `n` (0-based here).
    pub gam_g: Vec<Vec<[f64; 6]>>,
    /// GAMSUM's flight state: alpha, beta (radians), `VINF`, `WROT`.
    pub state: Option<FlightState>,
    /// `DELCON(n)` at that state.
    pub delcon: Vec<f64>,
    /// `GAM(i)` and `GAM_U(i, 1..6)` at that state.
    pub gam_state: Vec<(f64, [f64; 6])>,
    /// `GAM_D(i, n)` at that state: `gam_d_state[n][i]`.
    pub gam_d_state: Vec<Vec<f64>>,
    /// `DELDES(n)` at that state.
    pub deldes: Vec<f64>,
    /// `GAM_G(i, n)` at that state: `gam_g_state[n][i]`.
    pub gam_g_state: Vec<Vec<f64>>,
    /// `SRC(l)` and `DBL(1:3, l)` of every body node slot at that state.
    pub src: Vec<(f64, [f64; 3])>,
    /// VELSUM at that state: `WC(1:3, i)` and `WV(1:3, i)`.
    pub vel: Vec<([f64; 3], [f64; 3])>,
    /// `WCSRD(1:3, i)` and `WVSRD(1:3, i)` (empty without bodies).
    pub vel_bodies: Vec<([f64; 3], [f64; 3])>,
    /// `WC_U`, `WV_U` on the sampled rows: `vel_u[n]` for unit `n`
    /// (0-based), each entry (row, WC, WV) with the row 1-based.
    pub vel_u: Vec<Vec<VelRow>>,
    /// `WC_D`, `WV_D` on the sampled rows, per control variable.
    pub vel_d: Vec<Vec<VelRow>>,
    /// `WC_G`, `WV_G` on the sampled rows, per design variable.
    pub vel_g: Vec<Vec<VelRow>>,
    /// GDCALC at the flight states `GDSTATE` 1, 2, ... (after the VELSUM
    /// rows).
    pub gdcalc: Vec<GdcalcState>,
    /// AERO's strip forces at the GAMSUM state, strips 1, 2, ... in order.
    pub strip_forces: Vec<ForceRow>,
    /// SFFORC's strip-local loading, strips 1, 2, ... in order (empty in
    /// dumps from before T322).
    pub strip_span: Vec<SpanRow>,
    /// AERO's surface forces at that state.
    pub surface_forces: Vec<ForceRow>,
    /// SFFORC's surface-local loads, surfaces 1, 2, ... (empty in dumps
    /// from before T357).
    pub surface_local: Vec<SurfaceLocalRow>,
    /// SFFORC's `DCP(i)` and `DCP_U(i, 1..6)` on the sampled rows `i`
    /// (1-based).
    pub dcp: Vec<(usize, f64, [f64; 6])>,
    /// SFFORC's `DCP(i)` and `DCP_U(i, 1..6)` with the near-field option
    /// `LNFLD_WV` on (T356; files with bodies only, empty otherwise).
    pub dcp_near: Vec<(usize, f64, [f64; 6])>,
    /// `DCP_D(i, n)` on the sampled rows: `dcp_d[n]` holds (row, value).
    pub dcp_d: Vec<Vec<(usize, f64)>>,
    /// `DCP_G(i, n)` on the sampled rows.
    pub dcp_g: Vec<Vec<(usize, f64)>>,
    /// SFFORC's strip sensitivities to the six unit components:
    /// `strip_u[n][j]` (T323; empty in older dumps).
    pub strip_u: Vec<Vec<DerivRow>>,
    /// Strip sensitivities to each control variable.
    pub strip_d: Vec<Vec<DerivRow>>,
    /// Strip sensitivities to each design variable.
    pub strip_g: Vec<Vec<DerivRow>>,
    /// Surface sensitivities to the six unit components: `surface_u[n][is]`.
    pub surface_u: Vec<Vec<ForceRow>>,
    /// Surface sensitivities to each control variable.
    pub surface_d: Vec<Vec<ForceRow>>,
    /// Surface sensitivities to each design variable.
    pub surface_g: Vec<Vec<ForceRow>>,
    /// BDFORC's per-body force and moment (T324; empty without bodies or
    /// in older dumps).
    pub body_forces: Vec<ForceRow>,
    /// BDFORC's `DCPB(1:3, l)`: (body, node `l`, 1-based, value) for the
    /// first node of every body segment.
    pub body_dcp: Vec<(usize, usize, [f64; 3])>,
    /// AERO's totals (None in older dumps).
    pub total: Option<TotalRow>,
    /// AERO's total sensitivities to the six unit components.
    pub total_u: Vec<ForceRow>,
    /// AERO's total sensitivities to each control variable.
    pub total_d: Vec<ForceRow>,
    /// AERO's total sensitivities to each design variable.
    pub total_g: Vec<ForceRow>,
    /// BDFORC alone: the bodies' unit sensitivities summed in body order.
    pub body_total_u: Vec<ForceRow>,
    /// TPFORC's wake trace, strips 1, 2, ... (empty in dumps from before
    /// T327).
    pub trefftz_trace: Vec<TraceRow>,
    /// TPFORC's strip circulations and trace velocities, strips 1, 2, ...
    /// (empty in dumps from before T328).
    pub trefftz_vel: Vec<TraceVelRow>,
    /// The number of `TPVU` rows read (one after each `TPV` row).
    trefftz_vel_u: usize,
    /// TPFORC's far-field totals (None in dumps from before T329).
    pub far_field: Option<FarFieldRow>,
    /// Their sensitivities to the six unit components.
    pub far_field_u: Vec<FarFieldRow>,
    /// Their sensitivities to each control variable.
    pub far_field_d: Vec<FarFieldRow>,
    /// Their sensitivities to each design variable.
    pub far_field_g: Vec<FarFieldRow>,
    /// SFFORC's hinge moments `CHINGE(l)` and `CHINGE_U(l, 1..6)`, every
    /// control l (empty in dumps from before T099).
    pub hinge: Vec<(f64, [f64; 6])>,
    /// `CHINGE_D(l, n)`: `hinge_d[l][n]`.
    pub hinge_d: Vec<Vec<f64>>,
    /// `CHINGE_G(l, n)`: `hinge_g[l][n]`.
    pub hinge_g: Vec<Vec<f64>>,
    /// AERO at the second flight state (T353; None in older dumps).
    pub second: Option<SecondState>,
    /// AVL's own messages.
    pub messages: Vec<String>,
    /// Every line that is not a row (the `#` comments and AVL's messages),
    /// with the number of row lines before it, so
    /// [`crate::write_solver`] puts them back in place (T838).
    pub other_lines: Vec<(usize, String)>,
}

/// The rows a dump prints in full (1-based): all rows when `nvor <= 100`,
/// else rows 1, 1 + K, 1 + 2K, ... and `nvor`, with K = (nvor + 39) / 40.
pub fn solver_rows(nvor: usize) -> Vec<usize> {
    // (NVOR + 39) / 40 in the Fortran.
    let k = nvor.div_ceil(40);
    (1..=nvor)
        .filter(|&i| nvor <= 100 || (i - 1) % k == 0 || i == nvor)
        .collect()
}

/// Load `reference/outputs/<case>/solver.txt`.
pub fn reference_solver(case: &str) -> Result<SolverDump, DataError> {
    let path = crate::outputs_dir().join(case).join("solver.txt");
    let bytes = std::fs::read(&path).map_err(|e| DataError(format!("{}: {e}", path.display())))?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    parse_solver(&text).map_err(|e| DataError(format!("{}: {}", path.display(), e.0)))
}

/// Every row key of a solver dump, in the order the rows come (described
/// in `docs/solver-dump.md`).
#[must_use]
pub fn solver_keys() -> &'static [&'static str] {
    &KEYS
}

const KEYS: [&str; 71] = [
    "SOLVER", "LVNC", "AICS", "AIC", "GAM", "GAMD", "GAMG", "STATE", "DELCON", "GAMS", "GAMSD",
    "DELDES", "GAMSG", "SRC", "VEL", "VSRD", "VELU", "VELD", "VELG", "GDSTATE", "GDD", "GDG",
    "FSTRIP", "FSPAN", "FSURF", "FSURFL", "DCP", "DCPD", "DCPG", "FSTRU", "FSTRD", "FSTRG",
    "FSURU", "FSURD", "FSURG", "FBODY", "DCPB", "FTOT", "FTOTU", "FTOTD", "FTOTG", "BTOTU", "TPRT",
    "TPV", "TPVU", "TPFF", "TPFFU", "TPFFD", "TPFFG", "HINGE", "HINGED", "HINGEG", "DCPN",
    "S2STATE", "S2STRIP", "S2TOT", "S2TOTU", "S2DCP", "S2HINGE", "S2TPFF", "S2TOTD", "S2TOTG",
    "S2FBODY", "S2SURF", "S2SPAN", "S2CDV", "S2CDVS", "S3TOT", "S3TOTU", "S4TOT", "S4TOTU",
];

/// The body and total rows after the sensitivity rows (T324), then the
/// Trefftz-plane rows (T327), then the hinge moments (T099), the
/// near-field loading (T356) and the second state (T353).
const TAIL_KEYS: [&str; 36] = [
    "FBODY", "DCPB", "FTOT", "FTOTU", "FTOTD", "FTOTG", "BTOTU", "TPRT", "TPV", "TPVU", "TPFF",
    "TPFFU", "TPFFD", "TPFFG", "HINGE", "HINGED", "HINGEG", "DCPN", "S2STATE", "S2STRIP", "S2TOT",
    "S2TOTU", "S2DCP", "S2HINGE", "S2TPFF", "S2TOTD", "S2TOTG", "S2FBODY", "S2SURF", "S2SPAN",
    "S2CDV", "S2CDVS", "S3TOT", "S3TOTU", "S4TOT", "S4TOTU",
];

/// The sensitivity rows after the DCP rows (T323).
const DERIV_KEYS: [&str; 6] = ["FSTRU", "FSTRD", "FSTRG", "FSURU", "FSURD", "FSURG"];

/// Read the `<n> <i>` of a per-variable row on the sampled rows `rows`
/// (variables `1..=count` in order, each with every sampled row) and open
/// variable `n`'s list at its first row. Returns `i`.
fn sampled_index<T>(
    f: &mut Fields,
    table: &mut Vec<Vec<T>>,
    count: usize,
    rows: &[usize],
    what: &str,
) -> Result<usize, DataError> {
    let c = f.int()?;
    let (want_c, want_i) = match table.last() {
        Some(v) if v.len() < rows.len() => (table.len(), rows[v.len()]),
        _ => (table.len() + 1, rows[0]),
    };
    if c != want_c || c > count {
        return Err(f.err(&format!("{what} {c}, expected {want_c}")));
    }
    f.index(want_i)?;
    if want_i == rows[0] && table.last().is_none_or(|v| v.len() == rows.len()) {
        table.push(Vec::with_capacity(rows.len()));
    }
    Ok(want_i)
}

/// The sensitivity rows read and expected: FSTRU, FSTRD, FSTRG, FSURU,
/// FSURD, FSURG.
fn deriv_counts(d: &SolverDump) -> ([usize; 6], [usize; 6]) {
    let (ns, nf) = (d.strip_forces.len(), d.surface_forces.len());
    let (nc, ng) = (d.ncontrol, d.ndesign);
    let got = [
        entries(&d.strip_u),
        entries(&d.strip_d),
        entries(&d.strip_g),
        entries(&d.surface_u),
        entries(&d.surface_d),
        entries(&d.surface_g),
    ];
    (got, [6 * ns, nc * ns, ng * ns, 6 * nf, nc * nf, ng * nf])
}

/// The nine reals of an FSTRIP or FSURF row.
fn force_row(f: &mut Fields) -> Result<ForceRow, DataError> {
    Ok(ForceRow {
        cf: f.vec3()?,
        cm: f.vec3()?,
        cl: f.real()?,
        cd: f.real()?,
        cy: f.real()?,
    })
}

/// The two velocities of a VELSUM row.
fn two_vec(f: &mut Fields) -> Result<([f64; 3], [f64; 3]), DataError> {
    Ok((f.vec3()?, f.vec3()?))
}

/// The number of entries of a per-variable, per-vortex table.
fn entries<T>(table: &[Vec<T>]) -> usize {
    table.iter().map(Vec::len).sum()
}

/// Read the `<n> <i>` of a per-variable, per-vortex row (variables
/// `1..=count` in order, each with vortices `1..=nvor`) and open variable
/// `n`'s list when `i` is 1. `what` names the variable kind in errors.
fn nested_index<T>(
    f: &mut Fields,
    table: &mut Vec<Vec<T>>,
    count: usize,
    nvor: usize,
    what: &str,
) -> Result<(), DataError> {
    let c = f.int()?;
    let (want_c, want_i) = match table.last() {
        Some(v) if v.len() < nvor => (table.len(), v.len() + 1),
        _ => (table.len() + 1, 1),
    };
    if c != want_c || c > count {
        return Err(f.err(&format!("{what} {c}, expected {want_c}")));
    }
    f.index(want_i)?;
    if want_i == 1 {
        table.push(Vec::with_capacity(nvor));
    }
    Ok(())
}

/// The six reals of a unit-solution row.
fn six(f: &mut Fields) -> Result<[f64; 6], DataError> {
    let mut g = [0.0; 6];
    for v in &mut g {
        *v = f.real()?;
    }
    Ok(g)
}

/// Parse a solver dump (see the module docs). A dump of a file AVL stopped
/// on (`SOLVER 1`) is an error.
pub fn parse_solver(text: &str) -> Result<SolverDump, DataError> {
    let mut d = SolverDump::default();
    let mut header = false;
    let mut nrows = 0;
    let mut want_rows: Vec<usize> = Vec::new();
    // Index into want_rows and the next column of the row being read.
    let (mut row, mut col) = (0, 0);
    // Row lines read so far (for `other_lines`).
    let mut row_lines = 0;
    for (k, raw) in text.lines().enumerate() {
        let line = k + 1;
        if raw.starts_with('#') {
            d.other_lines.push((row_lines, raw.to_string()));
            continue;
        }
        let (key, rest) = raw.split_once(' ').unwrap_or((raw, ""));
        if !KEYS.contains(&key) {
            d.messages.push(raw.to_string());
            d.other_lines.push((row_lines, raw.to_string()));
            continue;
        }
        row_lines += 1;
        let mut f = Fields {
            line,
            key,
            rest: rest.split_whitespace(),
        };
        if key == "SOLVER" {
            if header {
                return Err(f.err("a second SOLVER row"));
            }
            match f.word()? {
                "0" => {}
                "1" => return Err(f.err("AVL stopped on the file")),
                w => return Err(f.err(&format!("error flag '{w}'"))),
            }
            d.nvor = f.int()?;
            d.nbody = f.int()?;
            nrows = f.int()?;
            d.ncontrol = f.int()?;
            d.ndesign = f.int()?;
            d.mach = f.real()?;
            d.betm = f.real()?;
            d.xyzref = f.vec3()?;
            f.end()?;
            want_rows = solver_rows(d.nvor);
            if nrows != want_rows.len() {
                return Err(DataError(format!(
                    "line {line}: SOLVER row: {nrows} rows, expected {}",
                    want_rows.len()
                )));
            }
            header = true;
            continue;
        }
        if !header {
            return Err(f.err("before the SOLVER row"));
        }
        let n = d.nvor;
        let tail_started = !d.body_forces.is_empty() || !d.body_dcp.is_empty() || d.total.is_some();
        if tail_started && !TAIL_KEYS.contains(&key) {
            return Err(f.err("after the FBODY and FTOT rows"));
        }
        if d.second.is_some() && !["S2", "S3", "S4"].iter().any(|p| key.starts_with(p)) {
            return Err(f.err("after the S2STATE row"));
        }
        if !d.strip_u.is_empty() && !DERIV_KEYS.contains(&key) && !TAIL_KEYS.contains(&key) {
            return Err(f.err("after the FSTRU rows"));
        }
        if !d.dcp.is_empty()
            && !matches!(key, "DCP" | "DCPD" | "DCPG")
            && !DERIV_KEYS.contains(&key)
            && !TAIL_KEYS.contains(&key)
        {
            return Err(f.err("after the DCP rows"));
        }
        if !d.strip_forces.is_empty()
            && !matches!(
                key,
                "FSTRIP" | "FSPAN" | "FSURF" | "FSURFL" | "DCP" | "DCPD" | "DCPG"
            )
            && !DERIV_KEYS.contains(&key)
            && !TAIL_KEYS.contains(&key)
        {
            return Err(f.err("after the FSTRIP rows"));
        }
        if !d.gdcalc.is_empty()
            && !matches!(
                key,
                "GDSTATE"
                    | "GDD"
                    | "GDG"
                    | "FSTRIP"
                    | "FSPAN"
                    | "FSURF"
                    | "FSURFL"
                    | "DCP"
                    | "DCPD"
                    | "DCPG"
            )
            && !DERIV_KEYS.contains(&key)
            && !TAIL_KEYS.contains(&key)
        {
            return Err(f.err("after the GDSTATE rows"));
        }
        // Rows come in key order: LVNC, AICS, AIC, GAM.
        let order = |done: bool, what: &str| -> Result<(), DataError> {
            if done {
                Ok(())
            } else {
                Err(DataError(format!("line {line}: {key} row before {what}")))
            }
        };
        match key {
            "LVNC" => {
                if !d.row_sums.is_empty() {
                    return Err(f.err("after the AICS rows"));
                }
                if d.lvnc.len() == n {
                    return Err(f.err(&format!("more than {n} rows")));
                }
                f.index(d.lvnc.len() + 1)?;
                d.lvnc.push(f.flag()?);
            }
            "AICS" => {
                order(d.lvnc.len() == n, "every LVNC row")?;
                if !d.rows.is_empty() {
                    return Err(f.err("after the AIC rows"));
                }
                if d.row_sums.len() == n {
                    return Err(f.err(&format!("more than {n} rows")));
                }
                f.index(d.row_sums.len() + 1)?;
                d.row_sums.push(f.real()?);
                d.diagonal.push(f.real()?);
            }
            "AIC" => {
                order(d.row_sums.len() == n, "every AICS row")?;
                if !d.gam.is_empty() {
                    return Err(f.err("after the GAM rows"));
                }
                let Some(&want) = want_rows.get(row) else {
                    return Err(f.err(&format!("more than {nrows} sampled rows")));
                };
                let i = f.int()?;
                if i != want {
                    return Err(f.err(&format!("row {i}, expected {want}")));
                }
                f.index(col + 1)?;
                if col == 0 {
                    d.rows.push((i, Vec::with_capacity(n)));
                }
                d.rows.last_mut().unwrap().1.push(f.real()?);
                col += 1;
                if col == n {
                    (row, col) = (row + 1, 0);
                }
            }
            "STATE" => {
                order(
                    d.gam.len() == n && entries(&d.gam_d) == d.ncontrol * n,
                    "every GAMD row",
                )?;
                order(entries(&d.gam_g) == d.ndesign * n, "every GAMG row")?;
                if d.state.is_some() {
                    return Err(f.err("a second STATE row"));
                }
                d.state = Some(FlightState {
                    alpha: f.real()?,
                    beta: f.real()?,
                    vinf: f.vec3()?,
                    wrot: f.vec3()?,
                });
            }
            "DELCON" => {
                order(d.state.is_some(), "the STATE row")?;
                if !d.gam_state.is_empty() || d.delcon.len() == d.ncontrol {
                    return Err(f.err("out of place"));
                }
                f.index(d.delcon.len() + 1)?;
                d.delcon.push(f.real()?);
            }
            "GAMS" => {
                order(
                    d.state.is_some() && d.delcon.len() == d.ncontrol,
                    "every DELCON row",
                )?;
                if !d.gam_d_state.is_empty() || d.gam_state.len() == n {
                    return Err(f.err("out of place"));
                }
                f.index(d.gam_state.len() + 1)?;
                let g = f.real()?;
                let mut u = [0.0; 6];
                for v in &mut u {
                    *v = f.real()?;
                }
                d.gam_state.push((g, u));
            }
            "GAMSD" => {
                order(d.gam_state.len() == n, "every GAMS row")?;
                if !d.deldes.is_empty() || !d.src.is_empty() {
                    return Err(f.err("out of place"));
                }
                nested_index(&mut f, &mut d.gam_d_state, d.ncontrol, n, "control")?;
                d.gam_d_state.last_mut().unwrap().push(f.real()?);
            }
            "DELDES" => {
                order(
                    d.gam_state.len() == n && entries(&d.gam_d_state) == d.ncontrol * n,
                    "every GAMSD row",
                )?;
                if !d.gam_g_state.is_empty() || d.deldes.len() == d.ndesign {
                    return Err(f.err("out of place"));
                }
                f.index(d.deldes.len() + 1)?;
                d.deldes.push(f.real()?);
            }
            "GAMSG" => {
                order(
                    d.gam_state.len() == n && d.deldes.len() == d.ndesign,
                    "every DELDES row",
                )?;
                if !d.src.is_empty() {
                    return Err(f.err("out of place"));
                }
                nested_index(&mut f, &mut d.gam_g_state, d.ndesign, n, "design")?;
                d.gam_g_state.last_mut().unwrap().push(f.real()?);
            }
            "SRC" => {
                order(
                    d.gam_state.len() == n && entries(&d.gam_d_state) == d.ncontrol * n,
                    "every GAMSD row",
                )?;
                order(
                    d.deldes.len() == d.ndesign && entries(&d.gam_g_state) == d.ndesign * n,
                    "every GAMSG row",
                )?;
                if !d.vel.is_empty() {
                    return Err(f.err("out of place"));
                }
                f.index(d.src.len() + 1)?;
                let v = f.real()?;
                d.src.push((v, f.vec3()?));
            }
            "VEL" => {
                order(
                    d.gam_state.len() == n
                        && entries(&d.gam_d_state) == d.ncontrol * n
                        && entries(&d.gam_g_state) == d.ndesign * n,
                    "every GAMSG row",
                )?;
                if !d.vel_bodies.is_empty() || !d.vel_u.is_empty() || d.vel.len() == n {
                    return Err(f.err("out of place"));
                }
                f.index(d.vel.len() + 1)?;
                d.vel.push(two_vec(&mut f)?);
            }
            "VSRD" => {
                order(d.vel.len() == n, "every VEL row")?;
                if d.nbody == 0 {
                    return Err(f.err("without bodies"));
                }
                if !d.vel_u.is_empty() || d.vel_bodies.len() == n {
                    return Err(f.err("out of place"));
                }
                f.index(d.vel_bodies.len() + 1)?;
                d.vel_bodies.push(two_vec(&mut f)?);
            }
            "VELU" => {
                order(d.vel.len() == n, "every VEL row")?;
                order(d.nbody == 0 || d.vel_bodies.len() == n, "every VSRD row")?;
                if !d.vel_d.is_empty() {
                    return Err(f.err("out of place"));
                }
                let i = sampled_index(&mut f, &mut d.vel_u, 6, &want_rows, "unit")?;
                let (c, v) = two_vec(&mut f)?;
                d.vel_u.last_mut().unwrap().push((i, c, v));
            }
            "VELD" => {
                order(entries(&d.vel_u) == 6 * want_rows.len(), "every VELU row")?;
                if !d.vel_g.is_empty() {
                    return Err(f.err("out of place"));
                }
                let i = sampled_index(&mut f, &mut d.vel_d, d.ncontrol, &want_rows, "control")?;
                let (c, v) = two_vec(&mut f)?;
                d.vel_d.last_mut().unwrap().push((i, c, v));
            }
            "VELG" => {
                order(entries(&d.vel_u) == 6 * want_rows.len(), "every VELU row")?;
                order(
                    entries(&d.vel_d) == d.ncontrol * want_rows.len(),
                    "every VELD row",
                )?;
                let i = sampled_index(&mut f, &mut d.vel_g, d.ndesign, &want_rows, "design")?;
                let (c, v) = two_vec(&mut f)?;
                d.vel_g.last_mut().unwrap().push((i, c, v));
            }
            "GDSTATE" => {
                let rows = want_rows.len();
                order(
                    d.state.is_some()
                        && d.vel.len() == n
                        && entries(&d.vel_u) == 6 * rows
                        && entries(&d.vel_d) == d.ncontrol * rows
                        && entries(&d.vel_g) == d.ndesign * rows,
                    "every VELG row",
                )?;
                if let Some(g) = d.gdcalc.last() {
                    order(entries(&g.gam_d) == d.ncontrol * n, "every GDD row")?;
                    order(entries(&g.gam_g) == d.ndesign * n, "every GDG row")?;
                }
                f.index(d.gdcalc.len() + 1)?;
                d.gdcalc.push(GdcalcState {
                    state: FlightState {
                        alpha: f.real()?,
                        beta: f.real()?,
                        vinf: f.vec3()?,
                        wrot: f.vec3()?,
                    },
                    gam_d: Vec::new(),
                    gam_g: Vec::new(),
                });
            }
            "FSTRIP" => {
                let rows = want_rows.len();
                order(
                    d.state.is_some()
                        && entries(&d.vel_u) == 6 * rows
                        && entries(&d.vel_d) == d.ncontrol * rows
                        && entries(&d.vel_g) == d.ndesign * rows,
                    "every VELG row",
                )?;
                if let Some(g) = d.gdcalc.last() {
                    order(entries(&g.gam_g) == d.ndesign * n, "every GDG row")?;
                }
                if !d.surface_forces.is_empty() || !d.strip_span.is_empty() {
                    return Err(f.err("out of place"));
                }
                f.index(d.strip_forces.len() + 1)?;
                d.strip_forces.push(force_row(&mut f)?);
            }
            "FSPAN" => {
                order(!d.strip_forces.is_empty(), "the FSTRIP rows")?;
                if !d.surface_forces.is_empty() {
                    return Err(f.err("out of place"));
                }
                f.index(d.strip_span.len() + 1)?;
                d.strip_span.push(SpanRow {
                    cnc: f.real()?,
                    cl: f.real()?,
                    cd: f.real()?,
                    cm_c4: f.real()?,
                    ca: f.real()?,
                    cn: f.real()?,
                    cl_perp: f.real()?,
                    cl_local: f.real()?,
                    cm_le: f.real()?,
                });
            }
            "DCP" => {
                order(!d.surface_forces.is_empty(), "the FSURF rows")?;
                let Some(&want) = want_rows.get(d.dcp.len()) else {
                    return Err(f.err(&format!("more than {} sampled rows", want_rows.len())));
                };
                f.index(want)?;
                let v = f.real()?;
                d.dcp.push((want, v, six(&mut f)?));
            }
            "DCPD" => {
                order(d.dcp.len() == want_rows.len(), "every DCP row")?;
                if !d.dcp_g.is_empty() {
                    return Err(f.err("out of place"));
                }
                let i = sampled_index(&mut f, &mut d.dcp_d, d.ncontrol, &want_rows, "control")?;
                let v = f.real()?;
                d.dcp_d.last_mut().unwrap().push((i, v));
            }
            "DCPG" => {
                order(d.dcp.len() == want_rows.len(), "every DCP row")?;
                order(
                    entries(&d.dcp_d) == d.ncontrol * want_rows.len(),
                    "every DCPD row",
                )?;
                let i = sampled_index(&mut f, &mut d.dcp_g, d.ndesign, &want_rows, "design")?;
                let v = f.real()?;
                d.dcp_g.last_mut().unwrap().push((i, v));
            }
            "FSTRU" | "FSTRD" | "FSTRG" | "FSURU" | "FSURD" | "FSURG" => {
                let rows = want_rows.len();
                order(
                    d.dcp.len() == rows
                        && entries(&d.dcp_d) == d.ncontrol * rows
                        && entries(&d.dcp_g) == d.ndesign * rows,
                    "every DCPG row",
                )?;
                let (ns, nf) = (d.strip_forces.len(), d.surface_forces.len());
                let k = DERIV_KEYS.iter().position(|&x| x == key).unwrap();
                let counts = [6, d.ncontrol, d.ndesign, 6, d.ncontrol, d.ndesign];
                let lens = [ns, ns, ns, nf, nf, nf];
                let done = [
                    entries(&d.strip_u),
                    entries(&d.strip_d),
                    entries(&d.strip_g),
                    entries(&d.surface_u),
                    entries(&d.surface_d),
                    entries(&d.surface_g),
                ];
                for p in 0..k {
                    order(
                        done[p] == counts[p] * lens[p],
                        &format!("every {} row", DERIV_KEYS[p]),
                    )?;
                }
                if done[k + 1..].iter().any(|&c| c > 0) {
                    return Err(f.err("out of place"));
                }
                let what = ["unit", "control", "design"][k % 3];
                if k < 3 {
                    let t = match k {
                        0 => &mut d.strip_u,
                        1 => &mut d.strip_d,
                        _ => &mut d.strip_g,
                    };
                    nested_index(&mut f, t, counts[k], ns, what)?;
                    let force = force_row(&mut f)?;
                    let cnc = f.real()?;
                    t.last_mut().unwrap().push(DerivRow { force, cnc });
                } else {
                    let t = match k {
                        3 => &mut d.surface_u,
                        4 => &mut d.surface_d,
                        _ => &mut d.surface_g,
                    };
                    nested_index(&mut f, t, counts[k], nf, what)?;
                    let row = force_row(&mut f)?;
                    t.last_mut().unwrap().push(row);
                }
            }
            "FBODY" | "DCPB" | "FTOT" | "FTOTU" | "FTOTD" | "FTOTG" | "BTOTU" => {
                let (got, want) = deriv_counts(&d);
                order(!d.strip_u.is_empty() && got == want, "every FSURG row")?;
                let k = TAIL_KEYS.iter().position(|&x| x == key).unwrap();
                let done = [
                    d.body_forces.len(),
                    d.body_dcp.len(),
                    usize::from(d.total.is_some()),
                    d.total_u.len(),
                    d.total_d.len(),
                    d.total_g.len(),
                    d.body_total_u.len(),
                ];
                let full = [
                    d.nbody,
                    usize::MAX,
                    1,
                    6,
                    d.ncontrol,
                    d.ndesign,
                    if d.nbody > 0 { 6 } else { 0 },
                ];
                for p in 0..k {
                    let complete = if p == 1 {
                        (d.nbody == 0) == (done[1] == 0)
                    } else {
                        done[p] == full[p]
                    };
                    order(complete, &format!("every {} row", TAIL_KEYS[p]))?;
                }
                if done[k + 1..].iter().any(|&c| c > 0) || !d.trefftz_trace.is_empty() {
                    return Err(f.err("out of place"));
                }
                if done[k] >= full[k] {
                    return Err(f.err(&format!("more than {} rows", full[k])));
                }
                match key {
                    "FTOT" => {
                        d.total = Some(TotalRow {
                            force: force_row(&mut f)?,
                            cdv: f.real()?,
                        });
                    }
                    "DCPB" => {
                        let ib = f.int()?;
                        let last = d.body_dcp.last().map_or((1, 0), |&(b, l, _)| (b, l));
                        if ib < last.0 || ib > d.nbody {
                            return Err(
                                f.err(&format!("body {ib}, expected {} to {}", last.0, d.nbody))
                            );
                        }
                        let l = f.int()?;
                        if l <= last.1 {
                            return Err(f.err(&format!("node {l} after node {}", last.1)));
                        }
                        d.body_dcp.push((ib, l, f.vec3()?));
                    }
                    _ => {
                        f.index(done[k] + 1)?;
                        let row = force_row(&mut f)?;
                        match key {
                            "FBODY" => d.body_forces.push(row),
                            "FTOTU" => d.total_u.push(row),
                            "FTOTD" => d.total_d.push(row),
                            "FTOTG" => d.total_g.push(row),
                            _ => d.body_total_u.push(row),
                        }
                    }
                }
            }
            "TPRT" => {
                let tail = d.total.is_some()
                    && d.total_g.len() == d.ndesign
                    && d.body_total_u.len() == if d.nbody > 0 { 6 } else { 0 };
                order(tail, "every FTOTG and BTOTU row")?;
                if !d.trefftz_vel.is_empty() || d.far_field.is_some() {
                    return Err(f.err("out of place"));
                }
                if d.trefftz_trace.len() >= d.strip_forces.len() {
                    return Err(f.err(&format!("more than {} rows", d.strip_forces.len())));
                }
                f.index(d.trefftz_trace.len() + 1)?;
                d.trefftz_trace.push(TraceRow {
                    rt1: f.vec3()?,
                    rt2: f.vec3()?,
                    rtc: f.vec3()?,
                    ny: f.real()?,
                    nz: f.real()?,
                });
            }
            "TPV" | "TPVU" => {
                let ns = d.strip_forces.len();
                order(ns > 0 && d.trefftz_trace.len() == ns, "every TPRT row")?;
                let (nv, nu) = (d.trefftz_vel.len(), d.trefftz_vel_u);
                if d.far_field.is_some() {
                    return Err(f.err("out of place"));
                }
                if key == "TPV" {
                    if nu < nv {
                        return Err(f.err(&format!("TPVU row {nv} missing")));
                    }
                    if nv >= ns {
                        return Err(f.err(&format!("more than {ns} rows")));
                    }
                    f.index(nv + 1)?;
                    d.trefftz_vel.push(TraceVelRow {
                        gams: f.real()?,
                        vy: f.real()?,
                        vz: f.real()?,
                        dwwake: f.real()?,
                        gams_u: [0.0; 6],
                        vy_u: [0.0; 6],
                        vz_u: [0.0; 6],
                    });
                } else {
                    if nu >= nv {
                        return Err(f.err(&format!("without its TPV row {}", nu + 1)));
                    }
                    f.index(nu + 1)?;
                    let mut six = [[0.0; 6]; 3];
                    for a in &mut six {
                        for x in a {
                            *x = f.real()?;
                        }
                    }
                    let r = d.trefftz_vel.last_mut().unwrap();
                    (r.gams_u, r.vy_u, r.vz_u) = (six[0], six[1], six[2]);
                    d.trefftz_vel_u += 1;
                }
            }
            "TPFF" | "TPFFU" | "TPFFD" | "TPFFG" => {
                let ns = d.strip_forces.len();
                order(
                    ns > 0 && (d.trefftz_vel.len(), d.trefftz_vel_u) == (ns, ns),
                    "every TPV and TPVU row",
                )?;
                let k = ["TPFF", "TPFFU", "TPFFD", "TPFFG"]
                    .iter()
                    .position(|&x| x == key)
                    .unwrap();
                let done = [
                    usize::from(d.far_field.is_some()),
                    d.far_field_u.len(),
                    d.far_field_d.len(),
                    d.far_field_g.len(),
                ];
                let full = [1, 6, d.ncontrol, d.ndesign];
                for p in 0..k {
                    let name = ["TPFF", "TPFFU", "TPFFD", "TPFFG"][p];
                    order(done[p] == full[p], &format!("every {name} row"))?;
                }
                if done[k + 1..].iter().any(|&c| c > 0) || !d.hinge.is_empty() {
                    return Err(f.err("out of place"));
                }
                if done[k] >= full[k] {
                    return Err(f.err(&format!("more than {} rows", full[k])));
                }
                if k > 0 {
                    f.index(done[k] + 1)?;
                }
                let row = FarFieldRow {
                    cl: f.real()?,
                    cy: f.real()?,
                    cd: f.real()?,
                    spanef: f.real()?,
                };
                match k {
                    0 => d.far_field = Some(row),
                    1 => d.far_field_u.push(row),
                    2 => d.far_field_d.push(row),
                    _ => d.far_field_g.push(row),
                }
            }
            "HINGE" | "HINGED" | "HINGEG" => {
                let tp = d.far_field.is_some()
                    && d.far_field_u.len() == 6
                    && d.far_field_d.len() == d.ncontrol
                    && d.far_field_g.len() == d.ndesign;
                order(tp, "every TPFF row")?;
                let nc = d.ncontrol;
                let k = ["HINGE", "HINGED", "HINGEG"]
                    .iter()
                    .position(|&x| x == key)
                    .unwrap();
                let done = [
                    d.hinge.len(),
                    d.hinge_d.iter().map(Vec::len).sum::<usize>(),
                    d.hinge_g.iter().map(Vec::len).sum::<usize>(),
                ];
                let full = [nc, nc * nc, nc * d.ndesign];
                for p in 0..k {
                    let name = ["HINGE", "HINGED", "HINGEG"][p];
                    order(done[p] == full[p], &format!("every {name} row"))?;
                }
                if done[k + 1..].iter().any(|&c| c > 0) || !d.dcp_near.is_empty() {
                    return Err(f.err("out of place"));
                }
                if done[k] >= full[k] {
                    return Err(f.err(&format!("more than {} rows", full[k])));
                }
                if k == 0 {
                    f.index(done[0] + 1)?;
                    let value = f.real()?;
                    let mut u = [0.0; 6];
                    for x in &mut u {
                        *x = f.real()?;
                    }
                    d.hinge.push((value, u));
                } else {
                    // (l, n) in order: n runs fastest.
                    let per = if k == 1 { nc } else { d.ndesign };
                    f.index(done[k] / per + 1)?;
                    f.index(done[k] % per + 1)?;
                    let value = f.real()?;
                    let table = if k == 1 {
                        &mut d.hinge_d
                    } else {
                        &mut d.hinge_g
                    };
                    if done[k] % per == 0 {
                        table.push(Vec::new());
                    }
                    table.last_mut().unwrap().push(value);
                }
            }
            "S2STATE" => {
                let nc = d.ncontrol;
                let hinges = d.hinge.len() == nc
                    && d.hinge_d.iter().map(Vec::len).sum::<usize>() == nc * nc
                    && d.hinge_g.iter().map(Vec::len).sum::<usize>() == nc * d.ndesign
                    && d.far_field.is_some();
                order(hinges, "every HINGEG row")?;
                let near = if d.nbody > 0 { want_rows.len() } else { 0 };
                order(d.dcp_near.len() == near, "every DCPN row")?;
                if d.second.is_some() {
                    return Err(f.err("a second one"));
                }
                d.second = Some(SecondState {
                    state: FlightState {
                        alpha: f.real()?,
                        beta: f.real()?,
                        vinf: f.vec3()?,
                        wrot: f.vec3()?,
                    },
                    strips: Vec::new(),
                    total: None,
                    total_u: Vec::new(),
                    dcp: Vec::new(),
                    hinge: Vec::new(),
                    far_field: None,
                    total_d: Vec::new(),
                    total_g: Vec::new(),
                    bodies: Vec::new(),
                    surfaces: Vec::new(),
                    span: Vec::new(),
                    strip_cdv: Vec::new(),
                    surface_cdv: Vec::new(),
                    cdref_total: None,
                    cdref_total_u: Vec::new(),
                    third_total: None,
                    third_total_u: Vec::new(),
                });
            }
            "S2STRIP" | "S2TOT" | "S2TOTU" | "S2DCP" | "S2HINGE" | "S2TPFF" | "S2TOTD"
            | "S2TOTG" | "S2FBODY" | "S2SURF" | "S2SPAN" | "S2CDV" | "S2CDVS" | "S3TOT"
            | "S3TOTU" | "S4TOT" | "S4TOTU" => {
                let full = second_full(&d, want_rows.len());
                let Some(s) = d.second.as_mut() else {
                    return Err(f.err("before the S2STATE row"));
                };
                let k = S2_KEYS.iter().position(|&x| x == key).unwrap();
                let done = s.counts();
                for p in 0..k {
                    if done[p] != full[p] {
                        return Err(DataError(format!(
                            "line {line}: {key} row before every {} row",
                            S2_KEYS[p]
                        )));
                    }
                }
                if done[k + 1..].iter().any(|&c| c > 0) {
                    return Err(f.err("out of place"));
                }
                if done[k] >= full[k] {
                    return Err(f.err(&format!("more than {} rows", full[k])));
                }
                match key {
                    "S2TOT" | "S3TOT" | "S4TOT" => {
                        let row = Some(TotalRow {
                            force: force_row(&mut f)?,
                            cdv: f.real()?,
                        });
                        match key {
                            "S2TOT" => s.total = row,
                            "S3TOT" => s.cdref_total = row,
                            _ => s.third_total = row,
                        }
                    }
                    "S2DCP" => {
                        let want = want_rows[done[3]];
                        f.index(want)?;
                        let v = f.real()?;
                        s.dcp.push((want, v, six(&mut f)?));
                    }
                    "S2CDV" | "S2CDVS" => {
                        f.index(done[k] + 1)?;
                        let v = f.real()?;
                        if key == "S2CDV" {
                            s.strip_cdv.push(v);
                        } else {
                            s.surface_cdv.push(v);
                        }
                    }
                    "S2SPAN" => {
                        f.index(done[k] + 1)?;
                        s.span.push(SpanRow {
                            cnc: f.real()?,
                            cl: f.real()?,
                            cd: f.real()?,
                            cm_c4: f.real()?,
                            ca: f.real()?,
                            cn: f.real()?,
                            cl_perp: f.real()?,
                            cl_local: f.real()?,
                            cm_le: f.real()?,
                        });
                    }
                    "S2HINGE" => {
                        f.index(done[4] + 1)?;
                        let v = f.real()?;
                        s.hinge.push((v, six(&mut f)?));
                    }
                    "S2TPFF" => {
                        s.far_field = Some(FarFieldRow {
                            cl: f.real()?,
                            cy: f.real()?,
                            cd: f.real()?,
                            spanef: f.real()?,
                        });
                    }
                    _ => {
                        f.index(done[k] + 1)?;
                        let row = force_row(&mut f)?;
                        match key {
                            "S2STRIP" => s.strips.push(row),
                            "S2TOTU" => s.total_u.push(row),
                            "S2TOTD" => s.total_d.push(row),
                            "S2TOTG" => s.total_g.push(row),
                            "S2FBODY" => s.bodies.push(row),
                            "S3TOTU" => s.cdref_total_u.push(row),
                            "S4TOTU" => s.third_total_u.push(row),
                            _ => s.surfaces.push(row),
                        }
                    }
                }
            }
            "DCPN" => {
                let nc = d.ncontrol;
                let hinges = d.hinge.len() == nc
                    && d.hinge_d.iter().map(Vec::len).sum::<usize>() == nc * nc
                    && d.hinge_g.iter().map(Vec::len).sum::<usize>() == nc * d.ndesign
                    && d.far_field.is_some();
                order(hinges, "every HINGEG row")?;
                if d.nbody == 0 {
                    return Err(f.err("in a file without bodies"));
                }
                let Some(&want) = want_rows.get(d.dcp_near.len()) else {
                    return Err(f.err(&format!("more than {} sampled rows", want_rows.len())));
                };
                f.index(want)?;
                let v = f.real()?;
                d.dcp_near.push((want, v, six(&mut f)?));
            }
            "FSURFL" => {
                order(!d.surface_forces.is_empty(), "the FSURF rows")?;
                f.index(d.surface_local.len() + 1)?;
                d.surface_local.push(SurfaceLocalRow {
                    cf: f.vec3()?,
                    cm: f.vec3()?,
                    cl: f.real()?,
                    cd: f.real()?,
                });
            }
            "FSURF" => {
                order(!d.strip_forces.is_empty(), "the FSTRIP rows")?;
                if !d.surface_local.is_empty() {
                    return Err(f.err("out of place"));
                }
                f.index(d.surface_forces.len() + 1)?;
                d.surface_forces.push(force_row(&mut f)?);
            }
            "GDD" => {
                let k = d.gdcalc.len();
                let Some(g) = d.gdcalc.last_mut() else {
                    return Err(f.err("before the GDSTATE row"));
                };
                f.index(k)?;
                if !g.gam_g.is_empty() {
                    return Err(f.err("out of place"));
                }
                nested_index(&mut f, &mut g.gam_d, d.ncontrol, n, "control")?;
                g.gam_d.last_mut().unwrap().push(f.real()?);
            }
            "GDG" => {
                let k = d.gdcalc.len();
                let Some(g) = d.gdcalc.last_mut() else {
                    return Err(f.err("before the GDSTATE row"));
                };
                order(entries(&g.gam_d) == d.ncontrol * n, "every GDD row")?;
                f.index(k)?;
                nested_index(&mut f, &mut g.gam_g, d.ndesign, n, "design")?;
                g.gam_g.last_mut().unwrap().push(f.real()?);
            }
            "GAMD" => {
                order(d.gam.len() == n, "every GAM row")?;
                if !d.gam_g.is_empty() || d.state.is_some() {
                    return Err(f.err("after the GAMG rows"));
                }
                // Controls 1..NCONTROL in order, each with vortices 1..NVOR.
                nested_index(&mut f, &mut d.gam_d, d.ncontrol, n, "control")?;
                let g = six(&mut f)?;
                d.gam_d.last_mut().unwrap().push(g);
            }
            "GAMG" => {
                order(
                    d.gam.len() == n && entries(&d.gam_d) == d.ncontrol * n,
                    "every GAMD row",
                )?;
                if d.state.is_some() {
                    return Err(f.err("after the STATE row"));
                }
                nested_index(&mut f, &mut d.gam_g, d.ndesign, n, "design")?;
                let g = six(&mut f)?;
                d.gam_g.last_mut().unwrap().push(g);
            }
            _ => {
                order(row == nrows && col == 0, "every AIC row")?;
                if !d.gam_d.is_empty() || !d.gam_g.is_empty() || d.state.is_some() {
                    return Err(f.err("after the GAMD rows"));
                }
                if d.gam.len() == n {
                    return Err(f.err(&format!("more than {n} rows")));
                }
                f.index(d.gam.len() + 1)?;
                let g = six(&mut f)?;
                d.gam.push(g);
            }
        }
        f.end()?;
    }
    if !header {
        return Err(DataError("no SOLVER row".into()));
    }
    if d.gam.len() != d.nvor {
        return Err(DataError(format!(
            "{} GAM rows, expected {}",
            d.gam.len(),
            d.nvor
        )));
    }
    if d.state.is_some() && d.gam_state.len() != d.nvor {
        return Err(DataError(format!(
            "{} GAMS rows, expected {}",
            d.gam_state.len(),
            d.nvor
        )));
    }
    let gamd = entries(&d.gam_d);
    if gamd != d.ncontrol * d.nvor {
        return Err(DataError(format!(
            "{gamd} GAMD rows, expected {}",
            d.ncontrol * d.nvor
        )));
    }
    let gamg = entries(&d.gam_g);
    if gamg != d.ndesign * d.nvor {
        return Err(DataError(format!(
            "{gamg} GAMG rows, expected {}",
            d.ndesign * d.nvor
        )));
    }
    if d.state.is_some() {
        let gamsg = entries(&d.gam_g_state);
        if d.deldes.len() != d.ndesign || gamsg != d.ndesign * d.nvor {
            return Err(DataError(format!(
                "{} DELDES and {gamsg} GAMSG rows, expected {} and {}",
                d.deldes.len(),
                d.ndesign,
                d.ndesign * d.nvor
            )));
        }
        let rows = want_rows.len();
        let got = [
            d.vel.len(),
            d.vel_bodies.len(),
            entries(&d.vel_u),
            entries(&d.vel_d),
            entries(&d.vel_g),
        ];
        let want = [
            d.nvor,
            if d.nbody > 0 { d.nvor } else { 0 },
            6 * rows,
            d.ncontrol * rows,
            d.ndesign * rows,
        ];
        if got != want {
            return Err(DataError(format!(
                "VEL, VSRD, VELU, VELD, VELG rows: {got:?}, expected {want:?}"
            )));
        }
    }
    if !d.strip_forces.is_empty() && d.surface_forces.is_empty() {
        return Err(DataError("FSTRIP rows without FSURF rows".into()));
    }
    if d.total.is_some() {
        let got = [
            d.body_forces.len(),
            d.total_u.len(),
            d.total_d.len(),
            d.total_g.len(),
            d.body_total_u.len(),
        ];
        let b6 = if d.nbody > 0 { 6 } else { 0 };
        let want = [d.nbody, 6, d.ncontrol, d.ndesign, b6];
        if got != want {
            return Err(DataError(format!(
                "FBODY, FTOTU, FTOTD, FTOTG, BTOTU rows: {got:?}, expected {want:?}"
            )));
        }
    } else if !d.body_forces.is_empty() || !d.body_dcp.is_empty() {
        return Err(DataError("FBODY or DCPB rows without the FTOT row".into()));
    }
    if !d.strip_u.is_empty() {
        let (got, want) = deriv_counts(&d);
        if got != want {
            return Err(DataError(format!(
                "FSTRU, FSTRD, FSTRG, FSURU, FSURD, FSURG rows: {got:?}, expected {want:?}"
            )));
        }
    }
    if !d.surface_local.is_empty() && d.surface_local.len() != d.surface_forces.len() {
        return Err(DataError(format!(
            "{} FSURFL rows for {} FSURF rows",
            d.surface_local.len(),
            d.surface_forces.len()
        )));
    }
    if !d.dcp_near.is_empty() && d.dcp_near.len() != d.dcp.len() {
        return Err(DataError(format!(
            "{} DCPN rows for {} DCP rows",
            d.dcp_near.len(),
            d.dcp.len()
        )));
    }
    if !d.hinge.is_empty() {
        let got = [
            d.hinge.len(),
            d.hinge_d.iter().map(Vec::len).sum::<usize>(),
            d.hinge_g.iter().map(Vec::len).sum::<usize>(),
        ];
        let nc = d.ncontrol;
        let want = [nc, nc * nc, nc * d.ndesign];
        if got != want {
            return Err(DataError(format!(
                "HINGE, HINGED, HINGEG rows: {got:?}, expected {want:?}"
            )));
        }
    }
    if d.far_field.is_some() {
        let got = [
            d.far_field_u.len(),
            d.far_field_d.len(),
            d.far_field_g.len(),
        ];
        let want = [6, d.ncontrol, d.ndesign];
        if got != want {
            return Err(DataError(format!(
                "TPFFU, TPFFD, TPFFG rows: {got:?}, expected {want:?}"
            )));
        }
    }
    if !d.trefftz_vel.is_empty()
        && (d.trefftz_vel.len(), d.trefftz_vel_u) != (d.strip_forces.len(), d.strip_forces.len())
    {
        return Err(DataError(format!(
            "TPV, TPVU rows: ({}, {}), expected {}",
            d.trefftz_vel.len(),
            d.trefftz_vel_u,
            d.strip_forces.len()
        )));
    }
    if !d.trefftz_trace.is_empty() && d.trefftz_trace.len() != d.strip_forces.len() {
        return Err(DataError(format!(
            "{} TPRT rows, expected {}",
            d.trefftz_trace.len(),
            d.strip_forces.len()
        )));
    }
    if !d.strip_span.is_empty() && d.strip_span.len() != d.strip_forces.len() {
        return Err(DataError(format!(
            "{} FSPAN rows for {} FSTRIP rows",
            d.strip_span.len(),
            d.strip_forces.len()
        )));
    }
    if !d.dcp.is_empty() {
        let rows = want_rows.len();
        let got = [d.dcp.len(), entries(&d.dcp_d), entries(&d.dcp_g)];
        let want = [rows, d.ncontrol * rows, d.ndesign * rows];
        if got != want {
            return Err(DataError(format!(
                "DCP, DCPD, DCPG rows: {got:?}, expected {want:?}"
            )));
        }
    }
    if let Some(s) = &d.second {
        let (got, want) = (s.counts(), second_full(&d, want_rows.len()));
        if got != want {
            return Err(DataError(format!(
                "{} rows: {got:?}, expected {want:?}",
                S2_KEYS.join(", ")
            )));
        }
    }
    for (k, g) in d.gdcalc.iter().enumerate() {
        let got = [entries(&g.gam_d), entries(&g.gam_g)];
        let want = [d.ncontrol * d.nvor, d.ndesign * d.nvor];
        if got != want {
            return Err(DataError(format!(
                "GDCALC state {}: GDD, GDG rows {got:?}, expected {want:?}",
                k + 1
            )));
        }
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "1.0000000000000000E+000";
    const TWO: &str = "2.0000000000000000E+000";

    /// A valid two-vortex dump.
    fn dump() -> String {
        let z = "0.0000000000000000E+000";
        let mut t = format!("# c\n message\nSOLVER 0 2 0 2 1 0 {z} {ONE} {z} {z} {z}\n");
        t += "LVNC 1 T\nLVNC 2 F\n";
        t += &format!("AICS 1 {TWO} {ONE}\nAICS 2 {TWO} {ONE}\n");
        for (i, j) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
            t += &format!("AIC {i} {j} {ONE}\n");
        }
        for i in 1..=2 {
            t += &format!("GAM {i} {ONE} {ONE} {ONE} {ONE} {ONE} {TWO}\n");
        }
        for i in 1..=2 {
            t += &format!("GAMD 1 {i} {TWO} {ONE} {ONE} {ONE} {ONE} {ONE}\n");
        }
        t
    }

    fn err(text: &str) -> String {
        parse_solver(text).unwrap_err().0
    }

    #[test]
    fn a_valid_dump() {
        let d = parse_solver(&dump()).unwrap();
        assert_eq!((d.nvor, d.nbody, d.mach, d.betm), (2, 0, 0.0, 1.0));
        assert_eq!(d.lvnc, [true, false]);
        assert_eq!(d.row_sums, [2.0, 2.0]);
        assert_eq!(d.rows, [(1, vec![1.0, 1.0]), (2, vec![1.0, 1.0])]);
        assert_eq!(d.gam[1][5], 2.0);
        assert_eq!((d.ncontrol, d.gam_d.len(), d.gam_d[0][1][0]), (1, 1, 2.0));
        assert_eq!(d.messages, [" message"]);
    }

    #[test]
    fn sampled_rows() {
        assert_eq!(solver_rows(3), [1, 2, 3]);
        assert_eq!(solver_rows(100).len(), 100);
        // 101 rows: K = 3, rows 1, 4, ..., 100, then 101.
        let r = solver_rows(101);
        assert_eq!((r[0], r[1], r[33], r[34], r.len()), (1, 4, 100, 101, 35));
        let r = solver_rows(294);
        assert_eq!((r[1], *r.last().unwrap(), r.len()), (9, 294, 38));
        assert_eq!(solver_rows(484).len(), 39);
        assert_eq!(solver_rows(1505).len(), 41);
    }

    #[test]
    fn exact_errors() {
        let d = dump();
        let cases: Vec<(String, &str)> = vec![
            (
                d.replace("SOLVER 0", "SOLVER 1"),
                "line 3: SOLVER row: AVL stopped on the file",
            ),
            (
                d.replace("SOLVER 0", "SOLVER 2"),
                "line 3: SOLVER row: error flag '2'",
            ),
            (
                d.replace("SOLVER 0 2 0 2", "SOLVER 0 2 0 3"),
                "line 3: SOLVER row: 3 rows, expected 2",
            ),
            (
                d.replace("GAMD 1 2", "GAMD 2 1"),
                "line 15: GAMD row: control 2, expected 1",
            ),
            (
                d.replace("GAMD 1 2", "GAMD 1 1"),
                "line 15: GAMD row: number 1, expected 2",
            ),
            (
                d.replace("SOLVER 0 2 0 2 1 0", "SOLVER 0 2 0 2 2 0"),
                "2 GAMD rows, expected 4",
            ),
            (
                d.clone() + "GAMD 2 1\n",
                "line 16: GAMD row: control 2, expected 2",
            ),
            (
                d.clone() + &format!("GAM 3 {ONE}\n"),
                "line 16: GAM row: after the GAMD rows",
            ),
            (
                d.replace("LVNC 2 F", "LVNC 3 F"),
                "line 5: LVNC row: number 3, expected 2",
            ),
            (
                d.replace("LVNC 2 F", "LVNC 2 X"),
                "line 5: LVNC row: 'X' is not T or F",
            ),
            (
                d.replace("LVNC 2 F\n", ""),
                "line 5: AICS row before every LVNC row",
            ),
            (
                d.replace("AICS 2 ", "AICS 3 "),
                "line 7: AICS row: number 3, expected 2",
            ),
            (
                d.replace(&format!("AICS 1 {TWO} {ONE}"), &format!("AICS 1 {TWO}")),
                "line 6: AICS row: too few fields",
            ),
            (
                d.replace("AIC 2 1", "AIC 3 1"),
                "line 10: AIC row: row 3, expected 2",
            ),
            (
                d.replace("AIC 1 2", "AIC 1 3"),
                "line 9: AIC row: number 3, expected 2",
            ),
            (
                d.replace(&format!("AIC 2 2 {ONE}\n"), ""),
                "line 11: GAM row before every AIC row",
            ),
            (
                d.replace(&format!("GAM 2 {ONE}"), "GAM 2 1.0"),
                "line 13: GAM row: '1.0' is not an ES25.16E3 number",
            ),
            (
                d.replace(&format!("{TWO}\nGAM 2"), &format!("{TWO} {ONE}\nGAM 2")),
                "line 12: GAM row: extra field '1.0000000000000000E+000'",
            ),
            (
                d.replace("GAM 2", "GAM 1"),
                "line 13: GAM row: number 1, expected 2",
            ),
            (
                d.clone() + "LVNC 3 T\n",
                "line 16: LVNC row: after the AICS rows",
            ),
            (
                d.clone() + &format!("AIC 1 1 {ONE}\n"),
                "line 16: AIC row: after the GAM rows",
            ),
            (
                d.clone() + "SOLVER 0\n",
                "line 16: SOLVER row: a second SOLVER row",
            ),
            (
                d[..d.find("GAM 2").unwrap()].to_string(),
                "1 GAM rows, expected 2",
            ),
            (
                "LVNC 1 T\n".to_string(),
                "line 1: LVNC row: before the SOLVER row",
            ),
            (" only messages\n".to_string(), "no SOLVER row"),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    fn with_state() -> String {
        let z = "0.0000000000000000E+000";
        let mut t = dump();
        t += &format!("STATE {z} {z} {ONE} {z} {z} {z} {z} {z}\n");
        t += &format!("DELCON 1 {TWO}\n");
        for i in 1..=2 {
            t += &format!("GAMS {i} {TWO} {ONE} {ONE} {ONE} {ONE} {ONE} {ONE}\n");
        }
        for i in 1..=2 {
            t += &format!("GAMSD 1 {i} {ONE}\n");
        }
        t += &format!("SRC 1 {ONE} {z} {z} {TWO}\n");
        t + &vel_rows(1, 0)
    }

    /// VELSUM rows for two vortices: VEL, then VELU for six units, VELD for
    /// `controls` and VELG for `designs` variables.
    fn vel_rows(controls: usize, designs: usize) -> String {
        let z = "0.0000000000000000E+000";
        let row = format!("{ONE} {z} {z} {z} {TWO} {z}");
        let mut t = String::new();
        for i in 1..=2 {
            t += &format!("VEL {i} {row}\n");
        }
        for (key, count) in [("VELU", 6), ("VELD", controls), ("VELG", designs)] {
            for n in 1..=count {
                for i in 1..=2 {
                    t += &format!("{key} {n} {i} {row}\n");
                }
            }
        }
        t
    }

    #[test]
    fn a_flight_state() {
        let d = parse_solver(&with_state()).unwrap();
        let st = d.state.unwrap();
        assert_eq!((st.vinf, st.wrot), ([1.0, 0.0, 0.0], [0.0; 3]));
        assert_eq!(d.delcon, [2.0]);
        assert_eq!(d.gam_state[1], (2.0, [1.0; 6]));
        assert_eq!(d.gam_d_state, [vec![1.0, 1.0]]);
        assert_eq!(d.src, [(1.0, [0.0, 0.0, 2.0])]);
        let t = with_state();
        let cases: Vec<(String, &str)> = vec![
            (
                t.replace(&format!("DELCON 1 {TWO}\n"), ""),
                "line 17: GAMS row before every DELCON row",
            ),
            (
                t.replace("GAMSD 1 2", "GAMSD 1 3"),
                "line 21: GAMSD row: number 3, expected 2",
            ),
            (
                t.replace(&format!("GAMSD 1 2 {ONE}\n"), ""),
                "line 21: SRC row before every GAMSD row",
            ),
            (
                t.replace("GAMS 2 ", "GAMS 3 "),
                "line 19: GAMS row: number 3, expected 2",
            ),
            (
                t.replace("VEL 1 ", "SRC 3 1\nVEL 1 "),
                "line 23: SRC row: number 3, expected 2",
            ),
            (t.clone() + "SRC 2 1\n", "line 39: SRC row: out of place"),
            (
                t[..t.find("GAMS 2").unwrap()].to_string(),
                "1 GAMS rows, expected 2",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    /// [`with_state`] with one design variable: GAMG rows after the GAMD
    /// rows, DELDES and GAMSG rows after the GAMSD rows.
    fn with_design() -> String {
        let z = "0.0000000000000000E+000";
        let t = with_state().replace("SOLVER 0 2 0 2 1 0", "SOLVER 0 2 0 2 1 1");
        let mut gamg = String::new();
        for i in 1..=2 {
            gamg += &format!("GAMG 1 {i} {z} {z} {TWO} {z} {z} {ONE}\n");
        }
        let mut gamsg = format!("DELDES 1 {TWO}\n");
        for i in 1..=2 {
            gamsg += &format!("GAMSG 1 {i} {TWO}\n");
        }
        t.replace("STATE ", &format!("{gamg}STATE "))
            .replace("SRC 1", &format!("{gamsg}SRC 1"))
            .replace(&vel_rows(1, 0), &vel_rows(1, 1))
    }

    #[test]
    fn design_rows() {
        let z = "0.0000000000000000E+000";
        let d = parse_solver(&with_design()).unwrap();
        assert_eq!((d.ncontrol, d.ndesign), (1, 1));
        assert_eq!(d.gam_g, [vec![[0.0, 0.0, 2.0, 0.0, 0.0, 1.0]; 2]]);
        assert_eq!(d.deldes, [2.0]);
        assert_eq!(d.gam_g_state, [vec![2.0, 2.0]]);
        assert_eq!(d.src.len(), 1);
        // Without designs the design tables stay empty.
        let d = parse_solver(&with_state()).unwrap();
        assert!(d.gam_g.is_empty() && d.deldes.is_empty() && d.gam_g_state.is_empty());
        let t = with_design();
        let cases: Vec<(String, &str)> = vec![
            (
                t.replace("SOLVER 0 2 0 2 1 1", "SOLVER 0 2 0 2 1 2"),
                "line 18: STATE row before every GAMG row",
            ),
            (
                t.replace("GAMG 1 2", "GAMG 2 1"),
                "line 17: GAMG row: design 2, expected 1",
            ),
            (
                t.replace("GAMG 1 2", "GAMG 1 3"),
                "line 17: GAMG row: number 3, expected 2",
            ),
            (
                t.replace("GAMG 1 1", "GAMD 1 1"),
                "line 16: GAMD row: control 1, expected 2",
            ),
            (
                t.replace("GAMD 1 2", "GAMG 1 2"),
                "line 15: GAMG row before every GAMD row",
            ),
            (
                t.replace(&format!("GAMSD 1 2 {ONE}\n"), ""),
                "line 23: DELDES row before every GAMSD row",
            ),
            (
                t.replace(&format!("DELDES 1 {TWO}\n"), ""),
                "line 24: GAMSG row before every DELDES row",
            ),
            (
                t.replace("DELDES 1", "DELDES 2"),
                "line 24: DELDES row: number 2, expected 1",
            ),
            (
                t.replace("GAMSG 1 2", "GAMSG 2 1"),
                "line 26: GAMSG row: design 2, expected 1",
            ),
            (
                t.replace(&format!("GAMSG 1 2 {TWO}\n"), ""),
                "line 26: SRC row before every GAMSG row",
            ),
            (
                t.replace("SRC 1", &format!("GAMSD 1 1 {ONE}\nSRC 1")),
                "line 27: GAMSD row: out of place",
            ),
            (
                t[..t.find("GAMSG 1 2").unwrap()].to_string(),
                "1 DELDES and 1 GAMSG rows, expected 1 and 2",
            ),
            (
                t[..t.find("STATE").unwrap()].replace("GAMG 1 2", "GAMX 1 2"),
                "1 GAMG rows, expected 2",
            ),
            (
                t.clone() + &format!("GAM 3 {ONE}\n"),
                "line 46: GAM row: after the GAMD rows",
            ),
            (
                t.replace(
                    "STATE ",
                    &format!("GAMG 2 1 {z} {z} {z} {z} {z} {z}\nSTATE "),
                ),
                "line 18: GAMG row: design 2, expected 2",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    #[test]
    fn velocity_rows() {
        let d = parse_solver(&with_design()).unwrap();
        assert_eq!(d.vel, [([1.0, 0.0, 0.0], [0.0, 2.0, 0.0]); 2]);
        assert!(d.vel_bodies.is_empty());
        assert_eq!(d.vel_u.len(), 6);
        assert_eq!(d.vel_u[5][1], (2, [1.0, 0.0, 0.0], [0.0, 2.0, 0.0]));
        assert_eq!((d.vel_d.len(), d.vel_g.len()), (1, 1));
        assert_eq!(d.vel_g[0][0].0, 1);
        let z = "0.0000000000000000E+000";
        let row = format!("{ONE} {z} {z} {z} {TWO} {z}");
        let t = with_design();
        // VEL rows start at line 28; VELU at 30, VELD at 42, VELG at 44.
        let cases: Vec<(String, String)> = vec![
            (
                t.replace("VEL 2 ", "VEL 3 "),
                "line 29: VEL row: number 3, expected 2".into(),
            ),
            (
                t.replace(&format!("VEL 2 {row}\n"), ""),
                "line 29: VELU row before every VEL row".into(),
            ),
            (
                t.replace("VELU 1 1", &format!("VSRD 1 {row}\nVELU 1 1")),
                "line 30: VSRD row: without bodies".into(),
            ),
            (
                t.replace("VELU 2 1", "VELU 3 1"),
                "line 32: VELU row: unit 3, expected 2".into(),
            ),
            (
                t.replace("VELU 2 2", "VELU 2 1"),
                "line 33: VELU row: number 1, expected 2".into(),
            ),
            (
                t.replace(&format!("VELU 6 2 {row}\n"), ""),
                "line 41: VELD row before every VELU row".into(),
            ),
            (
                t.replace(&format!("VELD 1 2 {row}\n"), ""),
                "line 43: VELG row before every VELD row".into(),
            ),
            (
                t.replace("VELG 1 2", "VELG 2 1"),
                "line 45: VELG row: design 2, expected 1".into(),
            ),
            (
                t.replace(&format!("VELG 1 2 {row}\n"), ""),
                "VEL, VSRD, VELU, VELD, VELG rows: [2, 0, 12, 2, 1], expected [2, 0, 12, 2, 2]"
                    .into(),
            ),
            (
                t.replace(&format!("VELD 1 1 {row}\n"), &format!("VELD 1 1 {ONE}\n")),
                "line 42: VELD row: too few fields".into(),
            ),
            (
                t[..t.find("VEL 1").unwrap()].to_string(),
                "VEL, VSRD, VELU, VELD, VELG rows: [0, 0, 0, 0, 0], expected [2, 0, 12, 2, 2]"
                    .into(),
            ),
            (
                t.replace("VEL 1 ", "VEL 1 X")
                    .replace(&format!("VEL 1 X{row}"), "VEL 1 X"),
                "line 28: VEL row: 'X' is not an ES25.16E3 number".into(),
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
        // With a body, the VSRD rows come between the VEL and VELU rows.
        let b = t
            .replace("SOLVER 0 2 0 2 1 1", "SOLVER 0 2 1 2 1 1")
            .replace("VELU 1 1", &format!("VSRD 1 {row}\nVSRD 2 {row}\nVELU 1 1"));
        let d = parse_solver(&b).unwrap();
        assert_eq!(d.vel_bodies.len(), 2);
        assert_eq!(
            err(&b.replace(&format!("VSRD 2 {row}\n"), "")),
            "line 31: VELU row before every VSRD row"
        );
    }

    /// [`with_design`] with two GDCALC states: GDD rows of the control,
    /// GDG rows of the design variable (lines 46 to 55).
    fn with_gdcalc() -> String {
        let z = "0.0000000000000000E+000";
        let mut t = with_design();
        for k in 1..=2 {
            t += &format!("GDSTATE {k} {z} {z} {ONE} {z} {z} {z} {z} {TWO}\n");
            for i in 1..=2 {
                t += &format!("GDD {k} 1 {i} {TWO}\n");
            }
            for i in 1..=2 {
                t += &format!("GDG {k} 1 {i} {ONE}\n");
            }
        }
        t
    }

    #[test]
    fn gdcalc_rows() {
        let d = parse_solver(&with_gdcalc()).unwrap();
        assert_eq!(d.gdcalc.len(), 2);
        let g = &d.gdcalc[1];
        assert_eq!(
            (g.state.vinf, g.state.wrot),
            ([1.0, 0.0, 0.0], [0.0, 0.0, 2.0])
        );
        assert_eq!(g.gam_d, [vec![2.0, 2.0]]);
        assert_eq!(g.gam_g, [vec![1.0, 1.0]]);
        // Older dumps without GDCALC rows still parse.
        assert!(parse_solver(&with_design()).unwrap().gdcalc.is_empty());
        let z = "0.0000000000000000E+000";
        let row = format!("{ONE} {z} {z} {z} {TWO} {z}");
        let t = with_gdcalc();
        let cases: Vec<(String, &str)> = vec![
            (
                t.replace("GDSTATE 2", "GDSTATE 3"),
                "line 51: GDSTATE row: number 3, expected 2",
            ),
            (
                t.replace("GDD 1 1 1", "GDD 2 1 1"),
                "line 47: GDD row: number 2, expected 1",
            ),
            (
                t.replace("GDD 1 1 2", "GDD 1 2 1"),
                "line 48: GDD row: control 2, expected 1",
            ),
            (
                t.replace("GDG 2 1 2", "GDG 2 1 3"),
                "line 55: GDG row: number 3, expected 2",
            ),
            (
                t.replace(&format!("GDD 1 1 2 {TWO}\n"), ""),
                "line 48: GDG row before every GDD row",
            ),
            (
                t.replace(&format!("GDG 1 1 2 {ONE}\n"), ""),
                "line 50: GDSTATE row before every GDG row",
            ),
            (
                t.replace(&format!("GDG 2 1 2 {ONE}\n"), ""),
                "GDCALC state 2: GDD, GDG rows [2, 1], expected [2, 2]",
            ),
            (
                t.replace(&format!("VELG 1 2 {row}\n"), ""),
                "line 45: GDSTATE row before every VELG row",
            ),
            (
                t.replace("GDSTATE 1", "GDD 1 1 1 1\nGDSTATE 1"),
                "line 46: GDD row: before the GDSTATE row",
            ),
            (
                t.replace("GDSTATE 2", &format!("VELG 1 3 {row}\nGDSTATE 2")),
                "line 51: VELG row: after the GDSTATE rows",
            ),
            (
                t.replace("GDG 1 1 1", "GDD 1 1 3"),
                "line 49: GDD row: control 1, expected 2",
            ),
            (
                t.clone() + &format!("GDD 2 1 1 {ONE}\n"),
                "line 56: GDD row: out of place",
            ),
            (
                t.replace("GDD 1 1 1 ", "GDD 1 1 1 X"),
                "line 47: GDD row: 'X2.0000000000000000E+000' is not an ES25.16E3 number",
            ),
            (
                t.replace(
                    &format!("GDD 1 1 1 {TWO}"),
                    &format!("GDD 1 1 1 {TWO} {TWO}"),
                ),
                "line 47: GDD row: extra field '2.0000000000000000E+000'",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    /// [`with_gdcalc`] with AERO's rows: three strips and two surfaces
    /// (lines 56 to 60).
    fn with_forces() -> String {
        let z = "0.0000000000000000E+000";
        let row = format!("{ONE} {z} {TWO} {z} {ONE} {z} {TWO} {ONE} {z}");
        let mut t = with_gdcalc();
        for j in 1..=3 {
            t += &format!("FSTRIP {j} {row}\n");
        }
        for j in 1..=2 {
            t += &format!("FSURF {j} {row}\n");
        }
        t
    }

    /// [`with_forces`] with an FSPAN row per strip after the FSTRIP rows
    /// (lines 59 to 61; FSURF moves to 62, 63).
    fn with_spans() -> String {
        let t = with_forces();
        let z = "0.0000000000000000E+000";
        let mut rows = String::new();
        for j in 1..=3 {
            rows += &format!("FSPAN {j} {ONE} {TWO} {z} {ONE} {z} {TWO} {ONE} {z} {TWO}\n");
        }
        t.replacen("FSURF 1", &format!("{rows}FSURF 1"), 1)
    }

    #[test]
    fn span_rows() {
        let d = parse_solver(&with_spans()).unwrap();
        let want = SpanRow {
            cnc: 1.0,
            cl: 2.0,
            cd: 0.0,
            cm_c4: 1.0,
            ca: 0.0,
            cn: 2.0,
            cl_perp: 1.0,
            cl_local: 0.0,
            cm_le: 2.0,
        };
        assert_eq!(d.strip_span, vec![want; 3]);
        assert_eq!(d.surface_forces.len(), 2);
        // Without FSPAN rows (dumps from before T322) the list is empty.
        assert!(parse_solver(&with_forces()).unwrap().strip_span.is_empty());
        let t = with_spans();
        let cases = [
            (
                t.replace("FSPAN 2", "FSPAN 3"),
                "line 60: FSPAN row: number 3, expected 2",
            ),
            (
                t.replace("FSPAN 3", "FSTRIP 4"),
                "line 61: FSTRIP row: out of place",
            ),
            (
                t.replace("FSURF 2", "FSPAN 4"),
                "line 63: FSPAN row: out of place",
            ),
            (
                t.replace("FSTRIP 1", "FSPAN 1"),
                "line 56: FSPAN row before the FSTRIP rows",
            ),
            (
                t.replacen(&format!("FSPAN 3 {ONE}"), "FSPAN 3", 1),
                "line 61: FSPAN row: too few fields",
            ),
            (
                {
                    let i = t.find("FSPAN 3").unwrap();
                    let j = i + t[i..].find('\n').unwrap() + 1;
                    format!("{}{}", &t[..i], &t[j..])
                },
                "2 FSPAN rows for 3 FSTRIP rows",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    #[test]
    fn force_rows() {
        let d = parse_solver(&with_forces()).unwrap();
        let want = ForceRow {
            cf: [1.0, 0.0, 2.0],
            cm: [0.0, 1.0, 0.0],
            cl: 2.0,
            cd: 1.0,
            cy: 0.0,
        };
        assert_eq!(d.strip_forces, [want; 3]);
        assert_eq!(d.surface_forces, [want; 2]);
        // Forces may follow the VELSUM rows directly (no GDCALC rows).
        let t = with_forces();
        let start = t.find("GDSTATE 1").unwrap();
        let end = t.find("FSTRIP 1").unwrap();
        let without = format!("{}{}", &t[..start], &t[end..]);
        assert_eq!(parse_solver(&without).unwrap().strip_forces.len(), 3);
        let z = "0.0000000000000000E+000";
        let cases: Vec<(String, &str)> = vec![
            (
                t.replace("FSTRIP 2", "FSTRIP 3"),
                "line 57: FSTRIP row: number 3, expected 2",
            ),
            (
                t.replace("FSURF 2", "FSURF 1"),
                "line 60: FSURF row: number 1, expected 2",
            ),
            (
                t.replace("FSURF 2", "FSTRIP 4"),
                "line 60: FSTRIP row: out of place",
            ),
            (
                t.replace(&format!("GDG 2 1 2 {ONE}\n"), ""),
                "line 55: FSTRIP row before every GDG row",
            ),
            (
                t.replace("FSTRIP 1", "FSURF 1")
                    .replace("FSTRIP 2", "FSURF 2"),
                "line 56: FSURF row before the FSTRIP rows",
            ),
            (
                t.replace("FSURF 1", &format!("GDD 2 1 1 {ONE}\nFSURF 1")),
                "line 59: GDD row: after the FSTRIP rows",
            ),
            (
                t.replace("FSURF 1", &format!("VEL 1 {z}\nFSURF 1")),
                "line 59: VEL row: after the FSTRIP rows",
            ),
            (
                t[..t.find("FSURF 1").unwrap()].to_string(),
                "FSTRIP rows without FSURF rows",
            ),
            (
                t.replace(&format!("FSTRIP 3 {ONE} {z}"), &format!("FSTRIP 3 {ONE}")),
                "line 58: FSTRIP row: too few fields",
            ),
            (
                t.replace("FSURF 2 ", "FSURF 2 X"),
                "line 60: FSURF row: 'X1.0000000000000000E+000' is not an ES25.16E3 number",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    /// [`with_forces`] with SFFORC's loading rows (lines 61 to 66).
    fn with_dcp() -> String {
        let mut t = with_forces();
        for i in 1..=2 {
            t += &format!("DCP {i} {TWO} {ONE} {ONE} {ONE} {ONE} {ONE} {TWO}\n");
        }
        for i in 1..=2 {
            t += &format!("DCPD 1 {i} {ONE}\n");
        }
        for i in 1..=2 {
            t += &format!("DCPG 1 {i} {TWO}\n");
        }
        t
    }

    /// [`with_dcp`] with SFFORC's sensitivity rows: 3 strips and 2
    /// surfaces, 6 unit components, 1 control and 1 design variable.
    fn with_derivs() -> String {
        let z = "0.0000000000000000E+000";
        let row9 = format!("{ONE} {z} {TWO} {z} {ONE} {z} {TWO} {ONE} {z}");
        let mut t = with_dcp();
        for (key, count, len) in [
            ("FSTRU", 6, 3),
            ("FSTRD", 1, 3),
            ("FSTRG", 1, 3),
            ("FSURU", 6, 2),
            ("FSURD", 1, 2),
            ("FSURG", 1, 2),
        ] {
            for n in 1..=count {
                for j in 1..=len {
                    let extra = if key.starts_with("FSTR") {
                        format!(" {TWO}")
                    } else {
                        String::new()
                    };
                    t += &format!("{key} {n} {j} {row9}{extra}\n");
                }
            }
        }
        t
    }

    /// The 1-based line of the first `needle` in `t`.
    fn line_of(t: &str, needle: &str) -> usize {
        t[..t.find(needle).unwrap()].matches('\n').count() + 1
    }

    #[test]
    fn deriv_rows() {
        let d = parse_solver(&with_derivs()).unwrap();
        let force = ForceRow {
            cf: [1.0, 0.0, 2.0],
            cm: [0.0, 1.0, 0.0],
            cl: 2.0,
            cd: 1.0,
            cy: 0.0,
        };
        let strip = DerivRow { force, cnc: 2.0 };
        assert_eq!(d.strip_u, vec![vec![strip; 3]; 6]);
        assert_eq!(d.strip_d, vec![vec![strip; 3]; 1]);
        assert_eq!(d.strip_g, vec![vec![strip; 3]; 1]);
        assert_eq!(d.surface_u, vec![vec![force; 2]; 6]);
        assert_eq!(d.surface_d, vec![vec![force; 2]; 1]);
        assert_eq!(d.surface_g, vec![vec![force; 2]; 1]);
        // Dumps from before T323 have none.
        assert!(parse_solver(&with_dcp()).unwrap().strip_u.is_empty());
        let t = with_derivs();
        let l = |n: &str| line_of(&t, n);
        let cases: Vec<(String, String)> = vec![
            (
                t.replace("FSTRU 2 3", "FSTRU 2 4"),
                format!("line {}: FSTRU row: number 4, expected 3", l("FSTRU 2 3")),
            ),
            (
                t.replace("FSTRU 3 1", "FSTRU 4 1"),
                format!("line {}: FSTRU row: unit 4, expected 3", l("FSTRU 3 1")),
            ),
            (
                t.replace("FSTRD 1 1", "FSTRD 2 1"),
                format!("line {}: FSTRD row: control 2, expected 1", l("FSTRD 1 1")),
            ),
            (
                t.replace("FSURG 1 1", "FSURG 2 1"),
                format!("line {}: FSURG row: design 2, expected 1", l("FSURG 1 1")),
            ),
            (
                t.replace("FSTRU 1 1", "FSTRD 1 1"),
                format!("line {}: FSTRD row before every FSTRU row", l("FSTRU 1 1")),
            ),
            (
                t.replace("FSTRG 1 1", "FSURU 1 1"),
                format!("line {}: FSURU row before every FSTRG row", l("FSTRG 1 1")),
            ),
            (
                t.replace("FSURG 1 2", "FSTRU 1 1"),
                format!("line {}: FSTRU row: out of place", l("FSURG 1 2")),
            ),
            (
                t.replace("FSURG 1 2", "DCP 1"),
                format!("line {}: DCP row: after the FSTRU rows", l("FSURG 1 2")),
            ),
            (
                t.replace("DCPG 1 1", "FSTRU 1 1"),
                format!("line {}: FSTRU row before every DCPG row", l("DCPG 1 1")),
            ),
            (
                {
                    let i = t.find("FSURG 1 2").unwrap();
                    t[..i].to_string()
                },
                "FSTRU, FSTRD, FSTRG, FSURU, FSURD, FSURG rows: [18, 3, 3, 12, 2, 1], \
                 expected [18, 3, 3, 12, 2, 2]"
                    .to_string(),
            ),
            (
                t.replacen(&format!(" {TWO}\nFSTRU 1 2"), "\nFSTRU 1 2", 1),
                format!("line {}: FSTRU row: too few fields", l("FSTRU 1 1")),
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    #[test]
    fn surface_local_rows() {
        let z = "0.0000000000000000E+000";
        let mut t = with_forces();
        for j in 1..=2 {
            t += &format!("FSURFL {j} {ONE} {z} {TWO} {z} {ONE} {z} {TWO} {ONE}\n");
        }
        let d = parse_solver(&t).unwrap();
        let want = SurfaceLocalRow {
            cf: [1.0, 0.0, 2.0],
            cm: [0.0, 1.0, 0.0],
            cl: 2.0,
            cd: 1.0,
        };
        assert_eq!(d.surface_local, vec![want; 2]);
        assert!(
            parse_solver(&with_forces())
                .unwrap()
                .surface_local
                .is_empty()
        );
        let l = |n: &str| line_of(&t, n);
        let cases: Vec<(String, String)> = vec![
            (
                t.replace("FSURFL 2", "FSURFL 3"),
                format!("line {}: FSURFL row: number 3, expected 2", l("FSURFL 2")),
            ),
            (
                t.replace("FSURFL 2", "FSURF 3"),
                format!("line {}: FSURF row: out of place", l("FSURFL 2")),
            ),
            (
                t.replace("FSURF 1", "FSURFL 1")
                    .replace("FSURF 2", "FSURFL 2"),
                format!("line {}: FSURFL row before the FSURF rows", l("FSURF 1")),
            ),
            (
                t.replacen(
                    &format!(" {TWO} {ONE}\nFSURFL 2"),
                    &format!(" {TWO}\nFSURFL 2"),
                    1,
                ),
                format!("line {}: FSURFL row: too few fields", l("FSURFL 1")),
            ),
            (
                t[..t.find("FSURFL 2").unwrap()].to_string(),
                "1 FSURFL rows for 2 FSURF rows".to_string(),
            ),
            (
                t.clone()
                    + &format!("DCP 1 {ONE} {ONE} {ONE} {ONE} {ONE} {ONE} {ONE}\nFSURFL 3 {ONE}"),
                format!("line {}: FSURFL row: after the DCP rows", l("FSURFL 2") + 2),
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    /// [`with_derivs`] with AERO's totals (no bodies in the test dump).
    fn with_totals() -> String {
        let z = "0.0000000000000000E+000";
        let row9 = format!("{ONE} {z} {TWO} {z} {ONE} {z} {TWO} {ONE} {z}");
        let mut t = with_derivs();
        t += &format!("FTOT {row9} {TWO}\n");
        for n in 1..=6 {
            t += &format!("FTOTU {n} {row9}\n");
        }
        t += &format!("FTOTD 1 {row9}\nFTOTG 1 {row9}\n");
        t
    }

    #[test]
    fn total_rows() {
        let d = parse_solver(&with_totals()).unwrap();
        let force = ForceRow {
            cf: [1.0, 0.0, 2.0],
            cm: [0.0, 1.0, 0.0],
            cl: 2.0,
            cd: 1.0,
            cy: 0.0,
        };
        assert_eq!(d.total, Some(TotalRow { force, cdv: 2.0 }));
        assert_eq!(d.total_u, vec![force; 6]);
        assert_eq!((d.total_d.len(), d.total_g.len()), (1, 1));
        assert!(d.body_forces.is_empty() && d.body_dcp.is_empty() && d.body_total_u.is_empty());
        assert!(parse_solver(&with_derivs()).unwrap().total.is_none());
        let t = with_totals();
        let l = |n: &str| line_of(&t, n);
        let row9 = &t[t.find("FTOTD 1 ").unwrap() + 8..t.find("\nFTOTG").unwrap()];
        let cases: Vec<(String, String)> =
            vec![
            (
                t.replace("FTOTU 3", "FTOTU 4"),
                format!("line {}: FTOTU row: number 4, expected 3", l("FTOTU 3")),
            ),
            (
                t.replace("FTOTD 1", "FTOTD 2"),
                format!("line {}: FTOTD row: number 2, expected 1", l("FTOTD 1")),
            ),
            (
                t.replace("FTOTU 1", &format!("FTOT {row9} {ONE}\nFTOTU 1")),
                format!("line {}: FTOT row: more than 1 rows", l("FTOTU 1")),
            ),
            (
                t.replace("FTOT ", &format!("FBODY 1 {row9}\nFTOT ")),
                format!("line {}: FBODY row: more than 0 rows", l("FTOT ")),
            ),
            (
                t.replace("FTOT ", "DCPB 1 1 1 1 1\nFTOT "),
                format!("line {}: DCPB row: body 1, expected 1 to 0", l("FTOT ")),
            ),
            (
                t.clone() + &format!("BTOTU 1 {row9}\n"),
                format!("line {}: BTOTU row: more than 0 rows", t.lines().count() + 1),
            ),
            (
                t.replace("FTOTD 1", &format!("FTOTG 1 {row9}\nFTOTD 1")),
                format!("line {}: FTOTG row before every FTOTD row", l("FTOTD 1")),
            ),
            (
                t.replace("FTOT ", &format!("FTOTU 1 {row9}\nFTOT ")),
                format!("line {}: FTOTU row before every FTOT row", l("FTOT ")),
            ),
            (
                t.replace("FTOTU 1", "DCP 1\nFTOTU 1"),
                format!("line {}: DCP row: after the FBODY and FTOT rows", l("FTOTU 1")),
            ),
            (
                t.replace("FSURG 1 2", "FTOT"),
                format!("line {}: FTOT row before every FSURG row", l("FSURG 1 2")),
            ),
            (
                t[..t.find("FTOTG").unwrap()].to_string(),
                "FBODY, FTOTU, FTOTD, FTOTG, BTOTU rows: [0, 6, 1, 0, 0], expected [0, 6, 1, 1, 0]"
                    .to_string(),
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    fn with_vel() -> String {
        let mut t = with_trace();
        let ns = parse_solver(&t).unwrap().strip_forces.len();
        let six = |v: &str| [v; 6].join(" ");
        for j in 1..=ns {
            t += &format!("TPV {j} {ONE} {TWO} {ONE} {TWO}\n");
            t += &format!("TPVU {j} {} {} {}\n", six(ONE), six(TWO), six(ONE));
        }
        t
    }

    #[test]
    fn trace_velocity_rows() {
        let d = parse_solver(&with_vel()).unwrap();
        let ns = d.strip_forces.len();
        let row = TraceVelRow {
            gams: 1.0,
            vy: 2.0,
            vz: 1.0,
            dwwake: 2.0,
            gams_u: [1.0; 6],
            vy_u: [2.0; 6],
            vz_u: [1.0; 6],
        };
        assert_eq!(d.trefftz_vel, vec![row; ns]);
        assert!(parse_solver(&with_trace()).unwrap().trefftz_vel.is_empty());
        let t = with_vel();
        let l = |n: &str| line_of(&t, n);
        let last = t.lines().count();
        let tpv1 = format!("TPV 1 {ONE} {TWO} {ONE} {TWO}\n");
        let cases: Vec<(String, String)> = vec![
            (
                t.replace("TPV 2 ", "TPV 3 "),
                format!("line {}: TPV row: number 3, expected 2", l("TPV 2 ")),
            ),
            (
                t.replace("TPVU 2 ", "TPVU 3 "),
                format!("line {}: TPVU row: number 3, expected 2", l("TPVU 2 ")),
            ),
            (
                t.replacen("TPVU 1 ", "# TPVU 1 ", 1),
                format!("line {}: TPV row: TPVU row 1 missing", l("TPV 2 ")),
            ),
            (
                t.replacen(&tpv1, "", 1),
                format!("line {}: TPVU row: without its TPV row 1", l("TPVU 1 ") - 1),
            ),
            (
                t.clone() + &tpv1.replace("TPV 1", &format!("TPV {}", ns + 1)),
                format!("line {}: TPV row: more than {ns} rows", last + 1),
            ),
            (
                with_trace().replacen("TPRT 2 ", &format!("{tpv1}TPRT 2 "), 1),
                format!("line {}: TPV row before every TPRT row", l("TPRT 2 ")),
            ),
            (
                t.clone() + &format!("TPRT 1 {}\n", [ONE; 11].join(" ")),
                format!("line {}: TPRT row: out of place", last + 1),
            ),
            (
                t.lines()
                    .filter(|x| !x.starts_with(&format!("TPVU {ns} ")))
                    .map(|x| format!("{x}\n"))
                    .collect(),
                format!("TPV, TPVU rows: ({ns}, {}), expected {ns}", ns - 1),
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    fn with_far_field() -> String {
        let mut t = with_vel();
        let four = format!("{ONE} {TWO} {ONE} {TWO}");
        t += &format!("TPFF {four}\n");
        for n in 1..=6 {
            t += &format!("TPFFU {n} {four}\n");
        }
        t += &format!("TPFFD 1 {four}\nTPFFG 1 {four}\n");
        t
    }

    fn with_hinge() -> String {
        let mut t = with_far_field();
        t += &format!("HINGE 1 {TWO} {ONE} {TWO} {ONE} {TWO} {ONE} {TWO}\n");
        t += &format!("HINGED 1 1 {ONE}\nHINGEG 1 1 {TWO}\n");
        t
    }

    #[test]
    fn near_field_rows() {
        // Without bodies a DCPN row is refused.
        let t = with_hinge();
        let last = t.lines().count();
        let row = format!("DCPN 1 {ONE} {ONE} {ONE} {ONE} {ONE} {ONE} {ONE}\n");
        assert_eq!(
            err(&(t.clone() + &row)),
            format!("line {}: DCPN row: in a file without bodies", last + 1)
        );
        // bd's dump (a body): every sampled row, last; a missing row, a
        // row too many and a HINGE row after them are refused.
        // (Its second-state rows, T353, are left out here.)
        let path = crate::outputs_dir().join("bd/solver.txt");
        let bd: String = std::fs::read_to_string(path)
            .unwrap()
            .replace("\r\n", "\n")
            .lines()
            .filter(|l| !["S2", "S3", "S4"].iter().any(|p| l.starts_with(p)))
            .map(|l| format!("{l}\n"))
            .collect();
        let d = parse_solver(&bd).unwrap();
        assert!(d.second.is_none());
        assert_eq!(d.dcp_near.len(), d.dcp.len());
        assert_eq!(
            d.dcp_near.iter().map(|r| r.0).collect::<Vec<_>>(),
            d.dcp.iter().map(|r| r.0).collect::<Vec<_>>()
        );
        let lines: Vec<&str> = bd.lines().collect();
        let first = lines.iter().position(|l| l.starts_with("DCPN ")).unwrap();
        assert!(lines[first..].iter().all(|l| l.starts_with("DCPN ")));
        let without_last: String = lines[..lines.len() - 1]
            .iter()
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(
            err(&without_last),
            format!("{} DCPN rows for {} DCP rows", d.dcp.len() - 1, d.dcp.len())
        );
        let n = lines.len();
        let extra = bd.clone() + lines[n - 1] + "\n";
        assert_eq!(
            err(&extra),
            format!(
                "line {}: DCPN row: more than {} sampled rows",
                n + 1,
                d.dcp.len()
            )
        );
        let hinge = bd.clone() + &format!("HINGE 3 {ONE} {ONE} {ONE} {ONE} {ONE} {ONE} {ONE}\n");
        assert_eq!(
            err(&hinge),
            format!("line {}: HINGE row: out of place", n + 1)
        );
    }

    /// A reference dump with `\n` line ends.
    fn reference_text(case: &str) -> String {
        let path = crate::outputs_dir().join(case).join("solver.txt");
        std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
    }

    /// The text of `lines` with `\n` after each.
    fn joined(lines: &[&str]) -> String {
        lines.iter().map(|l| format!("{l}\n")).collect()
    }

    #[test]
    fn second_state_rows() {
        // plane (no body): S2STATE after the HINGEG rows, then every
        // strip, the totals, six unit rows and the sampled DCP rows.
        let plane = reference_text("plane");
        let d = parse_solver(&plane).unwrap();
        let s = d.second.as_ref().unwrap();
        assert_eq!(s.hinge.len(), 3);
        assert!(s.far_field.is_some());
        assert_eq!(s.total_d.len(), 3);
        assert!(s.total_g.is_empty());
        assert_eq!(d.ncontrol, 3);
        let dtr = std::f64::consts::PI / 180.0;
        assert_eq!(s.state.alpha, -3.0 * dtr);
        assert_eq!(s.state.beta, 4.0 * dtr);
        assert_eq!(s.state.wrot, [-0.07, 0.09, 0.02]);
        assert_eq!(s.strips.len(), d.strip_forces.len());
        assert!(s.total.is_some());
        assert_eq!(s.total_u.len(), 6);
        assert_eq!(
            s.dcp.iter().map(|r| r.0).collect::<Vec<_>>(),
            d.dcp.iter().map(|r| r.0).collect::<Vec<_>>()
        );
        let lines: Vec<&str> = plane.lines().collect();
        let n = lines.len();
        let at = |key: &str| lines.iter().position(|l| l.starts_with(key)).unwrap();
        let (state, tot, hinge) = (at("S2STATE "), at("S2TOT "), at("S2HINGE "));
        let (tpff, surf, span) = (at("S2TPFF "), at("S2SURF "), at("S2SPAN "));
        let (cdv, s3, s4) = (at("S2CDV "), at("S3TOT "), at("S4TOT "));
        let nf = d.surface_forces.len();
        assert_eq!(s.surfaces.len(), nf);
        assert!(
            lines[state..]
                .iter()
                .all(|l| ["S2", "S3", "S4"].iter().any(|p| l.starts_with(p)))
        );
        let (rows, ns) = (d.dcp.len(), s.strips.len());
        let mut cases: Vec<(String, String)> = vec![
            (
                joined(&lines[..n - 1]),
                format!(
                    "S2STRIP, S2TOT, S2TOTU, S2DCP, S2HINGE, S2TPFF, S2TOTD, S2TOTG, S2FBODY, \
                     S2SURF, S2SPAN, S2CDV, S2CDVS, S3TOT, S3TOTU, S4TOT, S4TOTU rows: \
                     [{ns}, 1, 6, {rows}, 3, 1, 3, 0, 0, {nf}, {ns}, {ns}, {nf}, 1, 6, 1, 5], \
                     expected [{ns}, 1, 6, {rows}, 3, 1, 3, 0, 0, {nf}, {ns}, {ns}, {nf}, 1, 6, 1, 6]"
                ),
            ),
            (
                plane.clone() + lines[n - 1] + "\n",
                format!("line {}: S4TOTU row: more than 6 rows", n + 1),
            ),
            (
                joined(&[&lines[..s4], &[lines[s4 - 1]], &lines[s4..]].concat()),
                format!("line {}: S3TOTU row: more than 6 rows", s4 + 1),
            ),
            (
                joined(&[&lines[..s3], &[lines[s3 - 1]], &lines[s3..]].concat()),
                format!("line {}: S2CDVS row: more than {nf} rows", s3 + 1),
            ),
            (
                joined(&[&lines[..cdv], &[lines[cdv - 1]], &lines[cdv..]].concat()),
                format!("line {}: S2SPAN row: more than {ns} rows", cdv + 1),
            ),
            (
                joined(&[&lines[..span], &[lines[span - 1]], &lines[span..]].concat()),
                format!("line {}: S2SURF row: more than {nf} rows", span + 1),
            ),
            (
                joined(&[&lines[..surf], &[lines[surf - 1]], &lines[surf..]].concat()),
                format!("line {}: S2TOTD row: more than 3 rows", surf + 1),
            ),
            (
                joined(&[&lines[..tpff - 1], &lines[tpff..]].concat()),
                format!("line {tpff}: S2TPFF row before every S2HINGE row"),
            ),
            (
                joined(&[&lines[..tpff], &lines[tpff + 1..]].concat()),
                format!("line {}: S2TOTD row before every S2TPFF row", tpff + 1),
            ),
            (
                joined(&[&lines[..hinge - 1], &lines[hinge..]].concat()),
                format!("line {hinge}: S2HINGE row before every S2DCP row"),
            ),
            (
                joined(&[&lines[..=hinge], &[lines[hinge - 1]], &lines[hinge + 1..]].concat()),
                format!("line {}: S2DCP row: out of place", hinge + 2),
            ),
            (
                plane.clone() + lines[state] + "\n",
                format!("line {}: S2STATE row: a second one", n + 1),
            ),
            (
                plane.clone() + &format!("HINGE 1 {ONE} {ONE} {ONE} {ONE} {ONE} {ONE} {ONE}\n"),
                format!("line {}: HINGE row: after the S2STATE row", n + 1),
            ),
            (
                joined(&[&lines[..state], &lines[state + 1..]].concat()),
                format!("line {}: S2STRIP row: before the S2STATE row", state + 1),
            ),
            (
                joined(&[&lines[..tot - 1], &lines[tot..]].concat()),
                format!("line {}: S2TOT row before every S2STRIP row", tot),
            ),
            (
                joined(&[&lines[..tot], &lines[tot + 1..]].concat()),
                format!("line {}: S2TOTU row before every S2TOT row", tot + 1),
            ),
            (
                joined(&[&lines[..=tot], &[lines[tot - 1]], &lines[tot + 1..]].concat()),
                format!("line {}: S2STRIP row: out of place", tot + 2),
            ),
        ];
        // bd (a body): S2STATE needs every DCPN row first.
        let bd = reference_text("bd");
        let bl: Vec<&str> = bd.lines().collect();
        let bs = bl.iter().position(|l| l.starts_with("S2STATE ")).unwrap();
        assert!(bl[bs - 1].starts_with("DCPN "));
        cases.push((
            joined(&[&bl[..bs - 1], &bl[bs..]].concat()),
            format!("line {}: S2STATE row before every DCPN row", bs),
        ));
        let bd_second = parse_solver(&bd).unwrap().second.unwrap();
        assert_eq!(bd_second.bodies.len(), 1);
        // bd has one body: a second S2FBODY row is refused.
        let fb = bl.iter().position(|l| l.starts_with("S2FBODY ")).unwrap();
        cases.push((
            joined(&[&bl[..=fb], &[bl[fb]], &bl[fb + 1..]].concat()),
            format!("line {}: S2FBODY row: more than 1 rows", fb + 2),
        ));
        for (text, want) in cases {
            assert_eq!(err(&text), want);
        }
    }

    #[test]
    fn hinge_rows() {
        let d = parse_solver(&with_hinge()).unwrap();
        assert_eq!(d.hinge, vec![(2.0, [1.0, 2.0, 1.0, 2.0, 1.0, 2.0])]);
        assert_eq!(d.hinge_d, vec![vec![1.0]]);
        assert_eq!(d.hinge_g, vec![vec![2.0]]);
        assert!(parse_solver(&with_far_field()).unwrap().hinge.is_empty());
        let t = with_hinge();
        let l = |n: &str| line_of(&t, n);
        let last = t.lines().count();
        let seven = format!("{ONE} {ONE} {ONE} {ONE} {ONE} {ONE} {ONE}");
        let cases: Vec<(String, String)> = vec![
            (
                t.replace("HINGE 1 ", "HINGE 2 "),
                format!("line {}: HINGE row: number 2, expected 1", l("HINGE 1 ")),
            ),
            (
                t.replace("HINGED 1 1 ", "HINGED 1 2 "),
                format!("line {}: HINGED row: number 2, expected 1", l("HINGED 1 ")),
            ),
            (
                t.clone() + &format!("HINGE 2 {seven}\n"),
                format!("line {}: HINGE row: out of place", last + 1),
            ),
            (
                t.clone() + &format!("HINGEG 1 2 {ONE}\n"),
                format!("line {}: HINGEG row: more than 1 rows", last + 1),
            ),
            (
                t.replacen("HINGED ", &format!("HINGEG 1 1 {ONE}\nHINGED "), 1),
                format!("line {}: HINGEG row before every HINGED row", l("HINGED ")),
            ),
            (
                t.clone() + &format!("TPFFG 1 {ONE} {ONE} {ONE} {ONE}\n"),
                format!("line {}: TPFFG row: out of place", last + 1),
            ),
            (
                with_far_field().replacen("TPFFG ", &format!("HINGE 1 {seven}\nTPFFG "), 1),
                format!(
                    "line {}: HINGE row before every TPFF row",
                    line_of(&with_far_field(), "TPFFG ")
                ),
            ),
            (
                t[..t.find("HINGEG").unwrap()].to_string(),
                "HINGE, HINGED, HINGEG rows: [1, 1, 0], expected [1, 1, 1]".to_string(),
            ),
            (
                t.replace(
                    &format!("HINGE 1 {TWO} {ONE} {TWO} {ONE} {TWO} {ONE} {TWO}"),
                    &format!("HINGE 1 {TWO} {ONE}"),
                ),
                format!("line {}: HINGE row: too few fields", l("HINGE 1 ")),
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    #[test]
    fn far_field_rows() {
        let d = parse_solver(&with_far_field()).unwrap();
        let row = FarFieldRow {
            cl: 1.0,
            cy: 2.0,
            cd: 1.0,
            spanef: 2.0,
        };
        assert_eq!(d.far_field, Some(row));
        assert_eq!(d.far_field_u, vec![row; 6]);
        assert_eq!((d.far_field_d.len(), d.far_field_g.len()), (1, 1));
        assert!(parse_solver(&with_vel()).unwrap().far_field.is_none());
        let t = with_far_field();
        let l = |n: &str| line_of(&t, n);
        let last = t.lines().count();
        let four = format!("{ONE} {TWO} {ONE} {TWO}");
        let cases: Vec<(String, String)> = vec![
            (
                t.replace("TPFFU 3 ", "TPFFU 4 "),
                format!("line {}: TPFFU row: number 4, expected 3", l("TPFFU 3 ")),
            ),
            (
                t.clone() + &format!("TPFF {four}\n"),
                format!("line {}: TPFF row: out of place", last + 1),
            ),
            (
                t.replacen("TPFFU 1 ", &format!("TPFF {four}\nTPFFU 1 "), 1),
                format!("line {}: TPFF row: more than 1 rows", l("TPFFU 1 ")),
            ),
            (
                t.clone() + &format!("TPFFG 2 {four}\n"),
                format!("line {}: TPFFG row: more than 1 rows", last + 1),
            ),
            (
                t.replacen("TPFFD 1 ", &format!("TPFFG 1 {four}\nTPFFD 1 "), 1),
                format!("line {}: TPFFG row before every TPFFD row", l("TPFFD 1 ")),
            ),
            (
                t.replacen("TPFF ", &format!("TPFFU 1 {four}\nTPFF "), 1),
                format!("line {}: TPFFU row before every TPFF row", l("TPFF ")),
            ),
            (
                with_vel().replacen("TPV 2 ", &format!("TPFF {four}\nTPV 2 "), 1),
                format!(
                    "line {}: TPFF row before every TPV and TPVU row",
                    line_of(&with_vel(), "TPV 2 ")
                ),
            ),
            (
                t.clone() + &format!("TPV 1 {four}\n"),
                format!("line {}: TPV row: out of place", last + 1),
            ),
            (
                t[..t.find("TPFFG").unwrap()].to_string(),
                "TPFFU, TPFFD, TPFFG rows: [6, 1, 0], expected [6, 1, 1]".to_string(),
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    fn with_trace() -> String {
        let mut t = with_totals();
        let ns = parse_solver(&t).unwrap().strip_forces.len();
        for j in 1..=ns {
            t += &format!(
                "TPRT {j} {ONE} {ONE} {TWO} {TWO} {ONE} {TWO} {ONE} {TWO} {ONE} {TWO} {ONE}\n"
            );
        }
        t
    }

    #[test]
    fn trace_rows() {
        let d = parse_solver(&with_trace()).unwrap();
        let ns = d.strip_forces.len();
        assert!(ns >= 2);
        let row = TraceRow {
            rt1: [1.0, 1.0, 2.0],
            rt2: [2.0, 1.0, 2.0],
            rtc: [1.0, 2.0, 1.0],
            ny: 2.0,
            nz: 1.0,
        };
        assert_eq!(d.trefftz_trace, vec![row; ns]);
        assert!(
            parse_solver(&with_totals())
                .unwrap()
                .trefftz_trace
                .is_empty()
        );
        let t = with_trace();
        let l = |n: &str| line_of(&t, n);
        let first = &t[t.find("TPRT 1 ").unwrap()..];
        let first = &first[..=first.find('\n').unwrap()];
        let last = t.lines().count();
        let cases: Vec<(String, String)> = vec![
            (
                t.replace("TPRT 2", "TPRT 3"),
                format!("line {}: TPRT row: number 3, expected 2", l("TPRT 2")),
            ),
            (
                t.clone() + &first.replace("TPRT 1", &format!("TPRT {}", ns + 1)),
                format!("line {}: TPRT row: more than {ns} rows", last + 1),
            ),
            (
                with_totals().replace("FTOTG 1", &format!("{first}FTOTG 1")),
                format!(
                    "line {}: TPRT row before every FTOTG and BTOTU row",
                    l("FTOTG 1")
                ),
            ),
            (
                t.clone() + "DCPB 1 1 1 1 1\n",
                format!("line {}: DCPB row: out of place", last + 1),
            ),
            (
                t.replace(&format!("TPRT {ns} "), "TPRT_GONE "),
                format!("{} TPRT rows, expected {ns}", ns - 1),
            ),
            (
                t.replacen(&format!("TPRT 1 {ONE}"), "TPRT 1 x", 1),
                format!(
                    "line {}: TPRT row: 'x' is not an ES25.16E3 number",
                    l("TPRT 1")
                ),
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }

    #[test]
    fn dcp_rows() {
        let d = parse_solver(&with_dcp()).unwrap();
        assert_eq!(d.dcp[1], (2, 2.0, [1.0, 1.0, 1.0, 1.0, 1.0, 2.0]));
        assert_eq!(d.dcp_d, [vec![(1, 1.0), (2, 1.0)]]);
        assert_eq!(d.dcp_g, [vec![(1, 2.0), (2, 2.0)]]);
        let t = with_dcp();
        let cases: Vec<(String, &str)> = vec![
            (
                t.replace("DCP 2", "DCP 3"),
                "line 62: DCP row: number 3, expected 2",
            ),
            (
                t.replace("DCPD 1 2", "DCPD 2 1"),
                "line 64: DCPD row: control 2, expected 1",
            ),
            (
                t.replace(&format!("DCPD 1 2 {ONE}\n"), ""),
                "line 64: DCPG row before every DCPD row",
            ),
            (
                t.replace("DCP 2 ", "DCPD 1 1 ").replace(
                    &format!("DCPD 1 1 {TWO} {ONE} {ONE} {ONE} {ONE} {ONE} {TWO}"),
                    &format!("DCPD 1 1 {TWO}"),
                ),
                "line 62: DCPD row before every DCP row",
            ),
            (
                t.replace("DCP 1 ", &format!("DCP 1 {ONE}\nFSURF 3 ")),
                "line 61: DCP row: too few fields",
            ),
            (
                t.replace("DCPG 1 1", &format!("FSURF 3 {ONE}\nDCPG 1 1")),
                "line 65: FSURF row: after the DCP rows",
            ),
            (
                t.clone() + &format!("DCP 3 {ONE}\n"),
                "line 67: DCP row: more than 2 sampled rows",
            ),
            (
                t.replace(&format!("DCPG 1 2 {TWO}\n"), ""),
                "DCP, DCPD, DCPG rows: [2, 2, 1], expected [2, 2, 2]",
            ),
            (
                t.replace("FSURF 1", "DCP 1 1 1 1 1 1 1 1\nFSURF 1"),
                "line 59: DCP row before the FSURF rows",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(err(&text), want, "{text}");
        }
    }
}
