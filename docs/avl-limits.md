# AVL 3.52's limits, and what VOLAR does at each

AVL keeps its geometry in fixed-size Fortran arrays (`ADIMEN.INC`, and
local limits in `MAKESURF` and `MAKEBODY`) and fixed-length text
(`CHARACTER*n`). VOLAR has no such arrays, but it reproduces what AVL 3.52
does at each limit, so that a file means the same thing to both programs.
Every row below was found by running scenario files through the reference
AVL; the folders are in `tests/data/avl-quirks/`, each with its AVL log
(`<folder>.txt`). `volar check --limits` prints a file's counts against the
array limits (T257).

AVL's outcomes:

- **stop**: AVL prints a message and ends (`STOP`). VOLAR refuses the file
  with AVL's message.
- **cap**: AVL prints a message and uses the limit. VOLAR warns with AVL's
  message and uses the limit too.
- **past its arrays**: AVL writes past its arrays without a check. VOLAR
  loads the file, keeps the counts, and warns that AVL's results for the
  file can't be trusted (`volar check --limits` marks the count `OVER`).
- **read error**: AVL reports a read error on a later line and does not
  process the file. VOLAR refuses the file at that line.
- **crash**: AVL loads the file but crashes when it runs a case. VOLAR warns.

## Array limits

| Limit | VOLAR constant | Value | AVL's message | AVL does | VOLAR does | Scenarios |
|---|---|---|---|---|---|---|
| Surfaces, images included (`NFMAX`) | `volar_geom::input::NFMAX` | 100 | `SDUPL: Surface array overflow. Increase NFMAX currently 100` | stop when a `YDUPLICATE` image would be surface 101; a 101st surface from the file is built past the arrays (read error at the keyword after it; past its arrays when the file ends with it) | refuses, or warns at the end of file | `nfmax/` |
| Strips (`NSMAX`) | `volar_geom::input::NSMAX` | 500 | `SDUPL: Strip array overflow. Increase NSMAX currently 500` | stop when an image would go over; a surface from the file goes past its arrays | refuses, or warns | `nsmax/`, `strips500/` |
| Vortices (`NVMAX`) | `volar_geom::input::NVMAX` | 5000 | `SDUPL: Vortex array overflow. Increase NVMAX currently 5000` | stop when an image would go over (strips are checked first); a surface from the file goes past its arrays | refuses, or warns | `nvmax/` |
| Bodies, images included (`NBMAX`) | `volar_io::avl::BODY_LIMIT` | 20 | `BDUPL: Body array overflow. Increase NBMAX currently 20` | stop when an image would be body 21; a 21st body from the file is built over body 20, and a run crashes | refuses, or warns (crash) | `nbmax/` |
| Body source-line nodes, all bodies (`NLMAX`) | `volar_io::avl::BODY_NODES_TOTAL_LIMIT` | 500 | `*** MAKEBODY: Array overflow. Increase NLMAX to N` | stop when a body or its image would go over; `BDUPL` writes one stray node more without a check (past its arrays) | refuses, or warns | `nlmax/` |
| Nodes of one body (`KLMAX`) | `volar_io::avl::BODY_NODE_LIMIT` | 101 | `* MAKEBODY: Array overflow.  Increase KLMAX to N` | cap | warns, caps | `klmax/` |
| Chordwise vortices of one surface (`KCMAX`) | `volar_io::avl::CHORD_VORTEX_LIMIT` | 50 | `* MAKESURF: Array overflow.  Increase KCMAX to N` | cap | warns, caps | `kcmax/` |
| Spanwise vortices of one surface (`KSMAX`) | `volar_io::avl::SPAN_VORTEX_LIMIT` | 500 | `* MAKESURF: Array overflow.  Increase KSMAX to N` for a surface `Nspanwise` (cap); `*** MAKESURF: Array overflow. Increase KSMAX to N` for the sum of the sections' `Nspan` (stop) | cap, or stop | warns and caps, or refuses | `kcmax/`, `nspan-sum/` |
| Control variables (`NDMAX`) | `volar_geom::input::NDMAX` | 30 | `*** Too many control variables.  Increase NDMAX to N` | stop when a surface is built with more declared (controls are checked before designs) | refuses | `ndmax/` |
| Design variables (`NGMAX`) | `volar_geom::input::NGMAX` | 20 | `*** Too many design variables.  Increase NGMAX to N` | stop, as for controls | refuses | `ndmax/` |
| `CONTROL` lines, and `DESIGN` lines, of one section (`ICONX`) | `volar_geom::input::ICONX` | 20 | none | the 21st and later lines go to slot 20 (the last one stays); MAKESURF still reads all the lines' slots, so it reads entries past 20 from the next section's slots (that section's own lines, or what an earlier surface left there) | the same slots (`control_slots`, `design_slots`), and warns | `iconx/` |
| Airfoil and body file points (`IBX`) | `volar_io::coords::AVL_MAX_POINTS` | 300 | `*** READBL: Too many airfoil points. Increase IBX to N` (`AFILE`, `BFILE`: over 300); `*** AINPUT: Airfoil array overflow.  Increase IBX ...` (inline `AIRFOIL`: 300 or more) | stop | warns and reads all the points | `point-limits/` |

## Text limits

| Limit | VOLAR constant | Value | AVL does | VOLAR does | Scenarios |
|---|---|---|---|---|---|
| Title (`TITLE`, `CHARACTER*80`) | `volar_io::avl::TITLE_LENGTH` | 80 bytes | keeps the first 80 bytes | keeps the same bytes and warns; a UTF-8 character the cut splits is dropped (T274) | `latin1/` |
| Surface and body names (`STITLE`, `BTITLE`, `CHARACTER*40`) | `volar_io::avl::NAME_LENGTH` | 40 bytes | keeps the first 40 bytes (an image's ` (YDUP)` suffix too) | as for the title | `image-names/`, `latin1/` |
| Control and design names (`DNAME`, `GNAME`, `CHARACTER*16`) | `volar_io::avl::VARIABLE_NAME_LENGTH` | 16 bytes | keeps 16 bytes; a 16-byte control name never matches; a design name over 16 bytes is compared past its slot | the same matching, on AVL's bytes | `ndmax/` |
| Input line (`LINE`, `CHARACTER*256`) | `volar_io::lexer::LINE_LENGTH` | 256 | reads the first 256 bytes | the same 256 bytes, in UTF-8 files too; a character the cut splits is dropped, with a warning (T278) | probe `records`, `utf8-lines/` |
| Numbers on a line (`GETFLT`) | `volar_io::userio::GETFLT_COLUMNS` | 128 | reads numbers from those columns only | the same bytes, in UTF-8 files too; the `.avl` writer refuses longer lines (T606) | probe `records`, `utf8-lines/` |
| `CONTROL` and `DESIGN` numbers (`GETFLT(LINE(NNAME+1:120))`) | `volar_io::avl::NUMBERS_END` | 120 | reads the numbers from those columns only | the same bytes, in UTF-8 files too; a character split at byte 120 is kept whole, so AVL and VOLAR both refuse its number (T278); the `.avl` writer refuses longer lines (T606) | probe `records`, `utf8-lines/` |
