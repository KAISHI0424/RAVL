# Porting map: AVL Fortran to RAVL Rust

Every subroutine and function of AVL 3.52 (`reference/avl-3.52/src/`) and the EISPACK routines it uses, with the Rust item it became. Update the row when you port a routine, and put a `// Ported from AVL 3.52 <file>: <ROUTINE>` comment on the Rust item. `tools/porting_map.py check` verifies that no routine is missing.

Status values: `todo` (to port), `ported`, `replace` (rewritten differently in Rust, for example plotting in the GUI), `skip` (not needed, see notes).

When a new AVL version arrives: diff the Fortran, find the changed routines here, and update their Rust items.

## AVL source files built into AVL

### `aero.f`: Forces and moments

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `AERO` | subroutine | 21 | `ravl_aero::totals::aero_totals` (`Totals`) | ported | T088: the `LFLOAD` surface totals with `CDVTOT`, BDFORC's bodies, the `IYSYM = 1` doubling and zeroing, and the `CDREF` drag along V. Bit for bit against the `FTOT*` dump rows from AVL's own `FSURF*`/`FBODY` rows on all eight dumped samples, 1e-10 from RAVL's pipeline; the totals of all 23 FT outputs of those samples and ellip match to 1e-10 (7e-16 on Linux), with the run case's CG, Mach and CDo. AVL quirks kept: `CYTOT_U` gets no `CDREF` term, and `CYTOT_A` is not a total. Hinge moments (`CHINGE`) are T099. Reference values (T366, `tests/data/refvalues`): AVL replaces an `Sref`, `Cref` or `Bref` of zero or less by 1 and gives the same listing as with 1 (RAVL equal byte for byte); a NaN `Sref` gives NaN coefficients silently and an infinite `Bref` NaN trim steps ("Cannot trim"), which RAVL refuses (`SolveError::Reference`) |
| `SFFORC` | subroutine | 180 | `ravl_aero::sfforc::vortex_force`, `ravl_aero::loads::viscous_loads` (the viscous terms as loads, `ViscousLoad`), `ravl_aero::sfforc::vortex_forces`, `ravl_aero::sfforc::vortex_forces_with` (`NearField`, `VortexState`, `VortexForce`), `ravl_aero::sfforc::strip_force`, `ravl_aero::sfforc::strip_forces` (`StripForce`), `ravl_aero::sfforc::stability_force` (`StabilityForce`), `ravl_aero::sfforc::surface_loads`, `surfaces_loads`, `surface_totals` (`Loads`, `References`), `ravl_aero::sfforc::strip_local`, `strips_local` (`StripLocal`), `ravl_aero::sfforc::strip_derivs`, `strips_derivs`, `surface_derivs`, `surfaces_derivs`, `derivs_totals` (`Derivs`, `StripDeriv`, `LoadsDeriv`), `ravl_aero::sfforc::surface_local`, `surfaces_local` (`SurfaceLocal`), `ravl_aero::sfforc::strip_viscous`, `ravl_aero::sfforc::add_viscous`, `ravl_aero::sfforc::strips_viscous` (`StripViscous`), `ravl_aero::totals::surface_viscous_drag`, `ravl_aero::hinge::hinge_moments` (`HingeMoment`) | partial | Part 1 (T318): per-vortex `FGAM` and `DCP` with `_U`, `_D`, `_G` sensitivities, far-field option (`LNFLD_WV` off); equal to AVL's `DCP` dump rows on every sampled row of the six samples to 1e-10 from RAVL's pipeline, bit for bit from AVL's own GAM and WV without bodies. Part 2 (T319): strip sums `CFSTRP`, `CMSTRP` (and the quarter-chord moment) equal AVL's `FSTRIP` rows on every strip of the six samples to 1e-10 from RAVL's pipeline, bit for bit from AVL's own GAM and WV without bodies. Part 3 (T320): stability-axis `CDSTRP`, `CYSTRP`, `CLSTRP` and their `_A` derivatives equal AVL's `FSTRIP` rows to 1e-10 from RAVL's pipeline and bit for bit on Linux from AVL's `CFSTRP`. Part 4 (T321): surface sums `CFSURF`, `CMSURF`, `CLSURF`, `CDSURF`, `CYSURF`, `C*S_A` and the `LFLOAD` totals equal AVL's `FSURF` rows on every surface of the six samples to 1e-10 from RAVL's pipeline, bit for bit on every system from AVL's `FSTRIP` rows. Part 5 (T322): spanloading `CNC` and the strip-local `CL_LSTRP`, `CD_LSTRP`, `CMC4_LSTRP`, `CA_LSTRP`, `CN_LSTRP`, `CLT_LSTRP`, `CLA_LSTRP`, `CMLE_LSTRP` equal AVL's `FSPAN` dump rows on every strip of the six samples to 1e-10 from RAVL's pipeline, bit for bit from AVL's own GAM and WV without bodies (`CA`, `CN` to 1e-15 off Linux). Part 6 (T323): the `_U`, `_D`, `_G` sensitivities of the strip sums (`CFST`, `CMST`, `CLST`, `CDST`, `CYST`, `CNC`), the surface sums and the `LFLOAD` totals equal AVL's `FSTRU`..`FSURG` dump rows on every strip, surface and variable of the six samples to 1e-10 from RAVL's pipeline; surface sums bit for bit from AVL's own strip rows. Part 7 (T357): surface-local `CF_LSRF`, `CM_LSRF`, `ENAVE`, `CL_LSRF`, `CD_LSRF` equal AVL's `FSURFL` dump rows on every surface of the six samples to 1e-10 from RAVL's pipeline, bit for bit on every system from AVL's own GAM and WV without bodies. Part 8 (T085): viscous drag from the CDCL polars (`strip_viscous`, `add_viscous`, `strips_viscous`, `StripViscous`): strip forces, moments, CNC and unit sensitivities equal the dumps of testcdcl-section and testcdcl_surface bit for bit on Linux from AVL's own GAM and WV (1e-10 from the pipeline), and the summed CDV_LSTRP is FT's CDvis; AVL's never-set `ULIFT_D`, `ULIFT_G` are taken as zero; `LNFLD_WV` on is T356. Hinge moments (T099): `CHINGE`, `CHINGE_U/D/G` equal the `HINGE*` dump rows bit for bit from AVL's own plane rows, 1e-10 from the pipeline on the five samples with controls. T356: the near-field option `LNFLD_WV` (`NearField::Total`: `WV` instead of `VV`) equals the solver dumps' `DCPN` rows of bd, supra and sub to 1e-10; without bodies both options agree bit for bit |
| `BDFORC` | subroutine | 1401 | `ravl_aero::bdforc::body_force`, `ravl_aero::bdforc::body_segment_forces` (per-segment loads, `Prepared::body_loads`), `ravl_aero::bdforc::body_forces` (`BodyForce`, its `u`), `ravl_aero::bdforc::bodies_total_u` | ported | Part 1 (T325): each body's `CFBDY`, `CMBDY`, `CLBDY`, `CDBDY`, `CYBDY` and the segments' `DCPB` equal AVL's `FBODY` and `DCPB` dump rows on bd and supra to 1e-10 from RAVL's pipeline, bit for bit from AVL's own `SRC` (CL, CD to 1e-15 off Linux); Prandtl-Glauert handling checked by the stretched-body identity. Part 2 (T326): the unit sensitivities `CFBDY_U` ... `CYBDY_U`, summed in body order, equal the `BTOTU` rows bit for bit on Linux (1e-10 elsewhere); AVL's `VEFF_U(K,K) = 1` (not 1/beta) is kept. Part 3 (T088): added to AERO's totals in body order (`ravl_aero::totals::aero_totals`) |
| `VINFAB` | subroutine | 1582 | `ravl_aero::freestream::vinfab` | ported | Returns a `Freestream` (v, dv/dalpha, dv/dbeta) instead of setting common blocks |

### `aic.f`: Vortex influence coefficients (Biot-Savart)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `VVOR` | subroutine | 22 | `ravl_aero::influence::vvor` | ported | Bit-identical to the probe on 33 lattices; one row of the loop is `fill_row`; returns the matrix row-major (point, vortex). `vvor_par` computes the rows in parallel (rayon), bit-identical to `vvor` |
| `VSRD` | subroutine | 195 | `ravl_aero::body::vsrd`, `vsrd_par` (helpers `SourceLines`, `Segment`) | ported | Bit-identical to the probe on all 30 setups: no images (T191), y and z images, regular and free-surface, planes off the origin, Mach 0 and 0.8, SRCORE > 0, 0 and < 0 (T192); `vsrd_par` runs the points in parallel and is bit-identical to `vsrd` (T199) |
| `SRDSET` | subroutine | 371 | `ravl_aero::body::srdset` | ported | Bit-identical to a probe of AVL's SRDSET on 36 setups (6 geometries, IYSYM 0/1/-1, Mach 0 and 0.8), with AVL's BLEN rule (to the node after the body's last; x = 0 after the last body) and pi = 3.14159265 (T074). `srdset_layout` reads BLEN from AVL's node slot after each body (an image's stray node included); bit-identical to a probe of AVL's INPUT then SRDSET on 14 files, 28 runs (T210) |
| `CROSS` | subroutine | 492 | `ravl_geom::Vec3::cross` (glam) | replace | bit-identical to the Fortran (probe `cross_dot`) |
| `DOT` | function | 501 | `ravl_geom::Vec3::dot` (glam) | replace | bit-identical to the Fortran (probe `cross_dot`) |
| `VORVELC` | subroutine | 508 | `ravl_aero::vortex::vorvelc` | ported | Bit-identical to the probe; keeps AVL's `PI4INV = 0.079577472` |
| `SRDVELC` | subroutine | 613 | `ravl_aero::body::srdvelc` | ported | Bit-identical to the probe on all 134 rows (T139 data), NaN and infinite values included; keeps `PI4INV`; y-mirror exact, reversal and shift properties (T073) |

### `ainput.f`: Reading .avl input files

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `INPUT` | subroutine | 21 | `ravl_io::avl::parse_avl`, `ravl_geom::mesh::Mesh::from_avl`, `ravl_aero::aic::image_planes` (YSYM = 0 and the IYSYM/IZSYM signs, T078), `building_lines` in `ravl-cli` (`ravl check --names`: the 'Building surface/body' lines of INPUT, SDUPL and BDUPL, T609) | in progress | `Mesh::from_avl` (module `ravl_geom::assemble`) lays out the MAKESURF/SDUPL loop as AVL's arrays: surfaces, strips, vortices, camber slopes, hinges and DCONTROL equal to every sample's `reference/outputs/<case>/geom.txt` bit for bit on Linux (T305), and ENCALC at zero deflection (strip axes, ENC, ENV, ENC_D, ENV_D; T306); and the bodies through `body_layout` (MAKEBODY, BDUPL with the stray node as `Body::stray_after`), equal to every dump's and the `input_bodies` probe's 55 files (T307); the strip polars CLCD and LVISCSTRP (SDUPL copies them to images) and the airfoil-thickness aft nodes XYN1, XYN2, ZLON1, ZUPN1, ZLON2, ZUPN2, equal to the `strip_polar` probe on 61 files and the `cpoml_input` probe on 139 files (7743 vortices) bit for bit on Linux; COMPONENT/INDEX kept as AVL's signed integer; LJ1SECT, LJ2SECT (never set in AVL 3.52) and LSTRIPOFF (set by SETUP) left false (T308); helpers `ravl_geom::placement::Placement::of_surface` (ADDINC) and `ravl_geom::placement::SectionInput::of_surface` (AINCS) in degrees times `DTR` (T037), helpers `header`, `sref_used`, `airfoil_range`, `name_and_numbers`, `keep_fortran` and `avl_bytes` (names cut at AVL's bytes, T274), `ravl_io::avl::Control::matches` and `ravl_io::avl::Design::find_in` (CONTROL and DESIGN name lookups on AVL's bytes, T274), `check_body_duplicate`, `read_body_shape`, `ravl_io::avl::body_shapes`, `ravl_geom::strips::section_clcd` (CLCDSEC, T243), `ravl_geom::input::StripCount::surface_limit` (ISURF = MIN(NSURF, NSMAX): AVL keeps surface 101 and then fails reading, T247), `ravl_io::avl::parse::close_body` (IBODY = MIN(NBODY, NBMAX): a body past 20 is built over body 20 and AVL's run crashes, T248), `ravl_geom::strips::outline_slots` (`OutlineSlot`: XLASEC, ZLASEC, XUASEC, ZUASEC per section slot, shared by the file's surfaces, T276), `ravl_geom::input::thickness_leftover_warnings` (T277), `ravl_geom::input::design_numbers` (each DESIGN line's variable number IDESTD, prefix matches, T263), `ravl_geom::input::control_numbers` (each CONTROL line's variable number, ICONTD, T246), `ravl_geom::input::control_slots` and `ravl_geom::input::design_slots` (`DeclSlot`: ICONX 20 CONTROL/DESIGN slots per section place, shared by the file's surfaces; lines past the 20th go to slot 20 and MAKESURF reads ICONTD(21, ISEC) and on from the next section place, equal to AVL's control data and AINC_G on 14 `iconx` scenario files, T255), `ravl_geom::input::iconx_warnings` (T255), `ravl_geom::strips::avl_surfaces` (default component LNCOMP = ISURF counting the images before, COMPONENT/INDEX, NOWAKE, NOALBE, NOLOAD; T267), `ravl_geom::input::LoadSummary::avl_text` (the summary after LOAD, WRITE 2018/2019/2024–2027, equal to AVL's text on 345 sample and scenario files, T254), `ravl_io::fortran_fmt::fortran_f` and `fortran_i` (F and I edit descriptors), `ravl_geom::input::Variables::declare` (CONTROL and DESIGN slots MIN(N, NDMAX/NGMAX), T249), `parse_avl_reading`, `check_airfoil_file`, and on the model `control_names`, `design_names`, `claf_used`, `ordered`, `x_range_used`, `range_is_full`; header, CORE, SURFACE, SECTION, NACA/AIRFOIL/AFILE, CLAF, CDCL, CONTROL, DESIGN, BODY done (T016–T022); NACA section geometry (lines 676–720) in `ravl_geom::naca::naca4` (T034), with AVL's camber-height quirk ahead of p; AFILE/AIRFOIL section camber (lines 780–799 and 884–903) in `ravl_geom::airfoil::section_airfoil` (`SectionAirfoil`, `AIRFOIL_STATIONS`), bit-identical on Linux on 34 files × 6 x/c ranges (probe `section_camber`, T200); BFILE thread line (lines 961–977) in `ravl_geom::airfoil::body_thread_line` (`BODY_STATIONS`), bit-identical on Linux on 8 body files (probe `body_thread`) and equal to AVL's FB length for all 19 scenario bodies (T201); the SECTION default flat section (lines 606–626) as `ravl_geom::section::SectionShape::flat`, each SECTION's shape from its NACA/AIRFOIL/AFILE line in `ravl_geom::section::section_shape`, with the 50-station zero-camber fallback for an AFILE that can't be read as `ravl_geom::section::SectionShape::zero_camber` (T245), checked against the assignments in AVL's source, and one `SectionShape` (`SectionKind`) for flat, NACA and AFILE/AIRFOIL sections (T203); the BFILE `X1 X2` range is read but unused, as in AVL (11 `brange` scenarios: AVL's body rows and CPOM do not change, T194); title and names cut to 80/40/16 characters like AVL's CHARACTER variables (T166); in UTF-8 files too, at AVL's byte counts, with a character the cut splits dropped whole and a warning, and control/design names matched on AVL's bytes (a 16-byte name fills DNAME; a design name over 16 bytes is compared past GNAME(K) into the next slots), equal to the names AVL's INPUT stored on 17 `utf8-names` scenario files (probe `names_input`, T274); CONTROL/DESIGN numbers read to column 120 and AVL's control-name matching (T170, checked against AVL's own listing); AFILE/BFILE file-name lines in `ravl_io::avl::file_name`, exact on 366 probe lines through AVL's own blocks (T172); AIRFOIL inline coordinates in `ravl_io::avl::airfoil_points`, exact on 207 probe blocks through AVL's own loop, including nulls, the 300-point stop and runtime errors (T173); every `READ(LINE,*)` reads the whole LINE with its inline `!` comment, as AVL does (`Line::full`; NACA designator exact on 260 probe lines, T176); surface `LRANGE` as `Surface::full_range`, checked against AVL's CPOM on 20 files (T175); misplaced-line reasons in AVL's exact words, all 16 checked against AVL's log (T177); read errors (T178) and a file ending after a keyword (T179) checked against AVL on 59 scenario files, where RAVL refuses what makes AVL hang (also an AIRFOIL with fewer than 2 points); BFILE bodies AVL drops (`NBODY - 1`) in `ravl_io::avl::body_shapes`, checked against AVL's body list on 26 files, dropping also the bodies AVL builds from a stale point count (T186); `YDUPLICATE 0.0` with nonzero iYsym refused where AVL stops, checked on 17 files (T187); `parse_avl_reading`/`parse_avl_in` read each BFILE when its line comes and drop the body at once, so later lines are misplaced as in AVL, checked against AVL's misplaced lines (T189); CDCL ordering (`CdCl::ordered`, `is_unordered`, `lmin_lmax`) and the 'previous section defined with no polar' warning, exact against AVL's printed polars on 50 CDCL lines (T188); AFILE files read at their line with AVL's zero-camber fallback (`check_airfoil_file`), refusing the files AVL crashes or hangs on, checked against AVL on 14 files (T197); the bodies of a loaded file as INPUT builds them (MAKEBODY, BDUPL per body): `ravl_geom::input::body_layout` (T215); files that are not UTF-8 read as Latin-1 bytes, as AVL reads them, in `ravl_io::avl::parse_avl_bytes_in_checking` (`ravl_io::text`), names cut at AVL's byte positions on 7 scenario files (T196); GETCAM/AKIMA messages at each AFILE, AIRFOIL and BFILE line (LEFIND, SINVRT counts, SEGSPL stops, AKIMA hangs) in `ravl_geom::input::check_shape`, run by `ravl_geom::input::load_avl_bytes` through the parser hook `ravl_io::avl::parse_avl_bytes_with`, equal to AVL's log on 18 scenario files (T202); the SEGSPL first- and last-point stops pinned against AVL on 7 more (AIRFOIL, AFILE clockwise too, BFILE; T231) |
| `RDLINE` | subroutine | 1260 | `ravl_io::lexer::significant_lines` | ported | exact (256 columns, tabs are not blanks, blanks before an inline `!` kept), checked on 378 probe lines (T160); lines split like gfortran's records, at LF, CR LF or a lone CR (`ravl_io::lexer::records`, 500 probe records, T174); UTF-8 files cut at AVL's 256 bytes in `ravl_io::lexer::significant_lines_in` (`avl_cut`; a split character dropped with `split_line_warnings`), and the `CONTROL`/`DESIGN` numbers at byte 120, T278 |
| `TOUPER` | subroutine | 1298 | `ravl_io::lexer::keyword` | ported | with `KEYWD = LINE(1:4)` |

### `airutil.f`: Airfoil utilities (camber line extraction)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `READBL` | subroutine | 21 | `ravl_io::coords::read_coordinates`, `ravl_io::userio::read_reals_from_records` | ported | one element (AVL calls it with NBLDS = 1); domain line read but not kept; exact multi-line `READ(LU,*)`, checked on 168 probe files (T165); AVL's stop on more than 300 points (IBX) is a warning in `ravl_io::avl::parse::file_points_warning`, at the same 6 AFILE/BFILE scenario files where AVL stops (T230) |
| `GETCAM` | subroutine | 215 | `ravl_geom::airfoil::getcam`, `Camber`, `GETCAM_DEFAULT_POINTS` | ported | bit-identical on Linux on 40 airfoil and body files × 5 cases, LEFIND and SINVRT failures included (probe `getcam`), and on 10 awkward outlines (repeated points, open trailing edge, clockwise, circle, thin, large, rotated, coarse, reflexed; probe `getcam_awkward`, AVL's garbage and NaN on a repeated nose point included, T204); no 500-point limit |
| `LEFIND` | subroutine | 272 | `ravl_geom::airfoil::lefind` | ported | bit-identical on all 24 sample airfoils (probe `lefind_normit`) |
| `NORMIT` | subroutine | 305 | `ravl_geom::airfoil::normit` | ported | bit-identical on all 24 sample airfoils (probe `lefind_normit`) |

### `amake.f`: Geometry: surfaces, strips, vortices, bodies

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `MAKESURF` | subroutine | 21 | `ravl_geom::section::blended_slope`, `ravl_geom::span::section_arc_lengths`, `ravl_geom::span::span_nodes_by_section`, `ravl_geom::span::span_nodes_uniform`, `ravl_geom::placement::place_interval`, `ravl_geom::placement::surface_intervals`, `ravl_geom::strips::surface_span_nodes`, `ravl_geom::strips::interval_strips`, `ravl_geom::strips::surface_strips`, `ravl_geom::strips::strip_polar`, `ravl_geom::strips::surface_strip_polars`, `ravl_geom::strips::strip_vortices`, `ravl_geom::strips::surface_vortices`, `ravl_geom::strips::surface_camber_slopes`, `ravl_geom::strips::surface_controls`, `ravl_geom::strips::surface_design_gradients` (AINC_G, T263), `ravl_geom::strips::surface_thickness_nodes` (`PanelNodes`: XYN1, XYN2, ZLON1, ZUPN1, ZLON2, ZUPN2, T275), `ravl_geom::input::thickness_leftover_warnings` (leftover-outline warning, T277), `ravl_geom::input::design_counts` (NDESIGN so far, T263), `ravl_geom::strips::surface_area` (SSURF, CAVESURF, T268), `ravl_geom::strips::avl_surfaces` (`AvlSurface`: LNCOMP, LFWAKE, LFALBE, LFLOAD, LSSURF, LVNC, LVALBE, LVCOMP; T267), `ravl_geom::input::control_counts` (NCONTROL so far, T253), `ravl_geom::input::Variables::add` (NDMAX/NGMAX stops, T249), `ravl_io::avl::parse::surface_limit_warnings`, `ravl_io::avl::parse::check_section_spans`, `ravl_io::avl::parse::check_section_count` | partial | thickness nodes (USE_CPOML block, lines 555–578) bit-identical on Linux on every printed vortex of the files' own surfaces in probe `cpoml_input` (135 files including 6 `thickness` scenario files), including AVL's use of the left section's point count for the right section's outline, which reads an earlier surface's leftover outline in a shared section slot (`ravl_geom::strips::outline_slots`, 4 `thickness` scenario files, T276) (T275); design sensitivities AINC_G (lines 312–332 and 386–391) bit-identical on Linux on every printed strip of the 8 sample and 8 `designs` scenario files with design variables (probe `encalc_input`, T263), images copying theirs (line 811); controls (lines 300–310, 393–461 and 541–550: VHINGE, PHINGE, VREFL per strip and DCONTROL per vortex, through GAINDA, XLED, XTED in `StripControl`) bit-identical on Linux to AVL's INPUT on the 37 samples with controls and 18 `controls-geom` scenario files (probe `control_input`, T246), including AVL's default hinge built from the written leading edges plus the scaled chords, and MIN(1, MAX(0, NaN)) = 0 at a zero chord (gfortran -O on Linux); camber slopes SLOPEC and SLOPEV (lines 517–528) bit-identical on Linux at every printed vortex of the 95 files of probe `vortex_input` (the 84 of T244 and 11 `afile` files: found, missing, short and unreadable airfoil files), with section shapes from `ravl_geom::section::section_shape` (T245); vortices (lines 491–534: RV1, RV2, RV, RC, RS, DXV, CHORDV) bit-identical on Linux to AVL's INPUT on the 84 files of `strips_input` (probe `vortex_input`, T244), vortex counts and first indices equal; strip polars (lines 469–490: CLCD and LVISCSTRP bit-identical to AVL's INPUT on all 55 samples and 6 cdcl scenario files, CLAFC to AVL's own lines on 2250 inputs; probe `strip_polar`, T243); strips (lines 89–226 at surface level and 334–385: RLE1, RLE2, RLE, CHORD1, CHORD2, CHORD, WSTRIP, TANLE, TANTE, AINC1, AINC2, AINC) bit-identical on Linux to AVL's own INPUT on all 55 samples and 29 scenario files (probe `strips_input`, T221), including AVL's YPT(501) = YCP(1) overlap at exactly 500 strips; SCALE, TRANSLATE and ANGLE applied to each section interval (lines 273–298: leading edges, chords, incidences, CHSIN/CHCOS, width) bit-identical on Linux on 600 probe intervals (probe `section_place`, T037); section arc lengths and the per-section spanwise nodes (lines 101–150) bit-identical on Linux on 54 layouts (probe `span_nodes_a`, T220); with a surface Nspanwise (lines 152–226) bit-identical on 76 layouts and the same 24 stops (probe `span_nodes_b`), and `ravl check` stops on 14 scenario files exactly where AVL does (`ravl_geom::input::check_spanwise`, T219); camber slope between sections (lines 517–528) bit-identical on Linux on 648 probe calls (probe `camber_slope`, T208); KCMAX/KSMAX overflow messages (lines 82–90) as `ravl check` warnings matching AVL on 9 scenario files (T214); the section-Nspan sum overflow (lines 112–121, STOP) refused like AVL on 10 scenario files (T217); fewer than 2 sections (lines 74–77, STOP) refused like AVL on 9 scenario files (T218); strips and vortices: T038, T039 |
| `MAKEBODY` | subroutine | 608 | `ravl_geom::body::body_nodes`, `body_nodes_at` (one node per given fraction, for `ravl stl` bodies at a chosen resolution, T662), `BodyNodes`, `BODY_NODE_LIMIT`, `body_size`, `BodySize`; overflow warning `ravl_io::avl::parse::body_node_limit_warning`, NLMAX stop and node count `ravl_io::avl::parse::close_body` and `body_nodes` (T250); `Nbody` 0, 1 and negative: `ravl_geom::input::empty_body_warnings`, and BDUPL's stray node for `Nbody` 0 (in build_bodies), equal to AVL's nodes on 10 `empty-bodies` files (probe `input_bodies`, T259) | ported | nodes and radii (lines 630–680) bit-identical on Linux on 6 shapes × 7 layouts, the KLMAX cap and NaN radii included (probe `body_nodes`, T205); length, area and volume (lines 681–705) bit-identical on the same cases (probe `body_size`) and equal to AVL's FB rows on the `brange` and `bfile` scenarios (T206); all bodies of a file with AVL's LFRST/NL/NLNODE numbering in `build_bodies` (`BodySpec`, `BodyLayout`), bit-identical on Linux to AVL's own INPUT on 45 files (probe `input_bodies`, T209); the KLMAX overflow message is a `ravl check` warning on the Nbody line, matching AVL on 8 scenario files (T211) |
| `SDUPL` | subroutine | 712 | `ravl_geom::Vec3::mirror_y` (point mirroring only; also `ravl_geom::loft::IndexedMesh::mirrored_y` and `mirror_triangles_y`, the image of an STL mesh with its winding reversed, T640), `ravl_geom::input::StripCount::add` (surface-, strip- and vortex-array stops), `ravl_geom::strips::image_strips` (image strips), `ravl_geom::strips::image_vortices` (image vortices), `ravl_geom::strips::image_controls` (image control data), `ravl_geom::strips::image_surface_name` (image names), `ravl_geom::strips::avl_surfaces` (image flags copied, T267), `ravl_geom::strips::image_thickness_nodes` (T270) | partial | image strips of `YDUPLICATE` planes off y = 0 (y = 1 and 2) and with symmetry planes bit-identical on Linux on the 15 `sym-images` scenario files of probe `strips_input` (T272); image thickness nodes (lines 870–880: XYN1/XYN2 swapped and mirrored, ZLON/ZUPN swapped between edges) bit-identical on Linux on 1031 printed image vortices of probe `cpoml_input` (T270); image names (STITLE(NN)(1:K) // ' (YDUP)', CHARACTER*40) equal to AVL's on all 84 probe image surfaces and byte for byte on 10 `image-names` scenario files, Latin-1 and UTF-8 included (T260); image controls (lines 814–824 and 862–866: VHINGE and PHINGE mirrored, VREFL kept, DCONTROL times -VREFL) bit-identical on Linux on every printed image strip of probe `control_input`, including the +0.0 data of variables declared after the surface (T253); image vortices (lines 841–860: RV1/RV2 swapped and mirrored, RV, RC, DXV, CHORDV, SLOPEC, SLOPEV) bit-identical on Linux to every printed image vortex of probe `vortex_input` (T252); AVL never sets an image's RS (nor reads RS anywhere), so it stays 0; The "Surface array overflow" stop (lines 720–724) on 4 `nfmax` scenario files (T247); image strips (lines 776–832) bit-identical on Linux to AVL's 84 image surfaces in probe `strips_input`, image TANTE left at 0 as AVL leaves it (T251); the point mirroring `-Y + YOFF`, and the "Strip array overflow" and "Vortex array overflow" stops as `ravl check` refusals quoting AVL (4 scenario files in T241, 7 in T242, with the strip check first on a tie) |
| `BDUPL` | subroutine | 890 | `ravl_geom::body::bdupl`, `BodyImage`, `BODY_NAME_LIMIT`, `ravl_io::avl::parse::close_body` (body-array and body-node stops) | ported | the "Body array overflow" stop as a `ravl check` refusal on 3 `nbmax` scenario files (T248); its NLMAX check on the image's NVB nodes while it writes NVB + 1 (a warning when that stray node passes 500, T250); exact against AVL's own BDUPL on 7 bodies (probe `bdupl`: nodes, radii, size, name cut to 40, and the stray node AVL writes after the image); image names and lengths equal AVL's FB rows on the `bfile` YDUPLICATE scenarios (T207) |
| `ENCALC` | subroutine | 957 | `ravl_geom::normals::strip_axes` (`StripAxes`, `SAXFR`), `ravl_geom::normals::vortex_normals` (`VortexNormals`), `ravl_geom::normals::normal_derivatives` (ENC_D, ENV_D), `ravl_geom::normals::design_derivatives` (ENC_G, ENV_G), `ravl_geom::normals::design_terms` (AINC_G * DELDES), `ravl_geom::mesh::Mesh::from_avl` (per strip and vortex, T306; with AINC_G, ENC_G, ENV_G as `Strip::incidence_g`, `VortexElement::normal_control_g`, `normal_vortex_g`, equal to probe `encalc_input` on its 21 files with design variables, T315) | partial | design deflections (lines 1072-1075, 1117-1120: AINC_G * DELDES added to the angle one by one) bit-identical on Linux for ENC, ENV, ENC_G and ENV_G on every printed vortex of the 16 files with design variables at DELDES(n) = n + 2 (probe `encalc_deldes`, T265); design sensitivities ENC_G and ENV_G (lines 1083-1104, 1128-1149) bit-identical on Linux on 575 nonzero vortex-design pairs of probe `encalc_input` (testdes, supra, d81 and 8 `designs` scenario files), zero where AVL's are, copying AVL's ENV_G that takes its stretch from ENC (T263); control derivatives ENC_D and ENV_D (lines 1038-1045, 1139-1178) bit-identical on Linux on 1494 nonzero vortex-control pairs of probe `encalc_input`, images included, and zero where AVL's are (T264); normals ENC and ENV at no deflection (lines 1033-1137) bit-identical on Linux on every printed vortex of probe `encalc_input`, images included; AVL 3.52 does not turn ENC/ENV by a control deflection (those lines are commented out), only ENC_D/ENV_D carry it (T262); strip axes (lines 966-1003: ESS, ENSY, ENSZ, XSREF, YSREF, ZSREF) bit-identical on Linux on every printed strip of probe `encalc_input` (113 files, images included, NaN on a zero-width strip; T261) |

### `amass.f`: Mass file reading and mass properties

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `MASINI` | subroutine | 21 | | todo |  |
| `MASGET` | subroutine | 54 | `ravl_io::mass::parse_mass`, `MassFile::properties`, `ravl_geom::solids::mass_cg` | ported | reading (T026); totals, CG, inertia about the CG (T027); parameter lines (`Lunit = value unit`) read exactly by `quantity`, checked on 400 probe lines (T157); CG in `.avl` units before the UNITL scaling, for moving STL solids (T658) |
| `MASPUT` | subroutine | 331 | `ravl_io::run::mass::put_mass` | ported | `MSET i` (T058): `MassValues::from_file` gives `RMASS0`, `RINER0` (products negated), `XYZMASS0`, `GEE0`, `RHO0` (`MASINI`'s without a mass file; masses adding up to zero give AVL's infinite/NaN CG and NaN inertias), `mset_cases` the cases `MSET i` names. Saved cases equal the reference AVL's byte for byte on the 9 samples with `.mass` and `.run` files and 4 scenarios (`tests/data/mset/`) |
| `MASSHO` | subroutine | 360 | `ravl_io::mass::MassFile::report` | ported | text matches AVL for all 10 sample mass files |
| `APPSHO` | subroutine | 392 | `ravl_io::mass::MassFile::apparent_report` | ported | the "Apparent mass, inertia" block equals AVL's start-up log character for character on all 10 samples with a mass file, and AVL's MASS command output on 4 scenario runs with a 33-byte inertia unit and a 32-byte mass unit (`tests/data/appsho`, T294) |
| `APPGET` | subroutine | 420 | `ravl_geom::apparent::apparent_mass` (`ApparentMass`) | ported | AMASS and AINER bit-identical on Linux on all 157 files AVL loads of probe `appget_input` (the `encalc_input` files, `sym-images`, `ydup-iysym`, `degenerate-solve`), at UNITL 1, 0.3048 and 1.609344 (gfortran's `x**5` is `(x*x*x)*(x*x)`); 24 files with vertical fins, 69 with images; zero-width strips give NaN sums as in AVL (T293) |
| `UNITSET` | subroutine | 487 | `ravl_io::mass::MassFile::derived_units`, `ravl_io::mass::MassFile::avl_inertia_unit`, `ravl_io::mass::properties::unitset_cut` | ported | names cut to 32 bytes in AVL; kept whole by `derived_units`, cut by `unitset_cut` for the mass summary (T290); `avl_inertia_unit` counts the partial bytes AVL's `UNCHM`/`UNCHL` keep after a cut inside a character (`MassFile::unit_partial_bytes`, T297) |

### `amode.f`: MODE menu, eigenmode analysis and system matrices

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `MODE` | subroutine | 21 | `ravl_dyn::runchk::ill_posed_message`, `ravl_dyn::modetime::time_menu`, `ravl_dyn::modetime::time_settings_listing`, `ravl_dyn::modemenu::mode_entry_line`, `ravl_dyn::modemenu::mode_menu`, `ravl_dyn::modemenu::select_run_case`, `ravl_dyn::modemenu::arguments_first_integer`, `ravl_dyn::modemenu::overlay_command`, `ravl_dyn::modemenu::default_eig_name`, `ravl_dyn::modemenu::mode_session` | partial | the N/C commands' "Skipping ill-posed run case" line, byte for byte against a recorded session (T845); the `T` command (time-integration settings) byte for byte against two recorded sessions (T859, tests/data/modetime); the entry line, the menu text and "* Option not recognized" byte for byte against two recorded sessions (T920, tests/data/modemenu); the run-case selection with its stale `IINPUT(1)` against two recorded sessions (T898, tests/data/modecase); the `D` overlay toggle against a recorded session (T899, tests/data/modeoverlay); the menu loop for the commands that need no eigenmodes or plots (numbers, `?`, M, T, D, G, Z, unknown, blank) against a whole recorded session (T921, tests/data/modesession); N, C, S, SC, W and the plot commands are not in the loop yet |
| `EIGLST` | subroutine | 621 | `ravl_dyn::listing::mode_list` | ported | all 39 listings (312 modes) of the 9 reference logs with a mass file reprinted byte for byte from AVL's numbers; RAVL's eigenvectors equal AVL's printed ones after one complex scale per mode (EISPACK leaves them unscaled) to the printed digits plus 2e-4 of the largest component (T848) |
| `EIGOUT` | subroutine | 655 | `ravl_dyn::eigen::eig_file` | ported | text only (no file open or overwrite prompt): all 9 reference eig.txt files byte for byte from their values and the .avl title (T844) |
| `EIGINP` | subroutine | 706 | `ravl_dyn::eigen::read_eig_file` | ported | text in, no file open: bit for bit against the `eiginp` probe (EIGINP copied verbatim) on the 9 sample eig.txt files and 24 scenario files (split pairs, nulls, slash, repeat counts, out-of-range run cases, the 12-value cap, read errors kept with the values before them, files of fewer than 3 lines that stop AVL); the list-directed read is `ravl_io::userio::read_items_from_records` (T850) |
| `RUNCHK` | subroutine | 763 | `ravl_dyn::runchk::run_check` | ported | every reference run case passes; a recorded MODE session (tests/data/runchk) skips a shared-constraint case with AVL's message byte for byte and writes only the passing cases (T845) |
| `SYSMAT` | subroutine | 784 | `ravl_dyn::sysmat::sysmat` (`SysInputs`, `StateSpace`, `Missing`), `ravl_dyn::sysmat::refusal_text`, `ravl_aero::modeinputs::sys_inputs` (its inputs from a trimmed run case) | ported | ASYS, BSYS and RSYS bit-identical on Linux to AVL's on all 39 run cases of the 9 samples with mass and run files, fed the inputs SYSMAT read (`sys.txt`, tools/sysdump, T374/T839); the run case's extra CL_a, CL_u, CM_a, CM_u terms checked against equal changes of the totals' derivatives (T338); the refusal text byte for byte against a recorded MODE session (tests/data/modezero, T858) |
| `APPMAT` | subroutine | 1253 | `ravl_dyn::sysmat::appmat` | ported | Etkin's approximate decoupled system (no apparent mass, despite the name); AAPP, BAPP and RAPP bit-identical on Linux to AVL's on all 39 run cases of the 9 samples with mass and run files, fed the state the SC command's own EXEC left (`sys.txt` APP* rows); AVL leaves RSYS's rows 1-8 as the previous S command set them, which `appmat`'s `r_before` keeps (T339); from RAVL's own trim in the sysdump session's order, A, B and R to 1e-10 of peak on all 39 run cases (T852) |
| `SYSSHO` | subroutine | 1531 | `ravl_dyn::listing::sys_text` | ported | the S and SC text of all 39 run cases of the 9 samples (reference/outputs/<case>/sys-text.txt, kept by tools/sysdump/run.sh) byte for byte from sys.txt's matrices, on every system (G12.4 needs no libm) (T849) |
| `EIGSOL` | subroutine | 1571 | `ravl_dyn::eigen::eigenvalues`, `ravl_dyn::eigen::eigenmodes` | ported | EISPACK RG replaced by faer's general eigensolver (faer's order, not EISPACK's) with AVL's ETOL filter: from `sysmat` fed `sys.txt`'s inputs, all 312 eigenvalues of the 9 samples' eig.txt (39 run cases) to their 8 printed digits, none extra (T106); eigenvectors of unit 2-norm (RG leaves them unscaled), real for real modes, conjugate for a conjugate pair as EIGSOL stores them, A v = lambda v to 1e-10 of the norms (T843) |
| `RUNLST` | subroutine | 1641 | `ravl_dyn::listing::run_list` | ported | all 36 tables of the 9 reference session logs with a mass file byte for byte from RAVL's own trims (EXEC's PARVAL update), round-off zeros (below 1e-9, 58 fields, beta of the body samples) excepted (T851) |
| `PARMOD` | subroutine | 1713 | `ravl_dyn::parmod::parmod`, `ravl_dyn::parmod::parameter_listing`, `ravl_dyn::parmod::check_parameter`, `ravl_dyn::parmod::set_parameter` | ported | recorded MODE `M` sessions (tests/data/parmod: lists of plane, supra and b737; every command on plane; run-case commands on supra) byte for byte, and MODE's table after them (T854), and OPER's `M` on its run case (T893, tests/data/operparmod); the Mach command's endless loop stops instead (`ParmodStop::MachLoop`); the value checks and setting a value for one or all cases are also separate functions (T894) |

### `aoml.f`: OML surface pressures (CPOM)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `CPOML` | subroutine | 23 | | todo |  |
| `CPTHK` | subroutine | 48 | | todo |  |
| `CPDUMP` | subroutine | 177 | | todo |  |
| `SRCPANEL` | subroutine | 412 | | todo |  |
| `DUMPMARKET` | subroutine | 453 | | todo |  |

### `aoper.f`: OPER menu (run cases, execution, output commands)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `OPER` | subroutine | 21 | `ravl_geom::input::shared_constraints`, `ravl_geom::input::shared_constraint_message`, `ravl_aero::exec::Session` (`execute_all`, `CaseOutcome`: XX, T752; `clear_state`: I, T775; `set_reference`: RE's X, Y, Z, T779; `set_cdref`: RE's CD, T782), `ravl_aero::oper::oper_menu`, `ravl_aero::oper::oper_prompt`, `ravl_aero::oper::oper_session`, `ravl_aero::oper::save_or_fetch` (private: `S`, `F`), `ravl_aero::refmenu::reference_menu` (`RE`), `ravl_aero::operx::execute` (`X`), `ravl_aero::operx::execute_all` (`XX`), `ravl_aero::oper::LISTINGS`, `ravl_aero::oper::oper_session` (`W`, `MRF`), `ravl_aero::operx::last_listing_as` | partial | XX's well-posedness check (`LCERRI`): variables sharing a constraint make the run case unsolvable; XX prints three list-directed lines and skips it. Byte for byte against a recorded plane session (`tests/data/conset/`, T333). AVL quirk: X tests `LCERR`, which is never set, so X runs EXEC on a shared constraint anyway. No reference run case shares one (89 cases); the refused variables equal CONLST's `**` rows (proptest). EXEC's "Illegal constraint index" cannot be reached from the menus or RUNGET and is not ported. The menu text (header, CONLST table, command list, prompt) byte for byte against five recorded sessions (T927, tests/data/opermenu). The run-case commands (number, `+`, `-`, `N`, `L`) against a recorded session (T928, tests/data/opercase). `S` and `F` (save, overwrite asked, fetch with `RUNGET`'s messages and the title list, open and read errors) against a recorded supra session, the saved files equal to AVL's (T931, tests/data/operfile); after a failed fetch the prompt keeps the run-case count label 800 printed. `M` calls `ravl_dyn::parmod::parmod` on `IRUN`, against the recorded tests/data/operparmod session from OPER's entry (T937). `RE` (`ravl_aero::refmenu::reference_menu`, `ravl_aero::refmenu::reference_listing`, `ravl_aero::refmenu::References`): every item, asked values read list-directed (a bad one asked again on the same line), against a recorded bd session byte for byte with the run cases equal to AVL's `L` (T939, tests/data/operref); the `Y` slip stores OPER's local `YREF`, which AVL leaves unset and RAVL starts at 0. `X` (`ravl_aero::operx::execute`, `ravl_aero::operx::OperSolver`): `EXEC` in the session, label 191's stored values, the setup messages (only those of the flags AVL resets, `ravl_aero::operx::setup_messages`, `ravl_aero::exec::Prepared::avl_rebuilds`; `RE`'s X, Y, Z reset the solver's body setup, T974, tests/data/opersetup; on bd the rate derivatives follow, T975, tests/data/operrebody; a Mach change between run cases rebuilds all, T976, tests/data/opermach), the steps and the outputs the print flags choose, against a recorded plane session apart from round-off numbers (T960, tests/data/operx); a failed trim stops the replay. `I` clears the solver session's state (T961, replaying T776's tests/data/operi session through `oper_session`); any command not in `ravl_aero::oper::NOT_PORTED` prints "* Option not recognized" (tests/data/operunknown). The listing commands (`ravl_aero::oper::LISTINGS`, `ravl_aero::operx::last_listing`) print the last solution to the screen, or "* Execute flow calculation first!" without one (`LSOL`: cleared by `I`, a failed `X`, `RE` items and `O`'s `Z`, `CC`, `CW`, `CS`), against a recorded plane session (T962, tests/data/operlist), and to files through `GETFILE` (T963, tests/data/operlistfile). `XX` (`ravl_aero::operx::execute_all`) executes every run case in order with the shared-constraint message for an unsolvable one, and goes on past a failed trim after its steps and message (T977, tests/data/operxxfail), the outputs showing the current case's title as AVL's `RTITLE(IRUN)` does, against a recorded plane session with three cases apart from round-off numbers, the cases afterwards equal to AVL's `L` (T964, tests/data/operxx). `W` asks for the forces file ("Enter forces output file: " and the open file's name), opens a typed name anew (an old file is rewritten) and appends to the open file after a blank line ("No action taken." without one), writing the listings the print flags choose; the file is forgotten when OPER is entered again (`LWRIT`); against a recorded plane session with both files equal to AVL's apart from round-off numbers (T965, tests/data/operw). AVL writes `W`'s listings without a solution too (whatever its arrays hold); RAVL stops there. `MRF` switches every later listing (screen, file, `W`; not `FSB`) to the machine-readable writers until OPER is left, with `MRFTOT`'s debug line on the screen, against a recorded plane session apart from round-off numbers (T967, tests/data/opermrf); entering OPER sets `LSOL` false, so the listings need a new `X` |
| `CONLST` | subroutine | 856 | `ravl_geom::input::constraint_table` (any run case), `ravl_geom::input::variable_table` (the default run case after `LOAD`) | ported | The table OPER prints for a run case (FORMAT 1010, 1020, 1030): each variable's `VARKEY`, the `CONNAM` of its constraint `ICON`, that constraint's `CONVAL` in G12.4 and `**` when two variables share a constraint. The default table equals AVL's byte for byte on all 398 sample and scenario files that both load (101 with controls, up to 30; 6 with names cut inside a UTF-8 character; `tests/data/oper-controls.txt`, T273); the first table of each of the 89 run cases the 55 reference sessions show equals AVL's log byte for byte (48 with values, T332); `**` and the refusal of an `ICON` that names no constraint are checked by hand |
| `CONSET` | subroutine | 888 | `ravl_aero::oper::conset` (private; reached through OPER's session) | ported | OPER's variable commands (`A`, `B`, `R`, `P`, `Y`, `D1`..`Dn`, with or without the constraint key and value on the line; the constraint menu, FORMAT 1081/1082, when the key is missing or unknown; READR's re-ask on a bad number) byte for byte against a recorded supra session, with each run case's `ICON` and `CONVAL` checked (T932, `tests/data/operconset/`). RAVL pick: a blank value line asks again like the missing value |
| `EXEC` | subroutine | 995 | `ravl_aero::exec::operating_point`, `ravl_aero::exec::body_rates`, `ravl_aero::exec::solve`, `ravl_aero::exec::solve_with_body_setup`, `ravl_aero::exec::Prepared` (`new`, `solve`, `vortex_forces`), `ravl_aero::exec::body_setup_reference` (`session_body_reference`), `ravl_aero::exec::Session` (`enter`), `ravl_aero::exec::constraint_residuals`, `ravl_aero::exec::newton_system`, `ravl_aero::exec::exec` (`TrimStep`, `Trimmed`, `TrimError`), `ravl_aero::exec::exec_with_setup` (the Newton loop on a kept setup, T784), `ravl_aero::exec::trim_listing`, `ravl_aero::exec::case_constraints`, `ravl_aero::exec::store_converged`, `ravl_aero::exec::Session` (`exec`, `start`: AVL's `ALFA`, `BETA`, `WROT`, `DELCON` kept between run cases, T756) | partial | Run cases whose every variable is set directly (alpha, beta, the rates, each deflection): the reference point, `CDREF` and Mach from the run case, then the solver chain. The roll and yaw rates are the solution of the two rate residuals (`LSA_RATES`, `LNASA_SA`: stability axes and standard-axis signs by default); AVL reaches it by its Newton loop, to rounding. Checked against every number of the FT output of vanilla2, circle and square (7e-16 of the largest total) and against the ST output's alpha, beta, rate and control derivatives by stepping the run case (T330), then against the FT output of all 43 untrimmed reference cases (T331). AVL quirk found in T098: `EXEC` rebuilds the bodies' setup (`SRDSET`, `VSRD`; flag `LSRD`) only when the Mach number changes, so a later run case of a session that moves the centre of gravity keeps the first case's reference point in the body terms of its rate derivatives (OPER's `RE` menu `X`, `Y`, `Z` rebuild it, the `M` menu's keep it, T777). `solve` sets the bodies up about the case's own point; `solve_with_body_setup` with `session_body_reference` follows a session that runs the cases in order, as the reference outputs were made (bd2 and bdc cases 2 to 7 differ by up to 3e-4 in the rate derivatives otherwise). `Session` keeps the setup between the cases it solves and drops it on `reset_body_setup` (OPER's `RE` menu `X`, `Y`, `Z`, which `set_reference` does, and OPTGET); all 89 reference cases run through one session per sample equal `solve_with_body_setup` bit for bit (T708). The Newton loop for trimmed cases is T334 and T335 `constraint_residuals` is the Newton system's `VRES` for every constraint: at the state each of the 89 reference FT outputs prints, every constraint of its run case (46 trimmed: alpha by CL, beta and controls by the moments) is met to 3e-14 (T707) `newton_system` is the Newton system (`VSYS`): every row of all 17 iterations AVL ran for run case 1 of six samples (`tools/probes/exec/`) to 1.2e-15 of the row's peak, and central differences on plane and on bd off symmetry to 3e-11, apart from AVL's two missing terms (CY row: `CDREF*VINF_B(2)`; CL row: the bodies' `-CD` in `CLTOT_A`), which the test pins (T334) `exec` is the Newton loop (direct settings, `EPS` 2e-5, `DMAX` limits with AVL's messages, `NITMAX`): replaying all 55 reference sessions case by case from the state the previous case left, every one of the 89 run cases ends at the state its FT output prints to 1.4e-14, in AVL's number of iterations (187), with `trim_listing` giving AVL's printed steps (FORMAT 1902/1905) byte for byte apart from round-off steps, and run case 1 of the six probe samples builds its systems at AVL's states (T335), also with OPER's options R and A (T754, T755), with design changes set (testdes, T765) and in sessions trimmed from a sideslipped state (vanilla, bd, T764). `store_converged` is label 191's `PARVAL` update: after executing every run case of the 16 samples with run files in order, RAVL's saved run file equals AVL's byte for byte apart from round-off rates (T750). `Prepared` holds what AVL keeps between Newton iterations (influence matrices, factorization, unit solutions, body setup): one setup per trim, and every state it solves equals `solve_with_body_setup` bit for bit (T751). A `Session` keeps its setup between run cases at the same Mach number and points, as AVL keeps `LAIC`, `LVEL` and `LSRD`; `execute_all` equals fresh setups exactly (T768). A NaN or infinite target runs all 20 iterations on NaN steps and ends with "Trim convergence failed" as AVL does, against recorded plane sessions (`tests/data/trimnan/`, T760): the convergence test keeps a NaN step, and a Newton system holding a NaN gives a NaN step. A singular Newton system (a control that moves nothing) stops with `TrimError::Singular` where AVL divides by zero and goes on with NaN (`tests/data/trimsing/`, T767). Not ported yet: `ITRIM` (trim setups, T094) |
| `OPTGET` | subroutine | 1422 | `ravl_aero::exec::AxisOptions` (`A`, `R`), `ravl_aero::exec::Session` (`check_options`: `Z`, `CC`, `CW`, `CS` reset `LAIC`, `LSRD`, `LVEL`, T780), `ravl_aero::exec::setup_options` (private: the options a setup is built with), `ravl_aero::exec::clamp_core` (`CoreItem`: the clamps on typed `CC`, `CW`, `CS` values, T783), `ravl_geom::normals::clamp_span_axis`, `ravl_geom::mesh::Mesh::from_avl_with_span_axis`, `ravl_aero::exec::Session::keep_setup_for` (`S`, T786), `ravl_aero::options::options_menu`, `ravl_aero::options::options_listing`, `ravl_aero::options::OperOptions` (`new`, `axis_options`) | partial | The `A` and `R` items switch the stability-axis rate constraints and standard-axis signs (T754, T755). A file whose image planes or vortex core sizes (`CORE` line: `VRCOREC`, `VRCOREW`, `SRCORE`) differ from the last case's resets the session's setup, so it is built again about the case's own reference point, as AVL does after `Z`, `CC`, `CW`, `CS`: recorded vanilla and bd sessions with `cw 0.5` between two trims give AVL's ST to every printed digit (`tests/data/optreset/`). Not ported: AVL's clamps of the typed values (`CC` to [0, 5], `CW` to [0, 10], `CS` to 5 in size), the print flags (`P`, `H`, `D`), `T` (trailing-leg forces). `clamp_core` gives AVL's stored value for every typed core size of a recorded vanilla session (`tests/data/coreclamp/`: out of range, infinities, NaN of each sign; a NaN becomes the upper limit, and `CS` takes its sign). `S` (T786) stores the spanwise axis's chordwise fraction clamped to [0, 1] (`clamp_span_axis`; NaN becomes 1) and runs `ENCALC` again with no flag reset: `Mesh::from_avl_with_span_axis` builds the moved axes and `Session::keep_setup_for` keeps the setup for that mesh; recorded supra and b737 sessions with `s 0.5` between two trims give AVL's FT and every strip number of FS but the C.P. (`tests/data/spanaxis/`). The menu itself (format 1110 listing, every item, `P`'s logicals, `Z`'s list-directed reads over blank lines, the asked values and their clamps, "Item not recognized") through OPER's `O` against a recorded supra session byte for byte, without solving; the start values (profile drag on with a `CDCL` polar) against two more files (T938, `tests/data/operoptions/`). Through OPER's `X` the menu's `Z` and core sizes reach the next setup (`ravl_aero::operx::execute`), against a recorded testdes session with a ground plane and `CW` (T970, `tests/data/operz/`); a moved `S` rebuilds the solver's mesh and keeps its setup at the next `X` (`ravl_aero::operx::OperSolver`'s `span_axis`), against a recorded supra session with `FS` (T971, `tests/data/operspan/`) |
| `CFRAC` | subroutine | 1692 | `ravl_dyn::parmod::run_fraction` | ported | through PARMOD's lists (T854) |
| `RCOPY` | subroutine | 1722 | `ravl_io::run::read::RunTables::copy_case` | ported | PARMOD's `+` and `-` (T854) and OPER's (T928); RAVL's tables hold ICON, CONVAL, PARVAL and RTITLE (ITRIM and the eigenmodes live elsewhere) |
| `GETFILE` | subroutine | 1753 | `ravl_aero::oper::write_listing` (private; reached through OPER's listing commands) | ported | The file name from the command line or asked (`ASKS`; blank: the screen), in the `RunFiles` folder: an existing file asks "Append/Overwrite/Cancel" (`A`/`a` appends, `O`/`o` overwrites, anything else prints "* Data not written"), a new one is created, one that cannot be opened prints "* Filename error *"; a recorded plane session (new file, append, overwrite, two cancels, a name asked, a missing folder) replayed with the files equal to AVL's apart from round-off numbers (T963, `tests/data/operlistfile/`) |

### `aoutmrf.f`: Machine-readable (MRF) output

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `MRFTOT` | subroutine | 21 | `ravl_aero::mrf::total_forces_mrf` | ported | The head of every MRF force and derivative file (T102): file id, title (60 bytes), counts (I6), symmetry lines only for an image plane, references, axes, run title (40 bytes), OUTTOT's numbers in ES23.15 (`ravl_io::fortran_fmt::fortran_es`), the control and design lists. AVL's numbers through it give all 89 `ft-<n>.txt` of the 55 samples byte for byte |
| `MRFSURF` | subroutine | 131 | `ravl_aero::mrf::surface_forces_mrf` | ported | The `FN` MRF file (T388): MRFTOT-like head (references, axes), then per surface two lines of ES23.15 numbers with labels: the forces referred to Sref, Cref, Bref (side force CYSURF in stability axes, where the text has CFSURF(2)) and the surface's own cl, cd, cdv. AVL's numbers through it give `mrf/fn-1.txt` of the six solver samples byte for byte |
| `MRFBODY` | subroutine | 188 | `ravl_aero::mrf::body_forces_mrf` | ported | The `FB` MRF file (T389): head (axes, references), the body count in `(I4,1X,A)`, then per body its name and one `I4,1X,9(ES23.15)` line (length, area, volume, CL, CD, Cm, CY, `DIR*Cn`, `DIR*Cl`). AVL writes `BTITLE(N)` with `N` never set in MRFBODY, which gives 40 NUL bytes in every reference file; RAVL writes the body's stripped name. AVL's numbers through it give `mrf/fb-1.txt` of the six solver samples byte for byte apart from that line |
| `MRFSTRP` | subroutine | 239 | `ravl_aero::mrf::strip_forces_mrf` | ported | The `FS` MRF file (T388): per surface a head in fixed `(3(I4),2X,A)` fields (they run together past 999), the surface's numbers, then one I4 + 14 ES23.15 line per strip. The C.P. is written raw (999 only for cl = 0; the text bounds it to (-1, 2)). AVL's numbers through it give `mrf/fs-1.txt` of the six solver samples byte for byte but for the last digit of a recomputed C.P. |
| `MRFELE` | subroutine | 319 | `ravl_aero::mrf::element_forces_mrf` | ported | The `FE` MRF file (T389): head, then per surface its full 40-byte name, counts, loads (side force CYSURF) and local loads; per strip its head in fixed `(3(I4),2X,A)` fields, geometry and loads; per vortex its midpoint, `DXV`, camber slope and `dCp`. AVL's numbers through it give `mrf/fe-1.txt` of the six solver samples byte for byte |
| `MRFHINGE` | subroutine | 405 | `ravl_aero::mrf::hinge_moments_mrf` | ported | The `HM` MRF file (T393): head (axes), `Sref, Cref`, the control count in `(I4,2X,A)`, then per control `CHINGE` in ES23.15 and the 16-byte name. AVL's numbers through it give `mrf/hm-1.txt` of the six solver samples byte for byte |
| `MRFCNC` | subroutine | 443 | `ravl_aero::mrf::spanload_mrf` | ported | The `CN` MRF file (T711): heading, the strip count in `(I4,3X,A)`, then per strip the first vortex's bound-leg midpoint, `CNC`, local `cl`, chord, width and area in ES23.15. AVL's numbers through it give `mrf/cn-1.txt` of the six solver samples byte for byte |
| `MRFVM` | subroutine | 486 | `ravl_aero::mrf::shear_bending_mrf` (`ShearHeader`) | ported | The `VM` MRF file (T395): title (60 bytes), Mach, alpha, CLtot, beta, Sref, Bref, the surface count, then per surface its name (40 bytes), `(2(I4,1X),3X,A)` number and strip count, the y range and the curve (root, strips, tip) in ES23.15. AVL's numbers through it give `mrf/vm-1.txt` of the six solver samples byte for byte |
| `MRFVM` | subroutine | 486 | | todo |  |

### `aoutput.f`: Formatted text output of results

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `OUTTOT` | subroutine | 21 | `ravl_aero::outtot::total_forces_text` (`TotalForceHeader`), `ravl_aero::outtot::total_force_values` (`TotalForceValues`), `ravl_aero::operx::symmetry_lines`, `ravl_aero::operx::with_symmetry` | ported | The `FT` command's listing as text (T359). The symmetry-plane lines go to the terminal (`WRITE(*,...)`), not to the file, so the text has none; `symmetry_lines` gives them and OPER's session puts them after `# Vortices` on the screen, or alone on the screen for a file (T969, tests/data/opersym); the control and design lists each follow a blank line, even when empty. AVL's own numbers through the writer give the six solver samples' `text/ft-1.txt` byte for byte; RAVL's own listing equals them in every line without rounding noise and differs elsewhere only in the sign of a printed zero |
| `OUTTOT2` | subroutine | 142 | | todo |  |
| `OUTSURF` | subroutine | 266 | `ravl_aero::outsurf::surface_forces_text` (`surface_force_rows`, `SurfaceForceRow`) | ported | The `FN` listing (T348): per surface `SSURF`, `CLSURF`, `CDSURF`, `CMSURF(2)`, `CFSURF(2)`, `DIR*CMSURF(3)`, `DIR*CMSURF(1)`, `CDSURF-CDVSURF`, `CDVSURF`, then `SSURF`, `CAVESURF`, `CL_LSRF`, `CD_LSRF`, `CDVSURF*SREF/SSURF`; names cut to 40 bytes and stripped. The surface loads and `CDVSURF` are `Solution::surfaces` and `Solution::surface_cdv`. AVL's numbers through it give `text/fn-1.txt` of the six solver samples byte for byte |
| `OUTBODY` | subroutine | 332 | `ravl_aero::outbody::body_forces_text` (`body_force_row`, `BodyForceRow`, `BodyForceHeader`) | ported | The `FB` listing (T361): the run case's state (OUTTOT's numbers; `q'c/2V` prints `qc/2V`) and one line per body: length, area, volume, `CLBDY`, `CDBDY`, `CMBDY(2)`, `CFBDY(2)`, `DIR*CMBDY(3)`, `DIR*CMBDY(1)`, the name cut to 40 bytes and stripped. AVL's numbers through it give `text/fb-1.txt` of the six solver samples byte for byte, and so does RAVL's own listing |
| `OUTSTRP` | subroutine | 414 | `ravl_aero::outsurf::strip_forces_text` (`strip_force_blocks`, `SurfaceStrips`, `StripForceRow`, `StripForceRow::xcp`) | ported | The `FS` listing (T347): per surface its counts, area and chord, the OUTSURF loads, then each strip's `RLE`, chord, area, `CNC`, `DWWAKE`, `CLT_LSTRP`, `CL_LSTRP`, `CD_LSTRP`, `CDV_LSTRP`, `CMC4_LSTRP`, `CMLE_LSTRP` and the centre of pressure `0.25 - CMC4/CL` (999 when `CL` is 0 or outside (-1, 2); the MRF file keeps the raw value). `Solution::strip_cdv` and `Solution::dwwake` carry the strip values. AVL's numbers through it give `text/fs-1.txt` of the six solver samples byte for byte |
| `OUTSTRPB` | subroutine | 502 | `ravl_aero::outstrpb::strip_forces_body_text` (`body_strip_blocks`, `BodyStripSurface`, `BodyStripRow`) | ported | The `FSB` listing (T385): each surface's body-axis `CFSURF`, `CMSURF` (`DIR` on x and z), then per strip the quarter-chord point, chord, area, dihedral `-ATAN2(ENSY,ENSZ)/DTR`, incidence, `CF_LSTRP`, `CM_LSTRP`, `CN_LSTRP`, `CA_LSTRP`. FORMAT 215's `' ',A` gets no item, so a lone blank line follows the strip heading. AVL writes no MRF file; AVL's numbers come from the FSB probe (T714) and give `text/fsb-1.txt` of the six solver samples byte for byte; RAVL's own numbers are the probe's to 1e-12 of each column's largest (worst 4.5e-14) |
| `OUTELE` | subroutine | 585 | `ravl_aero::outele::element_forces_text` (`element_blocks`, `ElementSurface`, `ElementStrip`, `ElementRow`) | ported | The `FE` listing (T349): per surface the OUTSURF loads, per strip its leading edge, chord, incidence, width, area, dihedral `-ATAN2(ENSY,ENSZ)`, `CL/CD/CDV/CN/CA_LSTRP`, `CNC`, `DWWAKE`, `CMLE/CMC4_LSTRP`, and per vortex its bound-leg midpoint, `DXV`, `SLOPEC` and `DCP` (`Solution::dcp`). AVL's numbers through it give `text/fe-1.txt` of the six solver samples byte for byte |
| `OUTHINGE` | subroutine | 678 | `ravl_aero::outhinge::hinge_table` (`HingeRow`), `ravl_aero::outhinge::hinge_moment_dimensional` | ported | The `HM` command's table as text (T358): `Chinge` and the deflection in `G12.4`, and the moment `Chinge*(rho V^2/2)*Sref*Cref` unless the run case's density and velocity are both exactly 1. AVL's full-precision numbers through the writer give AVL's `text/hm-1.txt` byte for byte for the six solver samples (18 controls) and a session with unit velocity and density (`tests/data/hinge-table`); RAVL's hinge moments (now in `exec::Solution::hinges`) equal `mrf/hm-1.txt` to 1.4e-14 of each sample's largest; RAVL's own table equals AVL's in the 9 control lines whose numbers are not rounding noise in AVL |
| `OUTCNC` | subroutine | 742 | `ravl_aero::outsurf::spanload_text` (`spanload_rows`, `SpanloadRow`) | ported | The `CN` spanloading file (T386), its full form (AVL 3.52 hard-wires `ANS = 'F'`): per strip the first vortex's bound-leg midpoint, `CNC`, `CL_LSTRP`, `CHORD`, `WSTRIP`, the area, as `8(F12.6,1X)` (the last blank not written). AVL's numbers through it give `text/cn-1.txt` of the six solver samples byte for byte |
| `DERMATM` | subroutine | 796 | `ravl_aero::dermatm::body_moment_derivatives` (`BodyMomentDerivatives`) | partial | The matrix of the `SM` command (T391): CL, CY, CD as in DERMATS, the body-axis moments `DIR*CMTOT(1)`, `CMTOT(2)`, `DIR*CMTOT(3)` by alpha, beta, `p'b/2V`, `qc/2V`, `r'b/2V` (no alpha term of their own) and by every control and design variable, the neutral point, and the spiral parameter of the body-axis moments. Equal to AVL's `mrf/sm-1.txt` of the six solver samples: 366 values to 1e-12 of each column's largest (worst 1.2e-14). AVL's machine-readable listing leaves the `CDg*` row out of the design block (the screen listing has it). The text printout is `ravl_aero::outst::body_moment_derivatives_text` (T392): AVL's numbers through it give `text/sm-1.txt` of the six solver samples byte for byte. The MRF printout is `ravl_aero::mrf::body_moment_derivatives_mrf` after MRFTOT's head (T397): AVL's numbers through it give `mrf/sm-1.txt` of the six solver samples byte for byte |
| `DERMATS` | subroutine | 1204 | `ravl_aero::dermats::stability_rates` (`StabilityRates`), `ravl_aero::dermats::force_derivatives` (`ForceDerivatives`, `StabilityDeriv`), `ravl_aero::dermats::moment_derivatives` (`MomentDerivatives`), `ravl_aero::dermats::variable_derivatives` (`VariableDerivative`), `ravl_aero::dermats::stability_summary` (`StabilitySummary`, `neutral_point`, `spiral_parameter`), `ravl_aero::outst::stability_derivatives_text` (`VariableColumn`) | partial | Part 1 (T336): CL, CY, CD by alpha, beta, p', q, r' match all 23 ST outputs of the dumped samples and ellip to 1e-10 (6e-16 on Linux); central differences confirm them. AVL quirks kept: `WROT_A` misses `DIR` (wrong sign in standard axes at nonzero roll/yaw rate), bodies add no alpha derivative at fixed force, `CYTOT_U` has no `CDREF` term. Part 2 (T337): Cl', Cm, Cn' by alpha, beta, p', q, r' and the control and design rows (CLd ... Cnd, CLg ... Cng) match the same 23 ST outputs to 1e-10 (1e-15 on Linux; 65 control and 10 design columns), confirmed by central differences. The neutral point `XNP` and the spiral parameter `BB` (T098): equal to all 89 reference ST outputs (1e-13 chords and 5e-14 relative; limits 1e-11 and 1e-9), with AVL's `-1.0E30` where the lift slope is exactly zero or `|CR_RZ*CN_BE|` (per unit rate) is not above 0.0001 (26 outputs have no spiral parameter). What `XNP` is (T372): `Xref - Cref*CM_AL/CL_AL` divides by the lift slope, while the pitching-moment slope moves with the reference point by the body-axis z-force slope (without the baseline drag `CDREF`, which AERO adds to the force only). So `Cm_alpha` about `XNP` is zero only at zero angle of attack, and `XNP` depends a little on the reference point it is computed about (up to 1.4e-3 chords on the samples). The MRF printout (T102): `ravl_aero::mrf::stability_derivatives_mrf` after MRFTOT's head gives all 89 `st-<n>.txt` of the 55 samples byte for byte from AVL's numbers, and RAVL's own files for the six solver samples to 1e-10 of each line's largest number (worst 6e-15). The text listing (T368): AVL's numbers through `stability_derivatives_text` after OUTTOT's listing give the six solver samples' `text/st-1.txt` byte for byte; names print in `A12`, the variable rows wrap after 30 controls or 20 design variables as Fortran's format reversion does. |
| `DERMATB` | subroutine | 1644 | `ravl_aero::dermatb::body_axis_derivatives` (`BodyAxisDerivatives`, `BodyAxisDeriv`) | partial | The matrix of the `SB` command (T097): CX, CY, CZ, Cl, Cm, Cn by u, v, w, by `pb/2V`, `qc/2V`, `rb/2V` and by every control and design variable, from AERO's `CFTOT_U`, `CMTOT_U`, `CFTOT_D`, `CMTOT_D`, `CFTOT_G`, `CMTOT_G` with the listing's signs (`DIR` once for each of the row's and the variable's axes that is x or z, a minus for the velocities) and the rates' `2/BREF`, `2/CREF`. Equal to AVL's MRF listing `mrf/sb-1.txt` of the six solver samples: 360 values, 18 control and 6 design columns, worst 2e-15 of a column's largest value (limit 1e-12). The text printout is `ravl_aero::outsb::body_axis_derivatives_text` (T369): AVL's numbers through it give `text/sb-1.txt` of the six solver samples byte for byte. The MRF printout is `ravl_aero::mrf::body_axis_derivatives_mrf` after MRFTOT's head (T398): AVL's numbers through it give `mrf/sb-1.txt` of the six solver samples byte for byte. Against DERMATS (T373): the ST matrix follows from the SB one to rounding (RAVL's in both axis conventions, and AVL's own `mrf/sb-1.txt` against `st-1.txt`), given what AVL leaves out of the stability-axis forces: the baseline drag `CDREF` is in `CFTOT_U` but not in `CLTOT_U` and `CYTOT_U`, and the bodies' and the baseline drag's share of lift and drag does not turn with alpha (`CLTOT_A`, `CDTOT_A`) |
| `DUMPIT` | subroutine | 1955 | | todo |  |
| `GETSA` | subroutine | 1983 | `ravl_aero::outtot::axis_type` (`AxisOptions::dir`) | ported | The axis line (`SATYPE`, 50 bytes) and `DIR` (T359) |

### `aplotmd.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `PLOTMD` | subroutine | 21 | | replace | plotting, replaced by the GUI |
| `EVREAL` | subroutine | 682 | | replace | plotting, replaced by the GUI |
| `EVNORM` | subroutine | 703 | | replace | plotting, replaced by the GUI |
| `PLOTMODE` | subroutine | 746 | | replace | plotting, replaced by the GUI |
| `PLEMAP` | subroutine | 1018 | | replace | plotting, replaced by the GUI |
| `TETRAN` | subroutine | 1137 | | replace | plotting, replaced by the GUI |

### `aplottp.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `PLOTTP` | subroutine | 21 | | replace | plotting, replaced by the GUI |

### `aplotvl.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `PLOTVL` | subroutine | 21 | | replace | plotting, replaced by the GUI |
| `SELSURF` | subroutine | 601 | | replace | plotting, replaced by the GUI |
| `PVLINI` | subroutine | 778 | | replace | plotting, replaced by the GUI |
| `PLOTGEOM` | subroutine | 873 | | replace | plotting, replaced by the GUI |
| `PLOTLINES` | subroutine | 1928 | | replace | plotting, replaced by the GUI |

### `arrow3d.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `ARWSET` | subroutine | 2 | | replace | plotting, replaced by the GUI |
| `ARWPLT` | subroutine | 119 | | replace | plotting, replaced by the GUI |

### `asetup.f`: AIC setup, solution of the vortex system

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `SETUP` | subroutine | 21 | `ravl_aero::prandtl_glauert` (BETM line only), `ravl_aero::lattice::{horseshoes, control_points, bound_points}` (the VVOR arguments), `ravl_aero::aic::normalwash_aic` (`Aic`: AICN and LVNC before LUDCMP, rows in parallel; `image_planes`, `core_size` from the header), `ravl_aero::body_setup::body_velocities` (`body_lines`: SRDSET on the mesh's bodies, then VSRD at RC and RV: `WCSRD_U`, `WVSRD_U`; `source_core`), `ravl_aero::velsum::velocity_matrices` (`VelocityMatrices`: WC_GAM at RC and WV_GAM at RV without each horseshoe's own bound leg; its WC_GAM gives the AIC bit for bit, T082), `ravl_aero::operx::setup_messages` (its messages, by flag) | partial | the body velocities equal probe `setup_bodies` bit for bit on Linux on 14 files with bodies × 3 variants (Mach, XYZREF, IYSYM 1; T240); the normalwash AIC matrix equals AVL's `solver.txt` for vanilla, plane, bd and b737 bit for bit on Linux (every LVNC flag, row sum, diagonal and printed entry; T078); `BETM = SQRT(1.0 - AMACH**2)`, with Mach outside [0,1) an error instead of NaN; the lattice views equal every sample's `geom.txt` VORT rows bit for bit on Linux (T310); reference AIC and unit solutions in `reference/outputs/<case>/solver.txt` (T077) |
| `GUCALC` | subroutine | 147 | `ravl_aero::unit::unit_rhs`, `ravl_aero::unit::unit_solutions`, `ravl_aero::unit::control_unit_rhs`, `ravl_aero::unit::control_unit_solutions`, `ravl_aero::unit::design_unit_rhs`, `ravl_aero::unit::design_unit_solutions`, `ravl_aero::unit::all_unit_solutions` (`UnitSolutions`: all three from one LU factorization, as `SETUP` factors once; bit for bit the same on every sample, T787) | ported | `GAM_U_0` without bodies: right-hand sides as GUCALC builds them, LU solve plus one step of iterative refinement (not in AVL), equal to AVL's `solver.txt` to 1e-10 for vanilla, plane and b737 (T313), and for bd with its bodies' `WCSRD_U` added to the right-hand sides (T314); the control derivatives `GAM_U_D` equal AVL's for every control of the four samples to 1e-10 (T080); the design derivatives `GAM_U_G` equal AVL's for every design variable of testdes and supra to 1e-10 (T315) |
| `GDCALC` | subroutine | 261 | `ravl_aero::gdcalc::control_state_rhs`, `ravl_aero::gdcalc::control_state_solutions`, `ravl_aero::gdcalc::design_state_rhs`, `ravl_aero::gdcalc::design_state_solutions` | ported | `GAM_D` and `GAM_G` solved at a flight state from `VINF`, `WROT` and the bodies' `WCSRD_U` (LU plus one refinement step), equal to AVL's `GDD`/`GDG` dump rows at two flight states for every control and design variable of the six solver samples to 1e-10; the right-hand sides checked against AVL's AIC rows times AVL's solution (T316). AVL's `EXEC` overwrites the result with `GAMSUM`'s sums |
| `MUNGEA` | subroutine | 324 | | todo |  |
| `MUNGEB` | subroutine | 350 | | todo |  |
| `GAMSUM` | subroutine | 373 | `ravl_aero::gamsum::gamsum` (`Circulation`, `Flow`), `ravl_aero::gamsum::body_strengths` | ported | GAM, GAM_U, GAM_D, GAM_G and the bodies' SRC, DBL, every sum in AVL's order: bit for bit on Linux from AVL's own unit solutions, and to 1e-10 from RAVL's, on vanilla, plane, bd and b737 at one flight state (T081) |
| `VELSUM` | subroutine | 447 | `ravl_aero::velsum::velsum` (`Velocities`, `PointVelocities`) | ported | The horseshoes' own part VC, VV, VC_U, VV_U is kept for SFFORC (T318). WC, WV on every vortex, the bodies' WCSRD, WVSRD, and WC_U, WV_U, WC_D, WV_D, WC_G, WV_G on the sampled rows equal AVL's `solver.txt` at one flight state on vanilla, plane, bd, b737, testdes and supra: bit for bit on Linux from AVL's own circulation (samples without bodies; bd and supra to 1e-12), and to 1e-10 from RAVL's (T082) |

### `atpforc.f`: Trefftz-plane forces

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `TPFORC` | subroutine | 22 | `ravl_aero::tpforc::trefftz_trace` (`TraceStrip`, `TraceStrip::from_points`), `ravl_aero::tpforc::strip_circulations` (`StripCirculation`), `ravl_aero::tpforc::trace_velocities` (`TraceVelocity`), `ravl_aero::tpforc::far_field` (`FarField`, `FarFieldValues`) | ported | Part 1 (T327): the wake trace `RT1`, `RT2`, `RTC` and normals `NY`, `NZ` of every strip equal the solver dump's `TPRT` rows on all six solver samples (421 strips, b737 at Mach 0.78) bit for bit on Linux. Part 2 (T328): `GAMS`, `VY`, `VZ`, `DWWAKE` and their unit sensitivities equal the `TPV`/`TPVU` rows bit for bit on every system from AVL's own circulation and trace, and to 1e-10 from RAVL's pipeline; images checked against mirrored wake copies, AVL's subtracted sensitivities for the double image kept. Part 3 (T329): `CLFF`, `CYFF`, `CDFF`, `SPANEF` and all their `_U`, `_D`, `_G` sensitivities equal the `TPFF*` rows bit for bit from AVL's circulation and trace (1e-10 from RAVL's pipeline), and AVL's printed FT Trefftz line for vanilla's five run cases and ellip to 1e-10 (1e-15 seen) |
| `PGMAT` | subroutine | 393 | `ravl_aero::tpforc::pg_matrix` (`PgMatrix`, `PgMatrix::apply`) | ported | T327: exact (signed zeros too) at alpha = beta = 0 as TPFORC uses it; `P_M`, `P_A`, `P_B` match central differences, and P is a rotation at Mach 0 (proptest) |

### `atrim.f`: Trim setup

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `TRMSET` | subroutine | 22 | `ravl_io::run::flight::setup_start` (private), `ravl_io::run::flight::level_flight`, `ravl_io::run::flight::level_flight_recompute`, `RunTables::level_flight_setup`, `ravl_io::run::flight::looping_flight`, `ravl_io::run::flight::looping_flight_recompute`, `RunTables::looping_flight_setup`, `ravl_aero::trimmenu::trim_menu` (`TrimKind`, `TrimContext`), `ravl_aero::trimmenu::trim_listing` | ported | `C1` (T094): the setup from label 100 and the recompute after each menu command (label 5) equal the TRMSET probe (T370, 60 states) bit for bit with glibc, messages text for text; `C1`, `B 30`, `C 0.6` on plane and b737 then `S` give AVL's run file byte for byte (`tests/data/level-flight`). `C2` (T095): equals the C2 probe (`trmset_c2.f`, 60 states) the same way; `C2`, `R 500`, `L 2` on plane and b737 then `S` give AVL's run file byte for byte (`tests/data/looping-flight`). The interactive menu itself (prompts, `+`/`-`/`N`, `X`/`Y`/`Z`/`P`, repeated keys for all cases) are not ported yet. The menu itself (label 10 listing, formats 2000/2005/2105; every command, `ASKR` re-asks, refusals, doubled keys for all cases, `+`, `-`, selection, `N`) through OPER's `C1` and `C2` against a recorded supra session byte for byte, the run cases afterwards equal to AVL's `L` (T934, T935, `tests/data/opertrim/`). Not kept: `ITRIM` (the tables have no field for it) |

### `autil.f`: Math utilities

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `M3INV` | subroutine | 21 | `ravl_dyn::autil::m3inv` | ported | Matrices as `[row][column]` |
| `RATEKI3` | subroutine | 91 | `ravl_dyn::autil::rateki3` | ported | Matrices as `[row][column]` |
| `ROTENS3` | subroutine | 162 | `ravl_dyn::autil::rotens3` | ported | Matrices as `[row][column]` |

### `avl.f`: Main program, top-level menu and setup

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `AVL` | program | 21 | `ravl_io::case::load`, `ravl_io::case::companion_path`, `ravl_dyn::modetime::TimeSettings::default` | partial | Start-up file loading (T060): INPUT, then the `.mass` and `.run` files named from the `.avl` file (`KDOT = INDEX(FILDEF,'.')`, applied to the file name only), MASGET/RUNGET open and read errors leave AVL's defaults; the menu loop comes with the session; the eigenmode-animation time defaults DTIMED, DTMOVIE, TMOVIE (T859) |
| `PLINIT` | subroutine | 448 | | todo |  |
| `PLPARS` | subroutine | 554 | | todo |  |
| `DEFINI` | subroutine | 666 | | todo |  |
| `PARSET` | subroutine | 750 | `ravl_geom::input::control_rows` (`ControlRow`: VARKEY and CONNAM of controls, T279), `ravl_geom::input::variable_table`, `ravl_geom::input::declared_controls` (DNAME slots), `ravl_io::run::tables::Variable::name` (with `Variable::key`, `Constraint::name`, `Constraint::key`, `control_constraint_key`, `Parameter::name`, T057), `ravl_io::run::names::RunNames::new` (VARNAM/CONNAM with controls, T181) | partial | Control keys `D<n>` plus the first 8 bytes of DNAME, and constraint names (the first 12), equal to AVL's on 398 files (T273); fixed names and keys checked against the avl.f text and all 16 sample `.run` files (T057). LCONDEF/LDESDEF flags: with the solver |
| `PARNSET` | subroutine | 870 | `ravl_io::run::tables::Parameter::unit` | ported | Unit names from `UnitNames` (mass file or defaults); CG keeps AVL's literal `Lunit` (T057) |
| `VARINI` | subroutine | 909 | | todo |  |
| `RUNINI` | subroutine | 933 | `ravl_io::run::tables::RunCase::initial` | partial | One run case's defaults from `CaseDefaults`; the case counters (IRUN, NRUN, IRUNE, IRUNT) and the message come with the session (T057) |
| `RUNGET` | subroutine | 1015 | `ravl_io::run::lines::RunLines::next_line`, `ravl_io::run::names::RunNames::variable` (with `constraint`, `parameter`), `ravl_io::run::read::read_run` | ported | Line classes, case index and title (T180); name lookups (T181: PARN is CHARACTER*8, so `visc CL_u`/`visc CM_u` set `visc CL_a`/`visc CM_a`; an empty name finds the first entry), probe `runget` runs RUNGET itself on all samples and scenarios; values, NRUN and read errors in `ravl_io::run::read::read_run` (T182: a null value stores the previous CONV/PARV); probe `runget_lines` matches on 8,858 lines. Blank index (AVL crashes) gives `IndexMissing`; a `:` in columns 1-3 reads blanks in front (AVL reads outside LINE). Name matching and values: T181, T182. Files are read as bytes (`read_run_bytes`, `RunLines::next_line_bytes`, T233): Latin-1 fallback, cuts and name matches on the file's bytes (against `AvlFile::control_name_bytes`); a UTF-8 character split by a cut is dropped NaN and infinite values in every kind of line (constraint values, deflections, Mach, CG, CDo, in gfortran's spellings) read as AVL reads them, the sign of `-NaN` included (probe section t01_nan_values, T766). |
| `RUNSAV` | subroutine | 1148 | `ravl_io::run::write::write_run` | ported | Run cases as AVL saves them (T059): byte for byte equal to the reference AVL's `OPER`/`S` output on 16 samples and 11 scenarios (`tests/data/runsav/`); an unset title is 40 zero bytes and an unset constraint (`ICON = 0`) 12 zero bytes and `0.00000`, as that build wrote. Round trip: titles over 38 bytes come back cut (RUNSAV writes two blanks before them), and `visc CL_u`/`visc CM_u` come back in `visc CL_a`/`visc CM_a` (PARN), as in AVL |
| `LOWRIT` | function | 1175 | `ravl_aero::oper::save_or_fetch` (private; OPER's `S`) | ported | "File  NAME  exists.  Overwrite?  Y" with `FNAME(1:K)` up to and including the name's first blank; any answer but one starting with `N` or `n` (a blank one too) overwrites. Byte for byte against a recorded supra session (T931, `tests/data/operfile/`) |
| `AOCFIL` | subroutine | 1191 | | todo |  |

### `cdcl.f`: CD(CL) profile drag polars

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `CDCL` | subroutine | 21 | `ravl_aero::cdcl::cdcl` | ported | Returns `Err(PolarOrderError)` where AVL prints its message and returns zeros. Keeps AVL's slope jump at the stall joins |

### `getvm.f`: Strip shear and moment (VM)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `OUTVM` | subroutine | 21 | `ravl_aero::getvm::shear_bending` (`SurfaceShear`, `ShearStation`), `shear_bending_text` | ported | The curves of the `VM` command (T100): each surface's spanloading `CNC` summed with the trapezoid rule from the last strip to the first, `2Y/Bref`, `Vz/(q*Sref)` and `Mx/(q*Bref*Sref)` at the root, every strip and the tip. AVL quirks kept: no load at the tip end of the first step, and the half step to the root takes its length from the last pair of strips, not from the first strip's own width. Equal to AVL's MRF listing `mrf/vm-1.txt` of the six solver samples (34 surfaces, 489 stations) to 1.2e-14 with RAVL's spanloading and to 3.4e-16 with AVL's own (`c_cl` of `mrf/fs-1.txt`). The listing is `ravl_aero::getvm::shear_bending_text` (T395): the name prints on a line of its own (FORMAT `(A,I3,A)` runs out before `STITLE`), the y range in list-directed output (`ravl_io::fortran_fmt::fortran_list_real`, checked against gfortran by the probe `list_real`), the curve in `F10.4,G14.6,3X,G14.6`; AVL's numbers through it give `text/vm-1.txt` of the six solver samples byte for byte |

### `hidden.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `TRIINIT` | subroutine | 21 | | replace | plotting, replaced by the GUI |
| `HIDLIN` | subroutine | 133 | | replace | plotting, replaced by the GUI |
| `HIDPNT` | subroutine | 394 | | replace | plotting, replaced by the GUI |

### `limits.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `GLIMS` | subroutine | 21 | | replace | plotting, replaced by the GUI |
| `GRLIMS` | subroutine | 121 | | replace | plotting, replaced by the GUI |
| `AXLIMS` | subroutine | 211 | | replace | plotting, replaced by the GUI |
| `HIDINIT` | subroutine | 239 | | replace | plotting, replaced by the GUI |
| `HIDINITE` | subroutine | 310 | | replace | plotting, replaced by the GUI |

### `matrix-lapackdp.f`: LU solver wrappers (double precision LAPACK)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `LUDCMP` | subroutine | 2 | `ravl_aero::linsolve::Lu::new` | replace | LU with partial pivoting on `faer`; solutions match this LAPACK solver and `matrix.f` to 1e-13 on 31 probe systems (probes `lu_lapack`, `lu`); exact zero pivot is an error |
| `BAKSUB` | subroutine | 18 | `ravl_aero::linsolve::Lu::solve_in_place` | replace | Also `Lu::solve` and `Lu::solve_many_in_place` (column by column, bit-identical to single solves) |

### `matrix-lapacksubs.f`: Bundled LAPACK/BLAS routines

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `DGEMM` | subroutine | 196 | | replace | use a Rust linear algebra crate |
| `DGETRF` | subroutine | 496 | | replace | use a Rust linear algebra crate |
| `DGETRS` | subroutine | 1000 | | replace | use a Rust linear algebra crate |
| `DLAMCH` | function | 1170 | | replace | use a Rust linear algebra crate |
| `DLAMC3` | function | 1270 | | replace | use a Rust linear algebra crate |
| `DLASWP` | subroutine | 1404 | | replace | use a Rust linear algebra crate |
| `DSCAL` | subroutine | 1558 | | replace | use a Rust linear algebra crate |
| `DTRSM` | subroutine | 1796 | | replace | use a Rust linear algebra crate |
| `IDAMAX` | function | 2126 | | replace | use a Rust linear algebra crate |
| `ILAENV` | function | 2343 | | replace | use a Rust linear algebra crate |
| `IPARMQ` | function | 3126 | | replace | use a Rust linear algebra crate |
| `ISAMAX` | function | 3373 | | replace | use a Rust linear algebra crate |
| `LSAME` | function | 3479 | | replace | use a Rust linear algebra crate |
| `SGEMM` | subroutine | 3737 | | replace | use a Rust linear algebra crate |
| `SGETRF` | subroutine | 4037 | | replace | use a Rust linear algebra crate |
| `SGETRS` | subroutine | 4541 | | replace | use a Rust linear algebra crate |
| `SLAMCH` | function | 4710 | | replace | use a Rust linear algebra crate |
| `SLAMC3` | function | 4811 | | replace | use a Rust linear algebra crate |
| `SLASWP` | subroutine | 4945 | | replace | use a Rust linear algebra crate |
| `SSCAL` | subroutine | 5099 | | replace | use a Rust linear algebra crate |
| `STRSM` | subroutine | 5337 | | replace | use a Rust linear algebra crate |
| `XERBLA` | subroutine | 5666 | | replace | use a Rust linear algebra crate |
| `IEEECK` | function | 5774 | | replace | use a Rust linear algebra crate |

### `obsetup.f`: Off-body flow survey (OB)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `OBAIC` | subroutine | 21 | | todo |  |
| `OBVELSUM` | subroutine | 72 | | todo |  |
| `OBOPER` | subroutine | 120 | | todo |  |
| `OUTOB` | subroutine | 453 | | todo |  |

### `plsubs.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `PLROOT` | subroutine | 21 | | replace | plotting, replaced by the GUI |
| `PLTPAR` | subroutine | 207 | | replace | plotting, replaced by the GUI |
| `PPNAME` | subroutine | 306 | | replace | plotting, replaced by the GUI |
| `PLNUMS` | subroutine | 444 | | replace | plotting, replaced by the GUI |

### `pltops.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `PLTINI` | subroutine | 21 | | replace | plotting, replaced by the GUI |
| `PLTSEG` | subroutine | 64 | | replace | plotting, replaced by the GUI |
| `PLTPOLY` | subroutine | 108 | | replace | plotting, replaced by the GUI |
| `PLTSYM` | subroutine | 126 | | replace | plotting, replaced by the GUI |
| `PLTINT` | subroutine | 146 | | replace | plotting, replaced by the GUI |
| `PLTFLT` | subroutine | 176 | | replace | plotting, replaced by the GUI |
| `PLTARROW` | subroutine | 215 | | replace | plotting, replaced by the GUI |
| `ROTATEPT` | subroutine | 249 | | replace | plotting, replaced by the GUI |
| `OFFINI` | subroutine | 278 | | replace | plotting, replaced by the GUI |
| `OFFGET` | subroutine | 295 | | replace | plotting, replaced by the GUI |
| `BGFILL` | subroutine | 333 | | replace | plotting, replaced by the GUI |

### `plutil.f`: Plotting (Xplot11)

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `XYPLOT` | subroutine | 21 | | replace | plotting, replaced by the GUI |
| `XAXIS2` | subroutine | 32 | | replace | plotting, replaced by the GUI |
| `VIEWINIT` | subroutine | 100 | | replace | plotting, replaced by the GUI |
| `VIEWPROJ` | subroutine | 177 | | replace | plotting, replaced by the GUI |
| `OPLSET` | subroutine | 242 | | replace | plotting, replaced by the GUI |
| `AXISADJ2` | subroutine | 417 | | replace | plotting, replaced by the GUI |

### `second.f`: CPU timer

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `SECONDS` | subroutine | 2 | | replace | use std::time |

### `sgutil.f`: Spacing and geometry utilities

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `AKIMA` | subroutine | 23 | `ravl_geom::interp::akima` | ported | bit-identical to the Fortran (probe `akima_nrmliz`); where AVL's search loops for ever on a NaN, `akima` returns NaN and `ravl_geom::interp::akima_hangs` says so (T202, checked against AVL's hang on `shape-warn/s09`) |
| `TRP1` | function | 174 | | skip | not called by AVL 3.52 |
| `NRMLIZ` | subroutine | 209 | `ravl_geom::interp::nrmliz` | ported | bit-identical to the Fortran (probe `akima_nrmliz`) |
| `SPACER` | subroutine | 235 | `ravl_geom::spacing::spacer` | ported | matches the Fortran probe `spacer` to 1e-15 |
| `CSPACER` | subroutine | 298 | `ravl_geom::spacing::cspacer` | ported | matches the Fortran probe `cspacer` to 1e-15 |

### `spline.f`: Cubic splines

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `SPLINE` | subroutine | 21 |  | skip | not called by AVL 3.52 |
| `SPLIND` | subroutine | 64 | `ravl_geom::spline::splind` | ported | bit-identical to the Fortran (probe `spline_build`) |
| `SPLINA` | subroutine | 147 |  | skip | not called by AVL 3.52 |
| `TRISOL` | subroutine | 190 | `ravl_geom::spline::trisol` (private) | ported | bit-identical, through SPLIND |
| `SEVAL` | function | 224 | `ravl_geom::spline::seval` | ported | bit-identical to the Fortran (probe `spline_eval`) |
| `DEVAL` | function | 252 | `ravl_geom::spline::deval` | ported | bit-identical to the Fortran (probe `spline_eval`) |
| `D2VAL` | function | 281 | `ravl_geom::spline::d2val` | ported | bit-identical to the Fortran (probe `spline_eval`) |
| `SEVALL` | subroutine | 312 |  | skip | not called by AVL 3.52 |
| `CURV` | function | 355 |  | skip | not called by AVL 3.52 |
| `CURVS` | function | 401 |  | skip | not called by AVL 3.52 |
| `SINVRT` | subroutine | 455 | `ravl_geom::spline::sinvrt` | ported | bit-identical to the Fortran (probe `spline_eval`) |
| `SCALC` | subroutine | 484 | `ravl_geom::spline::scalc` | ported | bit-identical to the Fortran (probe `spline_build`) |
| `SEGSPL` | subroutine | 501 | `ravl_geom::spline::segspl` | ported | bit-identical to the Fortran (probe `spline_build`) |
| `INTERS` | subroutine | 532 |  | skip | not called by AVL 3.52 |
| `NEARPT` | subroutine | 622 |  | skip | not called by AVL 3.52 |

### `userio.f`: Terminal input helpers

| Routine | Kind | Line | Rust item | Status | Notes |
|---|---|---|---|---|---|
| `ASKI` | subroutine | 25 | | replace | terminal I/O |
| `ASKR` | subroutine | 51 | `ravl_dyn::parmod::askr` | ported | replayed sessions only (PARMOD, T854): prompt, blank keeps the value, a line that is not a number asks again |
| `ASKL` | subroutine | 77 | | replace | terminal I/O |
| `ASKS` | subroutine | 104 | | replace | terminal I/O |
| `ASKC` | subroutine | 126 | `ravl_io::userio::askc_split` | ported | the command and argument split (PARMOD, T854); equal to AVL's on all 347 lines of the `askc` probe (T926: leading blanks, both cases, `+-.,` and digits after letters, tabs, lines past 80 and 128 characters; the argument's 80 characters count from the stop character, blanks included) |
| `LC2UC` | subroutine | 195 | | replace | terminal I/O |
| `READI` | subroutine | 214 | | replace | terminal I/O |
| `READR` | subroutine | 245 | | replace | terminal I/O |
| `GETINT` | subroutine | 277 | `ravl_io::userio::getint`, `ravl_io::userio::getint_fields` | ported | GETFLT's field count, then a list-directed read of default-kind integers (reals, `1e0` and values past `i32` set ERROR); all 822 rows of the `getint` probe (the GETFLT probe's 411 lines with N = 0 and 3) equal AVL's (T895); PARMOD's case selection uses it |
| `GETFLT` | subroutine | 350 | `ravl_io::userio::getflt`, `ravl_io::userio::getflt_fields`, `ravl_io::lexer::Line::getflt` | ported | `userio::getflt` is exact (field count, null values, `/`, repeat counts, 128 columns, `1 ,2` reported as an error where AVL crashes), checked on 411 probe lines; `Line::getflt` uses it and rejects null fields |
| `GETLGV` | subroutine | 424 | `ravl_aero::options::getlgv` (private) | ported | The item count and the list-directed READ of logicals (`T`/`F` with or without `.`, `r*`, null items, `/`, `!`), unit-tested and through OPTGET's `P` (T938); a null item keeps the flag (AVL reads a stale local) |
| `STRIP` | subroutine | 498 | | replace | terminal I/O |
| `SLEN` | subroutine | 535 | | replace | terminal I/O |
| `GETARG0` | subroutine | 555 | | replace | terminal I/O |

## AVL source files not built into AVL

Alternates or leftovers that `bin/Makefile.gfortranDP` does not compile. Listed so nothing is missed; status `skip` unless a later task says otherwise.

| File | Routine | Kind | Line | Status | Notes |
|---|---|---|---|---|---|
| `aoutput_bug.f` | `OUTTOT` | subroutine | 21 | skip | |
| `aoutput_bug.f` | `OUTTOT2` | subroutine | 142 | skip | |
| `aoutput_bug.f` | `OUTSURF` | subroutine | 266 | skip | |
| `aoutput_bug.f` | `OUTBODY` | subroutine | 332 | skip | |
| `aoutput_bug.f` | `OUTSTRP` | subroutine | 414 | skip | |
| `aoutput_bug.f` | `OUTSTRPB` | subroutine | 502 | skip | |
| `aoutput_bug.f` | `OUTELE` | subroutine | 585 | skip | |
| `aoutput_bug.f` | `OUTHINGE` | subroutine | 678 | skip | |
| `aoutput_bug.f` | `OUTCNC` | subroutine | 742 | skip | |
| `aoutput_bug.f` | `DERMATM` | subroutine | 796 | skip | |
| `aoutput_bug.f` | `DERMATS` | subroutine | 1204 | skip | |
| `aoutput_bug.f` | `DERMATB` | subroutine | 1643 | skip | |
| `aoutput_bug.f` | `DUMPIT` | subroutine | 1954 | skip | |
| `aoutput_bug.f` | `GETSA` | subroutine | 1982 | skip | |
| `atime.f` | `TIME` | subroutine | 21 | skip | |
| `atime.f` | `TCOPY` | subroutine | 582 | skip | |
| `atime.f` | `TDSET` | subroutine | 598 | skip | |
| `ba_trans.f` | `BA2WA_MAT` | subroutine | 2 | skip | |
| `ba_trans.f` | `BA2SA_MAT` | subroutine | 66 | skip | |
| `dtest.f` | `DTEST` | program | 2 | skip | |
| `dtest.f` | `GETVAL` | subroutine | 360 | skip | |
| `dtest.f` | `STRIP` | subroutine | 381 | skip | |
| `limits2.f` | `GLIMS` | subroutine | 21 | skip | |
| `limits2.f` | `GRLIMS` | subroutine | 112 | skip | |
| `limits2.f` | `AXLIMS` | subroutine | 202 | skip | |
| `limits2.f` | `HIDINIT` | subroutine | 230 | skip | |
| `limits2.f` | `HIDINITE` | subroutine | 301 | skip | |
| `matrix-lapacksp.f` | `LUDCMP` | subroutine | 2 | skip | |
| `matrix-lapacksp.f` | `BAKSUB` | subroutine | 17 | skip | |
| `matrix-linpack.f` | `LUDCMP` | subroutine | 2 | skip | |
| `matrix-linpack.f` | `BAKSUB` | subroutine | 18 | skip | |
| `matrix-linpack.f` | `SGEFA` | subroutine | 33 | skip | |
| `matrix-linpack.f` | `SGESL` | subroutine | 138 | skip | |
| `matrix-linpack.f` | `SAXPY` | subroutine | 257 | skip | |
| `matrix-linpack.f` | `SDOT` | function | 304 | skip | |
| `matrix-linpack.f` | `SSCAL` | subroutine | 354 | skip | |
| `matrix-linpack.f` | `ISAMAX` | function | 398 | skip | |
| `matrix.f` | `LUDCMP` | subroutine | 21 | skip | |
| `matrix.f` | `BAKSUB` | subroutine | 92 | skip | |
| `movie.f` | `MOVIE` | subroutine | 2 | skip | |
| `second_g77.f` | `SECONDS` | subroutine | 2 | skip | |
| `second_ifc.f` | `SECONDS` | subroutine | 2 | skip | |
| `unitset.f` | `MASINI` | subroutine | 21 | skip | |
| `unitset.f` | `MASGET` | subroutine | 54 | skip | |
| `unitset.f` | `MASPUT` | subroutine | 331 | skip | |
| `unitset.f` | `MASSHO` | subroutine | 360 | skip | |
| `unitset.f` | `APPSHO` | subroutine | 392 | skip | |
| `unitset.f` | `APPGET` | subroutine | 420 | skip | |
| `vorvel.f` | `VORVEL` | subroutine | 2 | skip | |
| `vorvelc.f` | `VORVELC` | subroutine | 2 | skip | |

Editor leftovers in `src/` (`#aero.f#`, `#pltops.f#`, `.#aero.f`) are ignored.

## EISPACK routines used by AVL (`eispack/eispack.f`)

Only `RG` is called from AVL; these are `RG` and every routine it reaches.

| Routine | Line | Rust item | Status | Notes |
|---|---|---|---|---|
| `CDIV` | 1 | | todo | |
| `BALANC` | 169 | | todo | |
| `BALBAK` | 335 | | todo | |
| `ELMHES` | 3875 | | todo | |
| `ELTRAN` | 3973 | | todo | |
| `HQR` | 4204 | | todo | |
| `HQR2` | 4438 | | todo | |
| `RG` | 8454 | | todo | |

The plot library (`plotlib/`) is not ported: RAVL's GUI replaces it.
