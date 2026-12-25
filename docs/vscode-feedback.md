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

## Claude's walk-through, 2026-12-24

On Kaishi's Windows PC (VOLAR 0.0.1) and, with the newest version, on Linux.

| Found | Done |
| --- | --- |
| The 3D view cuts off a wing tip in a panel narrower than it is high, and the Iso button doesn't help | T2834 |
| A sweep's results appear only in the terminal | T1617: a plot and a table; T2834: a new sweep file names the CSV they come from |
| A new alpha sweep starts with a red note that the alpha trim is dropped, which is as it should be | T2834: grey |
| The side bar's title reads "VOLAR: VOLAR Model" | T2834: "VOLAR: Model" |
| The sweep form's Derived values section is empty without a word, and the grey buttons have no edge in a dark theme | T2834 |
| The modes table's `period s` column aligns left because of its "-" | T2834 |
| The run case picker shows five equal lines for `vanilla.avl`: the cases differ only in sideslip | T2835 |
| Results open at the last model's scroll position, and a screen of blank space follows the last table | T2836 |
| The 3D view doesn't say which run case colours it, and its help covers the top of the colour scale | T2837 |
| A click on a strip opens a second tab of the `.avl` file that is open already | T2838 |
| Zeros show as "-0.00000" | T2839 |
| `vanilla.run` shows runs of red "NUL", bytes AVL itself wrote | T2840: not drawn |

## Kaishi's feedback

| Found | Done |
| --- | --- |
| 2026-12-24: the red "NUL" bars in `vanilla.run` | T2840: not drawn (the file keeps the bytes) |
| 2026-12-24: AVL's plots are missing or drawn in another way: "you need to cover all of them" | The Trefftz plane plot T2841 to T2844, the root locus T2845 and T2846, the geometry plot's items T2847 to T2857, the mode animation T1640 and T2858 |
