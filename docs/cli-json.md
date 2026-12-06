# `ravl` JSON output

Some `ravl` commands can print their result as JSON for scripts (and later
the GUI). The output is one JSON object on one line, followed by a newline,
on standard output. Keys are in alphabetical order. Nothing is printed on
standard error, and the exit code is the same as without `--json`.

## `ravl check --json <file.avl>` (T193)

The file loads (exit code 0):

```json
{"bodies":0,"file":"vanilla.avl","latin1":false,"status":"loaded","surfaces":5,"warnings":[]}
```

| Key | Type | Meaning |
|-----|------|---------|
| `file` | string | The file name as given on the command line |
| `status` | `"loaded"` | The file loads as AVL loads it |
| `latin1` | bool | The file is not UTF-8 and was read as Latin-1 (the text output's note) |
| `warnings` | array | One `{"line": n, "message": text}` per warning, in the order AVL meets them (the text output's `file:n: warning: text` lines) |
| `surfaces` | number | Surfaces AVL builds, `YDUPLICATE` images included |
| `bodies` | number | Bodies AVL builds, `YDUPLICATE` images included |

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

AVL's own summary after `LOAD` (strips, vortices, control and design
variables, symmetry planes) is added by T271.
