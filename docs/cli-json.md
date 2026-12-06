# `ravl` JSON output

Some `ravl` commands can print their result as JSON for scripts (and later
the GUI). The output is one JSON object on one line, followed by a newline,
on standard output. Keys are in alphabetical order. Nothing is printed on
standard error, and the exit code is the same as without `--json`.

## `ravl check --json <file.avl>` (T193)

The file loads (exit code 0):

```json
{"bodies":0,"file":"vanilla.avl","latin1":false,"status":"loaded","summary":{"bodies":0,"controls":4,"designs":0,"iysym":0,"izsym":0,"mach":0.0,"strips":41,"surfaces":5,"vortices":294,"ysym":0.0,"zsym":0.0},"surfaces":5,"warnings":[]}
```

| Key | Type | Meaning |
|-----|------|---------|
| `file` | string | The file name as given on the command line |
| `status` | `"loaded"` | The file loads as AVL loads it |
| `latin1` | bool | The file is not UTF-8 and was read as Latin-1 (the text output's note) |
| `warnings` | array | One `{"line": n, "message": text}` per warning, in the order AVL meets them (the text output's `file:n: warning: text` lines) |
| `surfaces` | number | Surfaces AVL builds, `YDUPLICATE` images included |
| `bodies` | number | Bodies AVL builds, `YDUPLICATE` images included |
| `summary` | object | AVL's own summary after `LOAD` (the text output's ` Mach =` ... lines; T271), below |

`summary` holds the numbers AVL prints, under AVL's names:

| Key | Type | Meaning |
|-----|------|---------|
| `mach` | number or `null` | `MACH` from the file header (`null` when it is not a finite number) |
| `bodies`, `surfaces` | number | `NBODY`, `NSURF`: images included (equal to the top-level counts) |
| `strips`, `vortices` | number | `NSTRIP`, `NVOR`: every surface's strips and vortices, images included. Exact even past 9999, where AVL prints `****` |
| `controls`, `designs` | number | `NCONTROL`, `NDESIGN`: control and design variables |
| `iysym` | -1, 0 or 1 | Y symmetry: 1 wall plane, -1 free surface, 0 none (the sign of the file's `iYsym`) |
| `izsym` | -1, 0 or 1 | Z symmetry: 1 ground plane, -1 free surface, 0 none |
| `ysym` | number | Always 0 in AVL 3.52 |
| `zsym` | number or `null` | `Zsym` from the file header |

Numbers are written so that reading them back gives the same 64-bit value.

AVL refuses the file, or RAVL can't read it (exit code 1):

```json
{"error":{"column":1,"line":12,"message":"..."},"file":"bad.avl","status":"error"}
```

| Key | Type | Meaning |
|-----|------|---------|
| `file` | string | The file name as given |
| `status` | `"error"` | The file does not load |
| `error.line`, `error.column` | number or `null` | Where AVL stops (1-based); `null` when the file can't be read at all |
| `error.message` | string | Why (the text output's `file:line:column: error: message`, or `can't read file: reason`) |

`ravl check --controls` (T273) has no JSON form yet: it can't be combined
with `--json`.
