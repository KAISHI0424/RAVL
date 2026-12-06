# `ravl/model`: the model tree JSON

The RAVL language server (`crates/ravl-lsp`) answers the custom request
`ravl/model` with a JSON view of an open `.avl` document. The VS Code
extension's RAVL Model tree is built from it (T505, T506).

**Request:** `{"textDocument": {"uri": "<document uri>"}}`.
**Answer:** the object below, or `null` when the document is not open or is
not an AVL configuration file (language id `avl`).

The items (title, surfaces, sections, controls, design variables, bodies)
come from the file's keyword lines, so they are there even while the file has
an error. `header` and `summary` are there only when the file loads.
All `line` and `endLine` values are 0-based (LSP convention).

| Field | Type | Meaning |
|---|---|---|
| `schema` | number | Version of this shape, now `1`; bumped on any incompatible change |
| `status` | `"loaded"` or `"error"` | Whether RAVL loads the file (as `ravl check` does) |
| `error` | object or `null` | For `"error"`: `line` (0-based), `column` (1-based character), `message` |
| `warnings` | number | How many warnings the load gave (0 on error) |
| `title` | object or `null` | The configuration header block: `name` (the title line), `line`, `endLine` |
| `header` | object or `null` | Header values: `title`, `mach`, `iysym`, `izsym`, `zsym`, `sref`, `cref`, `bref`, `xyzRef` (3 numbers), `cdp` (number or `null`) |
| `summary` | object or `null` | AVL's counts after `LOAD`: `bodies`, `surfaces`, `strips`, `vortices` (images included), `controls`, `designs` |
| `surfaces` | array | Each: `name`, `detail` (Nchord, Nspan), `line` (the `SURFACE` line), `endLine`, `sections` |
| `surfaces[].sections` | array | Each: `index` (1-based in its surface), `detail` (y, chord), `line`, `endLine`, `controls` and `designs` (each `{name, line}`) |
| `bodies` | array | Each: `name`, `detail` (Nbody), `line`, `endLine` |
| `controls` | array | One per AVL control variable, in order: `name`, `uses` (each `{surface, section, line}`) |
| `designs` | array | One per AVL design variable, in order: `name`, `uses` |

Controls and design variables are grouped the way AVL numbers them when the
file loads (exact names for controls, name prefixes for design variables);
while the file has an error they are grouped by exact name.

Example (shortened, AVL's `vanilla.avl`):

```json
{
  "schema": 1,
  "status": "loaded",
  "error": null,
  "warnings": 0,
  "title": {"name": "Plane Vanilla", "line": 0, "endLine": 8},
  "summary": {"bodies": 0, "surfaces": 5, "strips": 41, "vortices": 294, "controls": 4, "designs": 0},
  "surfaces": [{"name": "Wing", "detail": "Nchord 8, Nspan 12", "line": 12, "endLine": 55, "sections": ["..."]}],
  "controls": [{"name": "flap", "uses": [{"surface": "Wing", "section": 1, "line": 31}, {"surface": "Wing", "section": 2, "line": 48}]}]
}
```

The full answers for `vanilla.avl`, `bd.avl` and `testdes.avl` are in
`crates/ravl-lsp/tests/model/`.
