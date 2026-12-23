# MRF files: AVL's machine-readable listings

AVL writes a machine-readable ("MRF") version of each force and
derivative listing when its `MRF` option is on (`aoutmrf.f` and the
`USEMRF` branches of `aoutput.f` and `getvm.f`). VOLAR writes the same
files, byte for byte, so the two can be compared with `diff` or with
VOLAR's `diff-mrf` command (T718). This page describes every MRF file
VOLAR writes.

The same rules hold in every file:

- Every real number is `ES23.15`: a blank or a minus sign, one digit, the
  point, 15 digits and a two-digit exponent (`E+03`), so 16 significant
  digits in 23 characters. Past `E+99` gfortran drops the `E` and writes
  three digits (`1.000000000000000+100`). VOLAR's `volar_io::fortran_fmt::fortran_es`
  does the same, and the probe `es_format` checks it against gfortran.
- Each numeric line ends with a `|` and a label naming its numbers in
  order. The text before the `|` holds numbers only.
- Names keep the blanks AVL pads them with: the configuration title is 60
  bytes, run-case titles and surface names 40, control and design names 16.
- The second line is always `VERSION 1.0`.

In the layouts below, `N` stands for one `ES23.15` number together with
the blanks before it. Trailing blanks are not shown. Each layout was taken
from AVL's own file of the sample named above it (in
`reference/outputs/<sample>/`), and the test
`crates/volar-aero/tests/mrf_format_doc.rs` checks that every line of every
layout appears in that file. VOLAR's writers fed with AVL's numbers give
these files byte for byte (the `out*_text.rs` and `mrf_ft_st.rs` tests).

## FT: total forces (`MRFTOT`)

`volar_aero::total_forces_mrf`. The first line is the file id: `TOT` for the
`FT` command. The same head starts the ST, SM and SB files, with their own
ids.

```mrf vanilla ft-1.txt
TOT
VERSION 1.0
Vortex Lattice Output -- Total Forces
Plane Vanilla
     5      | # surfaces
    41      | # strips
   294      | # vortices
 N N N      | Sref, Cref, Bref
 N N N      | Xref, Yref, Zref
Standard axis orientation,  X fwd, Z down
-unnamed-
 N N N      | Alpha, pb/2V, p'b/2V
 N N      | Beta, qc/2V
 N N N      | Mach, rb/2V, r'b/2V
 N N N      | CXtot, Cltot, Cl'tot
 N N      | CYtot, Cmtot
 N N N      | CZtot, Cntot, Cn'tot
 N      | CLtot
 N      | CDtot
 N N      | CDvis, CDind
 N N N N      | Trefftz Plane: CLff, CDff, CYff, e
CONTROL
     4
 N  flap
 N  aileron
 N  elevator
 N  rudder
DESIGN
     0
```

The counts are `I6`, then 6 blanks. A symmetry plane adds one line after
the counts, only when the plane is used (`IYSYM` or `IZSYM` not zero):

```mrf greff ft-1.txt
 N      | Y Symmetry: Wall plane
 N      | Z Symmetry: Ground plane
```

The free-surface variants read `| Y Symmetry: Free surface` and
`| Z Symmetry: Free surface`. The control and design lists give each
deflection in `ES23.15`, two blanks and the name in 16 bytes. The angles
are in degrees and the rates are `pb/2V`, `qc/2V` and `rb/2V`, with the
signs of the chosen axes.

## ST: stability-axis derivatives (`DERMATS`)

`volar_aero::stability_derivatives_mrf`, after the head with id `DERMATS`.
The derivative lines are numbers, two blanks and the label:

```mrf vanilla st-1.txt
DERMATS

Stability-axis derivatives...
alpha, beta
 N N  | z' force CL  : CLa, CLb
 N N  | y force CY   : CYa, CYb
 N N  | x' force CD  : CDa, CDb
 N N  | x' mom.  Cl' : Cla, Clb
 N N  | y  mom.  Cm  : Cma, Cmb
 N N  | z' mom.  Cn' : Cna, Cnb
roll rate  p', pitch rate  q', yaw rate  r'
 N N N  | z' force CL  : CLp, CLq, CLr
 N N N  | y force CY   : CYp, CYq, CYr
 N N N  | x' force CD  : CDp, CDq, CDr
 N N N  | x' mom.  Cl' : Clp, Clq, Clr
 N N N  | y  mom.  Cm  : Cmp, Cmq, Cmr
 N N N  | z' mom.  Cn' : Cnp, Cnq, Cnr
   4  | # control vars
flap
aileron
elevator
rudder
 N N N N  | z' force CL  : CLd*
 N N N N  | y force CY   : CYd*
 N N N N  | x force CD   : CDd*
 N N N N  | x' mom.  Cl' : Cld*
 N N N N  | y mom.  Cm   : Cmd*
 N N N N  | z' mom.  Cn  : Cnd*
 N N N N  | Trefftz drag : CDffd*
 N N N N  | span eff.    : ed*
   0  | # design vars
 N  | Neutral point  Xnp
 N  | Clb Cnr / Clr Cnb ( > 1 if spirally stable )
```

The control and design blocks list the names one per line, then one row
per quantity with one number per variable. A row holds at most 40 numbers
on a line (`40(ES23.15)`); past 40 it goes on the next line, and the label
follows the last number. The design rows end in `g*`:

```mrf testdes st-1.txt
   5  | # design vars
Des1
 N N N N N  | z' force CL  : CLg*
 N N N N N  | x force CD   : CDg*
 N N N N N  | Trefftz drag : CDffg*
```

The spiral line holds -1.0E30 when AVL finds no spiral parameter (T098).

## SM: forces in stability axes, moments about the body axes (`DERMATM`)

`volar_aero::body_moment_derivatives_mrf`, after the head with id `DERMATM`:

```mrf vanilla sm-1.txt
DERMATM

Derivatives...
alpha, beta
 N N  | z force CL   : CLa, CLb
 N N  | y force CY   : CYa, CYb
 N N  | x force CD   : CDa, CDb
 N N  | roll  x mom. : Cla, Clb
 N N  | pitch y mom. : Cma, Cmb
 N N  | yaw   z mom. : Cna, Cnb
roll rate  p, pitch rate  q, yaw rate  r
 N N N  | z force      : CLp, CLq, CLr
 N N N  | y force      : CYp, CYq, CYr
 N N N  | x force      : CDp, CDq, CDr
 N N N  | roll  x mom. : Clp, Clq, Clr
 N N N  | pitch y mom. : Cmp, Cmq, Cmr
 N N N  | yaw   z mom. : Cnp, Cnq, Cnr
 N N N N  | z force      : CLd*
 N N N N  | x force      : CDd*
 N N N N  | Trefftz drag : CDffd*
 N  | Neutral point  Xnp
```

AVL quirk kept: the design block of SM has no `CDg*` row, although the
text listing prints one:

```mrf testdes sm-1.txt
 N N N N N  | z force      : CLg*
 N N N N N  | y force      : CYg*
 N N N N N  | roll  x mom. : Clg*
```

SM's spiral line uses the body-axis moments, so its value differs from ST's.

## SB: body-axis derivatives (`DERMATB`)

`volar_aero::body_axis_derivatives_mrf`, after the head with id `DERMATB`.
Derivatives are by the body velocities u, v, w and the rates; there is no
Trefftz-plane or neutral-point line:

```mrf vanilla sb-1.txt
DERMATB

Geometry-axis derivatives...
axial   vel. u, sideslip vel. v, normal  vel. w
 N N N  | x force CX : CXu, CXv, CXw
 N N N  | y force CY : CYu, CYv, CYw
 N N N  | z force CZ : CZu, CZv, CZw
 N N N  | x mom.  Cl : Clu, Clv, Clw
 N N N  | y mom.  Cm : Cmu, Cmv, Cmw
 N N N  | z mom.  Cn : Cnu, Cnv, Cnw
roll rate  p, pitch rate  q, yaw rate  r
 N N N  | x force CX : CXp, CXq ,CXr
 N N N  | y force CY : CYp, CYq, CYr
 N N N N  | x force CX : CXd*
 N N N N  | z mom.  Cn : Cnd*
```

AVL quirk kept: the label of the `CX` rate row reads `CXp, CXq ,CXr`.

## FN: surface forces (`MRFSURF`)

`volar_aero::surface_forces_mrf`. Its head has the axes and references but
no title or state. Per surface: `SURFACE`, the name with its trailing
blanks stripped, and two lines in `(I3,1X,n(ES23.15),1X,A)`:

```mrf vanilla fn-1.txt
SURF
VERSION 1.0
Standard axis orientation,  X fwd, Z down
 N N N      | Sref, Cref, Bref
 N N N      | Xref, Yref, Zref
     5      | # surfaces
SURFACE
Wing
  1 N N N N N N N N N | Surface Forces (referred to Sref,Cref,Bref, moments in body axes about Xref,Yref,Zref) : n Area CL CD Cm CY Cn Cl CDi CDv
  1 N N N N N | Surface Forces (referred to Ssurf, Cave about root LE on hinge axis) : n Ssurf Cave cl cd cdv
Wing (YDUP)
```

## FS: strip forces (`MRFSTRP`)

`volar_aero::strip_forces_mrf`. Per surface the name in all 40 bytes, a head
of four `I4,1X` counts, its loads, then one line per strip, `(I4,14(ES23.15))`,
with no label:

```mrf vanilla fs-1.txt
STRP
VERSION 1.0
Surface and Strip Forces by surface (referred to Sref,Cref,Bref about Xref,Yref,Zref)
     5      | surfaces
SURFACE
Wing
   1    8   12    1    | Surface #, # Chordwise, # Spanwise, First strip
 N N   | Surface area Ssurf, Ave. chord Cave
 N N N N N N N N   | CLsurf, Clsurf, CYsurf, Cmsurf, CDsurf, Cnsurf, CDisurf, CDvsurf; Forces referred to Sref, Cref, Bref about Xref, Yref, Zref
 N N   | CL_srf CD_srf; Forces referred to Ssurf, Cave
Strip Forces referred to Strip Area, Chord
j, Xle, Yle, Zle, Chord, Area, c_cl, ai, cl_perp, cl, cd, cdv, cm_c/4, cm_LE, C.P.x/c
   1 N N N N N N N N N N N N N N
```

AVL quirk kept: the last column is the raw centre of pressure,
`0.25 - cm_c/4 / cl` (999 when `cl` is zero), without the bounds the text
listing applies (`StripForceRow::xcp_raw`).

## FE: element forces (`MRFELE`)

`volar_aero::element_forces_mrf`. Per surface its name in 40 bytes, counts
and loads; per strip its head, geometry and loads; per vortex one line:

```mrf vanilla fe-1.txt
ELE
VERSION 1.0
Vortex Strengths (by surface, by strip)
     5      | # surfaces
SURFACE
Wing
   1    8   12    1    | Surface #, # Chordwise, # Spanwise, First strip
 N N   | Surface area, Ave. chord
 N N N N N N N N   | CLsurf, Clsurf, CYsurf, Cmsurf, CDsurf, Cnsurf, CDisurf, CDvsurf
 N N   | CL_srf CD_srf; Forces referred to Ssurf, Cave about hinge axis thru LE
STRIP
   1   8   1  | Strip #, # Chordwise, First Vortex
 N N N N N N N N  | Xle, Ave. Chord, Incidence (deg), Yle, Strip Width, Strip Area, Zle, Strip Dihed (deg)
 N N N N N N N N N  | cl, cd, cdv, cn, ca, cnc, wake dnwsh, cmLE, cm c/4
   1 N N N N N N  | I, X, Y, Z, DX, Slope, dCp
```

AVL quirk kept: the strip head is `(3(I4),2X,A)`, with no blank between the
fields, so a four-digit vortex number runs into the chordwise count (strip
137 of b737, 6 chordwise, first vortex 1500):

```mrf b737 fe-1.txt
 137   61500  | Strip #, # Chordwise, First Vortex
```

## FB: body forces (`MRFBODY`)

`volar_aero::body_forces_mrf`. One name line and one line of numbers per
body, `(I4,1X,9(ES23.15),1X,A)`:

```mrf bd fb-1.txt
BODY
VERSION 1.0
   1 | # bodies
   1 N N N N N N N N N | Body Forces (referred to Sref,Cref,Bref about Xref,Yref,Zref) : Ibdy Length Asurf Vol CL CD Cm CY Cn Cl
```

AVL quirk not kept: AVL's name line holds 40 NUL bytes (`MRFBODY` writes
`BTITLE(N)` with `N` not yet set). VOLAR writes the body's name there,
stripped of trailing blanks.

## HM: hinge moments (`MRFHINGE`)

`volar_aero::hinge_moments_mrf`. One line per control: its hinge moment, two
blanks and the name in 16 bytes (the deflection is not written):

```mrf vanilla hm-1.txt
HINGE
VERSION 1.0
Standard axis orientation,  X fwd, Z down
 N N      | Sref, Cref
   4  | # controls
 N  flap              | Control Hinge Moments (referred to Sref, Cref) : Chinge, Control
```

## CN: spanloading (`MRFCNC`)

`volar_aero::spanload_mrf`. One line of eight numbers per strip, without a
label: the first vortex's bound-leg midpoint (x, y, z), `cnc`, the local
`cl`, the chord, the strip width and the strip area.

```mrf vanilla cn-1.txt
CNC
VERSION 1.0
Strip Loadings:  XM, YM, ZM, CNCM, CLM, CHM, DYM, ASM
  41   | # strips
 N N N N N N N N
```

## VM: shear and bending moment (`MRFVM`)

`volar_aero::shear_bending_mrf`. The state, then per surface its name in 40
bytes, number and strip count `(2(I4,1X),3X,A)`, its y range and its curve
from the root to the tip:

```mrf vanilla vm-1.txt
VM
VERSION 1.0
Shear/q and Bending Moment/q vs Y
Plane Vanilla
 N N N N N N  | Mach, alpha, CLtot, beta, Sref, Bref
     5      | # surfaces
SURFACE
Wing
   1   12    | Surface #, # strips
 N N  | 2Ymin/Bref, 2Ymax/Bref
 N N N  | 2Y/Bref, Vz/(q*Sref), Mx/(q*Bref*Sref) : root
 N N N  | 2Y/Bref, Vz/(q*Sref), Mx/(q*Bref*Sref)
 N N N  | 2Y/Bref, Vz/(q*Sref), Mx/(q*Bref*Sref) : tip
```

The `y` values of the MRF file have 16 digits. The text listing of the
`VM` command prints the y range with 17 (list-directed output), so it
holds the exact value and the MRF file does not.
