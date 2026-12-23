# The solver dump (`solver.txt`)

`tools/solverdump/solverdump.f` loads one `.avl` file through AVL 3.52's own
`INPUT`, `ENCALC` and `SETUP` and prints, with 17 significant digits, what
the solver computes: the influence matrix, the unit solutions, and GAMSUM,
VELSUM, AERO, SFFORC, BDFORC and TPFORC at a few flight states.
`tools/gen_solver_dumps.sh` writes `reference/outputs/<case>/solver.txt` for
the samples of `volar_testdata::SOLVER_CASES`, `VISCOUS_CASES` and
`EXTRA_SOLVER_CASES`, and `volar_testdata::parse_solver` reads it, refusing
rows out of order with an exact message. `volar_testdata::write_solver`
prints a parsed dump back in the driver's format (`ES25.16E3` numbers,
`volar_testdata::es25_16e3`), comments and AVL's messages in place
(`SolverDump::other_lines`); every dump reads and writes back byte for byte
(T838, `crates/volar-testdata/tests/solver_write.rs`). Their sizes are pinned in
`crates/volar-testdata/tests/reference_sizes.rs`.

The flight states (every state keeps `DELCON(n)` = 0.5 n - 1, `DELDES(n)` =
0.25 n, the file's Mach number and `XYZREF`):

- **1:** alpha 5 deg, beta -2 deg, `WROT` = (0.12, -0.05, 0.03).
- **2:** alpha -3 deg, beta 4 deg, `WROT` = (-0.07, 0.09, 0.02) (GDCALC's
  second state), also once more with `CDREF` = 0.02.
- **3:** alpha 15 deg, beta -10 deg, `WROT` = (0.2, -0.15, 0.1).

**Sampled rows:** all vortices when `NVOR` <= 100, else vortices 1, 1 + K,
1 + 2K, ... and `NVOR`, with K = (`NVOR` + 39) / 40
(`volar_testdata::solver_rows`).

Rows come in the order of this table. Lines that start with none of these
keys are AVL's own messages.

| Key | Contents | State | Task |
|---|---|---|---|
| `SOLVER` | `ERROR` (0/1), `NVOR`, `NBODY`, the number of sampled rows, `NCONTROL`, `NDESIGN`, `MACH`, `BETM`, `XYZREF(1:3)` | setup | T077 |
| `LVNC` | per vortex: T if its control point has a V.n equation, F for a no-wake trailing-edge row | setup | T077 |
| `AICS` | per row: the sum of `AICN(i, j)` over j and the diagonal `AICN(i, i)` | setup | T077 |
| `AIC` | `AICN(i, j)` for every column of the sampled rows | setup | T077 |
| `GAM` | `GAM_U_0(i, 1..6)`, every vortex (GUCALC) | setup | T077 |
| `GAMD` | `GAM_U_D(i, 1..6, n)`, every control and vortex | setup | T080 |
| `GAMG` | `GAM_U_G(i, 1..6, n)`, every design variable and vortex | setup | T315 |
| `STATE` | `ALFA`, `BETA` (radians), `VINF(1:3)`, `WROT(1:3)` of state 1 | 1 | T081 |
| `DELCON` | `DELCON(n)` = 0.5 n - 1, every control | 1 | T081 |
| `GAMS` | GAMSUM's `GAM(i)` and `GAM_U(i, 1..6)`, every vortex | 1 | T081 |
| `GAMSD` | `GAM_D(i, n)`, every control and vortex | 1 | T081 |
| `DELDES` | `DELDES(n)` = 0.25 n, every design variable | 1 | T315 |
| `GAMSG` | `GAM_G(i, n)`, every design variable and vortex | 1 | T315 |
| `SRC` | the bodies' `SRC(l)` and `DBL(1:3, l)`, every body node slot | 1 | T081 |
| `VEL` | VELSUM's `WC(1:3, i)` and `WV(1:3, i)`, every vortex | 1 | T082 |
| `VSRD` | the bodies' part `WCSRD`, `WVSRD`, every vortex (bodies only) | 1 | T082 |
| `VELU` | `WC_U`, `WV_U` for n = 1..6, sampled rows | 1 | T082 |
| `VELD` | `WC_D`, `WV_D`, every control, sampled rows | 1 | T082 |
| `VELG` | `WC_G`, `WV_G`, every design variable, sampled rows | 1 | T082 |
| `GDSTATE` | GDCALC's state k = 1, 2: `ALFA`, `BETA`, `VINF`, `WROT` | 1 and 2 | T316 |
| `GDD` | GDCALC's `GAM_D(i, n)` at state k | 1 and 2 | T316 |
| `GDG` | GDCALC's `GAM_G(i, n)` at state k | 1 and 2 | T316 |
| `FSTRIP` | AERO's `CFSTRP`, `CMSTRP`, `CLSTRP`, `CDSTRP`, `CYSTRP`, every strip | 1 | T317 |
| `FSPAN` | `CNC` and the strip-local `CL_LSTRP`, `CD_LSTRP`, `CMC4_LSTRP`, `CA_LSTRP`, `CN_LSTRP`, `CLT_LSTRP`, `CLA_LSTRP`, `CMLE_LSTRP`, every strip | 1 | T322 |
| `FSURF` | `CFSURF`, `CMSURF`, `CLSURF`, `CDSURF`, `CYSURF`, every surface | 1 | T317 |
| `FSURFL` | surface-local `CF_LSRF`, `CM_LSRF`, `CL_LSRF`, `CD_LSRF`, every surface | 1 | T357 |
| `DCP` | SFFORC's `DCP(i)` and `DCP_U(i, 1..6)`, sampled rows | 1 | T318 |
| `DCPD` | `DCP_D(i, n)`, every control, sampled rows | 1 | T318 |
| `DCPG` | `DCP_G(i, n)`, every design variable, sampled rows | 1 | T318 |
| `FSTRU` | the strip sums' unit sensitivities (`CFST_U` ... `CNC_U`), n = 1..6, every strip | 1 | T323 |
| `FSTRD` | the strip sums' control sensitivities | 1 | T323 |
| `FSTRG` | the strip sums' design sensitivities | 1 | T323 |
| `FSURU` | the surface sums' unit sensitivities, n = 1..6, every surface | 1 | T323 |
| `FSURD` | the surface sums' control sensitivities | 1 | T323 |
| `FSURG` | the surface sums' design sensitivities | 1 | T323 |
| `FBODY` | BDFORC's `CFBDY`, `CMBDY`, `CLBDY`, `CDBDY`, `CYBDY`, every body | 1 | T324 |
| `DCPB` | `DCPB(1:3, l)` at every body segment's first node | 1 | T324 |
| `FTOT` | AERO's totals `CFTOT`, `CMTOT`, `CLTOT`, `CDTOT`, `CYTOT`, `CDVTOT` | 1 | T324 |
| `FTOTU` | the totals' unit sensitivities, n = 1..6 | 1 | T324 |
| `FTOTD` | the totals' control sensitivities | 1 | T324 |
| `FTOTG` | the totals' design sensitivities | 1 | T324 |
| `BTOTU` | BDFORC alone from zero totals: the bodies' unit sensitivities (bodies only) | 1 | T324 |
| `TPRT` | TPFORC's wake trace of every strip: `RT1`, `RT2`, `RTC` and the Trefftz-plane normal | 1 | T327 |
| `TPV` | TPFORC's strip circulation, crossflow `VY`, `VZ` and `DWWAKE`, every strip | 1 | T328 |
| `TPVU` | their unit sensitivities, every strip | 1 | T328 |
| `TPFF` | `CLFF`, `CYFF`, `CDFF`, `SPANEF` | 1 | T329 |
| `TPFFU` | their unit sensitivities, n = 1..6 | 1 | T329 |
| `TPFFD` | their control sensitivities | 1 | T329 |
| `TPFFG` | their design sensitivities | 1 | T329 |
| `HINGE` | `CHINGE(l)` and `CHINGE_U(l, 1..6)`, every control | 1 | T099 |
| `HINGED` | `CHINGE_D(l, n)`, every control pair | 1 | T099 |
| `HINGEG` | `CHINGE_G(l, n)`, every control and design variable | 1 | T099 |
| `DCPN` | `DCP`, `DCP_U` with the near-field option `LNFLD_WV` on, sampled rows (bodies only) | 1 | T356 |
| `S2STATE` | state 2 (alpha -3 deg, beta 4 deg, `WROT` = (-0.07, 0.09, 0.02)): `ALFA`, `BETA`, `VINF`, `WROT` | 2 | T353 |
| `S2STRIP` | as `FSTRIP` | 2 | T353 |
| `S2TOT` | as `FTOT` | 2 | T353 |
| `S2TOTU` | as `FTOTU` | 2 | T353 |
| `S2DCP` | as `DCP` | 2 | T353 |
| `S2HINGE` | as `HINGE` | 2 | T822 |
| `S2TPFF` | as `TPFF` | 2 | T823 |
| `S2TOTD` | as `FTOTD` | 2 | T825 |
| `S2TOTG` | as `FTOTG` | 2 | T825 |
| `S2FBODY` | as `FBODY` | 2 | T826 |
| `S2SURF` | as `FSURF` | 2 | T827 |
| `S2SPAN` | as `FSPAN` | 2 | T828 |
| `S2CDV` | `CDV_LSTRP(j)`, every strip (0 without a polar) | 2 | T829 |
| `S2CDVS` | `CDVSURF(is)`, every surface | 2 | T829 |
| `S3TOT` | as `FTOT`, with `CDREF` = 0.02 | 2 with `CDREF` | T830 |
| `S3TOTU` | as `FTOTU`, with `CDREF` = 0.02 | 2 with `CDREF` | T830 |
| `S4TOT` | as `FTOT` at state 3 (alpha 15 deg, beta -10 deg, `WROT` = (0.2, -0.15, 0.1)) | 3 | T832 |
| `S4TOTU` | as `FTOTU` at state 3 | 3 | T832 |
