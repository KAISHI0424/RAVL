# Input files and units

AVL works in whatever length unit the `.avl` file uses ("Lunit"), and every force and moment it prints is a non-dimensional coefficient built from three reference values, Sref, Cref and Bref. Physical units only enter through the optional `.mass` file, for trim and flight dynamics.

## In short

Lengths in the `.avl` file can be inches, metres or anything else, as long as one unit is used throughout. AVL turns forces into coefficients by dividing by the dynamic pressure and the reference area (and a reference length for moments), so the coefficients do not depend on the unit. The `.mass` file says how big Lunit, the mass unit and the time unit are in real units, which is only needed for trim speeds and eigenmode frequencies. The axes point x aft, y out the right wing and z up.

## Theory

Dynamic pressure and the standard coefficients (Anderson [1], section 1.5; Etkin and Reid [2]):

```text
q  = 0.5 rho V^2
CL = L / (q Sref)          CD = D / (q Sref)          CY = Y / (q Sref)
Cl = L_roll / (q Sref Bref)   Cm = M / (q Sref Cref)   Cn = N / (q Sref Bref)
```

Aspect ratio and span efficiency (Anderson [1], section 5.3):

```text
AR = b^2 / S
e  = CL^2 / (pi AR CDi)        (e = 1 for an elliptic span load)
```

AVL takes CL and CDi from the Trefftz plane (CLff, CDff) and adds the side
force: e = (CLff^2 + CYff^2) / (pi AR CDff), with AR = Bref^2 / Sref, and
e = 0 when CDff is 0 (atpforc.f, TPFORC). The two forms differ only with
sideslip.

Non-dimensional rotation rates (Etkin and Reid [2]):

```text
p_hat = p b / (2V)     q_hat = q c / (2V)     r_hat = r b / (2V)
```

Moments and products of inertia about the centre of gravity (Etkin and Reid [2]):

```text
Ixx = int (y^2 + z^2) dm    Iyy = int (x^2 + z^2) dm    Izz = int (x^2 + y^2) dm
Ixy = int x y dm            Ixz = int x z dm            Iyz = int y z dm
```

A coefficient is a ratio of two quantities with the same units, so it is the same in any consistent unit system. Scaling every length in a geometry by k scales areas by k^2 and leaves every coefficient unchanged.

## How AVL does it

- **Axes.** The geometry axes are X downstream, Y out the right wing, Z up (AVL documentation [3], lines 255 to 262). Stability axes are the body axes tilted by alpha (lines 1672 to 1676). AVL prints moments in "geometric" axes, so its Cl and Cn signs differ from the NASA standard axes (x forward, z down) as the table on lines 1694 to 1702 shows.
- **Units.** The `.avl` file uses one arbitrary length unit, Lunit (line 266). The `.mass` file gives Lunit, Munit and Tunit as real sizes, for example `Lunit = 0.0254 m` for inches (lines 1248 to 1270); a missing line sets that unit to 1.0. `amass.f` MASPUT scales the mass by UNITM, the CG by UNITL and the inertias by UNITM·UNITL^2 (lines 291 to 307). `amode.f` builds dimensional Sref, Bref and Cref as SREF·UNITL^2, BREF·UNITL and CREF·UNITL (lines 877 to 879).
- **Reference values.** Sref, Cref and Bref come from the header and define all coefficients (lines 300 to 302 of the documentation). They are for the whole aircraft even when only half is input with Y symmetry (line 321).
- **Coefficients.** AVL uses the normalisations above with Q = 0.5 rho V^2 (documentation lines 1679 to 1687). Inside the solver V = 1, so a rate input as pb/2V becomes the rotation rate WROT(1) = (pb/2V)·2/Bref (`aoper.f` line 1053, `amode.f` line 480).
- **Span efficiency.** `atpforc.f` TPFORC sets AR = BREF^2/SREF (line 348) and e = (CLff^2 + CYff^2)/(pi·AR·CDff) (line 365).
- **Mass table columns.** `amass.f` reads the columns as mass, x, y, z, Ixx, Iyy, Izz, Ixy, Ixz, Iyz (lines 237 to 246).

## In VOLAR

- Header values (Mach, symmetry flags, Sref, Cref, Bref, XYZref, CDp): [`volar_io::avl::header::Header`](../../crates/volar-io/src/avl/header.rs).
- Mass file, units, g and rho: [`volar_io::mass::MassFile`](../../crates/volar-io/src/mass.rs), with the columns in the order Ixx, Iyy, Izz, Ixy, Ixz, Iyz as AVL's code reads them.
- Coefficients, dimensional reference values and span efficiency are not ported yet (Phase 3, tasks T087 and T088).

## Checks

- The `.avl` header and `.mass` readers are checked against AVL for every sample file by the Phase 1 tests in `crates/volar-io/tests/`.
- Scale invariance of coefficients (scale every length by k, coefficients unchanged): none yet; added with the force checks once the solver produces forces (Phase 3).
- Span efficiency e = 1 for an elliptic wing: none yet; check S3 of the plan, after T087.

## Differences found

Three places where AVL's documentation disagrees with its own code. VOLAR follows the code.

1. Documentation line 1751 gives the aspect ratio in the span-efficiency formula as `A = Bref / Sref`. The code uses `AR = BREF**2 / SREF` (`atpforc.f` line 348), which is the textbook definition.
2. Documentation lines 1290 and 1291 define `Ixz = int x y dm` and `Iyz = int x y dm`. The textbook definitions are `int x z dm` and `int y z dm`; this is a copying slip in the documentation.
3. Documentation line 1323 lists the mass-table columns as `Ixx Iyy Izz Ixz Ixy Iyz`, but the sample file in the same documentation (line 1227) and the code (`amass.f` lines 244 to 246) use the order `Ixx Iyy Izz Ixy Ixz Iyz`.

## References

1. J. D. Anderson, *Fundamentals of Aerodynamics*, 6th ed., McGraw-Hill, 2017.
2. B. Etkin and L. D. Reid, *Dynamics of Flight: Stability and Control*, 3rd ed., Wiley, 1996.
3. M. Drela and H. Youngren, AVL 3.52 user documentation: [`avl_doc-AVL350-04242025.txt`](../../reference/avl-3.52/avl_doc-AVL350-04242025.txt).
4. AVL 3.52 source: [`atpforc.f`](../../reference/avl-3.52/src/atpforc.f), [`amass.f`](../../reference/avl-3.52/src/amass.f), [`amode.f`](../../reference/avl-3.52/src/amode.f), [`aoper.f`](../../reference/avl-3.52/src/aoper.f).
