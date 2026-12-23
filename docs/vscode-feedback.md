# VS Code extension: feedback

What people found when using the extension (T511), and what was done.

## Claude's walk-through, 2026-12-22

VS Code 1.151 on Linux with AVL's sample files: the tree, hovers, Run Case,
Run All Cases, Show Modes, the 3D view, a mass file and the sweep form.

| Found | Done |
| --- | --- |
| A case can't be run from its `.run` file: no button, no command | T2554: Run Case, Trim, Show Modes, Run All Cases and Run Failed Cases work there; Run Case takes the case the cursor is in |
| `b737.run`: the unit after `706684.` (a number ending in a dot) has no colour | T2555 |
| The 3D legend shows rounding noise, `min -2.469e-17` | T2556: shown as 0 |
| In a narrow 3D panel the counts lie under the view buttons | T2557: they move below the buttons |
| The status bar counts 11 surfaces where the tree and the 3D view count 7 | T2558: "7 surfaces (11 with images)" everywhere |
| A 3D view opened after a run isn't coloured by it | T2559 |

## Kaishi's feedback

None yet (T511 is open).
