#!/usr/bin/env python3
"""Porting map helper for VOLAR.

  tools/porting_map.py init   [avl-version]  write docs/porting-map.md (refuses to overwrite)
  tools/porting_map.py check  [avl-version]  check every Fortran routine is listed in the map

The map lists every subroutine and function in AVL's src/ folder, plus the EISPACK
routines AVL actually uses (RG and what it calls). After `init`, the map is edited
by hand as code is ported; `check` keeps it complete when a new AVL version adds
routines. Exit code 1 from `check` means routines are missing from the map.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAP = ROOT / "docs" / "porting-map.md"

ROUTINE = re.compile(
    r"^ {6} *(?:(?:real|integer|logical|double precision|character[*0-9]*|complex)[ *0-9]* +)?"
    r"(subroutine|function|program)\s+(\w+)",
    re.IGNORECASE,
)
CALL = re.compile(r"\bcall\s+(\w+)", re.IGNORECASE)

# Files compiled into AVL by bin/Makefile.gfortranDP (others are alternates or unused).
BUILT = {
    "avl.f", "aoper.f", "amode.f", "amass.f", "asetup.f", "amake.f", "ainput.f",
    "aoutput.f", "aoutmrf.f", "aero.f", "atrim.f", "atpforc.f", "aic.f", "cdcl.f",
    "airutil.f", "autil.f", "aoml.f", "aplotvl.f", "aplottp.f", "aplotmd.f",
    "limits.f", "pltops.f", "hidden.f", "plsubs.f", "obsetup.f", "userio.f",
    "plutil.f", "arrow3d.f", "getvm.f", "spline.f", "sgutil.f", "second.f",
    "matrix-lapackdp.f", "matrix-lapacksubs.f",
}
PLOTTING = {
    "aplotvl.f", "aplottp.f", "aplotmd.f", "limits.f", "pltops.f", "hidden.f",
    "plsubs.f", "plutil.f", "arrow3d.f",
}
FILE_NOTES = {
    "avl.f": "Main program, top-level menu and setup",
    "aoper.f": "OPER menu (run cases, execution, output commands)",
    "amode.f": "MODE menu, eigenmode analysis and system matrices",
    "amass.f": "Mass file reading and mass properties",
    "asetup.f": "AIC setup, solution of the vortex system",
    "amake.f": "Geometry: surfaces, strips, vortices, bodies",
    "ainput.f": "Reading .avl input files",
    "aoutput.f": "Formatted text output of results",
    "aoutmrf.f": "Machine-readable (MRF) output",
    "aero.f": "Forces and moments",
    "atrim.f": "Trim setup",
    "atpforc.f": "Trefftz-plane forces",
    "aic.f": "Vortex influence coefficients (Biot-Savart)",
    "cdcl.f": "CD(CL) profile drag polars",
    "airutil.f": "Airfoil utilities (camber line extraction)",
    "autil.f": "Math utilities",
    "aoml.f": "OML surface pressures (CPOM)",
    "obsetup.f": "Off-body flow survey (OB)",
    "userio.f": "Terminal input helpers",
    "getvm.f": "Strip shear and moment (VM)",
    "spline.f": "Cubic splines",
    "sgutil.f": "Spacing and geometry utilities",
    "second.f": "CPU timer",
    "matrix-lapackdp.f": "LU solver wrappers (double precision LAPACK)",
    "matrix-lapacksubs.f": "Bundled LAPACK/BLAS routines",
}


def routines(path):
    out = []
    for n, line in enumerate(path.read_text(errors="replace").splitlines(), 1):
        if line[:1] in "cC*!":
            continue
        m = ROUTINE.match(line)
        if m:
            out.append((m.group(2).upper(), m.group(1).lower(), n))
    return out


def eispack_used(src):
    """EISPACK routines reachable from AVL's calls into eispack.f."""
    text = (src / "eispack" / "eispack.f").read_text(errors="replace").splitlines()
    bodies, cur = {}, None
    for line in text:
        if line[:1] in "cC*!":
            continue
        m = ROUTINE.match(line)
        if m:
            cur = m.group(2).upper()
            bodies[cur] = set()
        elif cur:
            bodies[cur].update(c.upper() for c in CALL.findall(line))
    # Routines called from AVL's own sources.
    called = set()
    for f in (src / "src").glob("*.f"):
        if f.name in BUILT:
            called.update(c.upper() for c in CALL.findall(f.read_text(errors="replace")))
    todo = [r for r in bodies if r in called]
    seen = set()
    while todo:
        r = todo.pop()
        if r in seen:
            continue
        seen.add(r)
        todo.extend(c for c in bodies.get(r, ()) if c in bodies)
    lines = {r: n for (r, _, n) in routines(src / "eispack" / "eispack.f")}
    return sorted(seen, key=lambda r: lines[r]), lines


def sources(src):
    files = sorted(
        p for p in (src / "src").iterdir()
        if p.suffix in (".f", ".f90") and not p.name.startswith(("#", "."))
    )
    return files


def init(ver):
    src = ROOT / "reference" / f"avl-{ver}"
    if MAP.exists():
        sys.exit(f"{MAP.relative_to(ROOT)} exists; edit it by hand (init never overwrites)")
    o = []
    o.append("# Porting map: AVL Fortran to VOLAR Rust\n")
    o.append(
        f"Every subroutine and function of AVL {ver} (`reference/avl-{ver}/src/`) and the EISPACK "
        "routines it uses, with the Rust item it became. Update the row when you port a routine, "
        "and put a `// Ported from AVL "
        f"{ver} <file>: <ROUTINE>` comment on the Rust item. "
        "`tools/porting_map.py check` verifies that no routine is missing.\n"
    )
    o.append("Status values: `todo` (to port), `ported`, `replace` (rewritten differently in Rust, "
             "for example plotting in the GUI), `skip` (not needed, see notes).\n")
    o.append("When a new AVL version arrives: diff the Fortran, find the changed routines here, "
             "and update their Rust items.\n")
    built = [p for p in sources(src) if p.name in BUILT]
    other = [p for p in sources(src) if p.name not in BUILT]
    o.append("## AVL source files built into AVL\n")
    for p in built:
        note = FILE_NOTES.get(p.name, "")
        if p.name in PLOTTING:
            note = "Plotting (Xplot11)"
        o.append(f"### `{p.name}`" + (f": {note}" if note else "") + "\n")
        o.append("| Routine | Kind | Line | Rust item | Status | Notes |")
        o.append("|---|---|---|---|---|---|")
        rs = routines(p)
        if not rs:
            o.append("| (none: module/data file) | | | | skip | Fortran heap/module support |")
        for name, kind, line in rs:
            status, note = "todo", ""
            if p.name in PLOTTING:
                status, note = "replace", "plotting, replaced by the GUI"
            elif p.name == "userio.f":
                status, note = "replace", "terminal I/O"
            elif p.name == "second.f":
                status, note = "replace", "use std::time"
            elif p.name == "matrix-lapacksubs.f":
                status, note = "replace", "use a Rust linear algebra crate"
            o.append(f"| `{name}` | {kind} | {line} | | {status} | {note} |")
        o.append("")
    o.append("## AVL source files not built into AVL\n")
    o.append("Alternates or leftovers that `bin/Makefile.gfortranDP` does not compile. "
             "Listed so nothing is missed; status `skip` unless a later task says otherwise.\n")
    o.append("| File | Routine | Kind | Line | Status | Notes |")
    o.append("|---|---|---|---|---|---|")
    for p in other:
        for name, kind, line in routines(p):
            o.append(f"| `{p.name}` | `{name}` | {kind} | {line} | skip | |")
    o.append("")
    o.append("Editor leftovers in `src/` (`#aero.f#`, `#pltops.f#`, `.#aero.f`) are ignored.\n")
    used, lines = eispack_used(src)
    o.append("## EISPACK routines used by AVL (`eispack/eispack.f`)\n")
    o.append("Only `RG` is called from AVL; these are `RG` and every routine it reaches.\n")
    o.append("| Routine | Line | Rust item | Status | Notes |")
    o.append("|---|---|---|---|---|")
    for r in used:
        o.append(f"| `{r}` | {lines[r]} | | todo | |")
    o.append("")
    o.append("The plot library (`plotlib/`) is not ported: VOLAR's GUI replaces it.")
    MAP.parent.mkdir(exist_ok=True)
    MAP.write_text("\n".join(o) + "\n")
    print(f"wrote {MAP.relative_to(ROOT)}")


def check(ver):
    src = ROOT / "reference" / f"avl-{ver}"
    text = MAP.read_text()
    missing = []
    for p in sources(src):
        for name, _, _ in routines(p):
            if f"`{name}`" not in text:
                missing.append(f"{p.name}: {name}")
    used, _ = eispack_used(src)
    missing += [f"eispack.f: {r}" for r in used if f"`{r}`" not in text]
    if missing:
        print("Routines missing from docs/porting-map.md:")
        print("\n".join("  " + m for m in missing))
        sys.exit(1)
    print("porting map lists every routine")


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1] not in ("init", "check"):
        sys.exit(__doc__)
    ver = sys.argv[2] if len(sys.argv) > 2 else "3.52"
    {"init": init, "check": check}[sys.argv[1]](ver)
