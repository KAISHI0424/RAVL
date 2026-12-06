# RAVL for VS Code

Work with AVL files (`.avl`, `.mass`, `.run`) in VS Code, powered by RAVL, a
GPL-3.0 Rust port of MIT's AVL 3.52 (Mark Drela and Harold Youngren).

Status: early development (Phase 7a in `TASKS.md`). The first milestone adds
syntax colours, error checks and a model tree of the airplane.

**3D view:** run **RAVL: Show 3D Geometry** (or the globe button on the RAVL
Model tree) to draw the open `.avl` file's surfaces, panels and bodies beside
the editor. Drag to orbit, Shift+drag or right-drag to pan, scroll to zoom,
double-click to frame the whole model. Selecting a tree item highlights its
surface (and its `YDUPLICATE` image); clicking a surface jumps to its
`SURFACE` line. The view redraws as you edit.

## Install a build from CI

Every pull request's "VS Code extension" CI run uploads one `.vsix` per
system (`ravl-win32-x64`, `ravl-darwin-arm64`, `ravl-darwin-x64`,
`ravl-linux-x64`), with the `ravl-lsp` server inside. Download the one for
your computer from the run's Artifacts, unzip it, then in VS Code run
**Extensions: Install from VSIX...** and pick the file.

## Try it from source

1. Install [Node.js](https://nodejs.org) (LTS) once.
2. In this folder run `npm install`, and build the server once with
   `cargo build -p ravl-lsp` (from the repository root).
3. Open the repository in VS Code and press F5 ("Run RAVL extension"): a second
   VS Code window opens with the extension loaded from source.

## Checks

```
npm run lint
npm run test:unit       # colours of every AVL sample file, tree nodes (no VS Code needed)
npm run update:grammar  # rewrite the colour snapshots after an intended change
npm test        # runs the tests inside a real VS Code (build the server first:
                # cargo build -p ravl-lsp)
npm run package # builds ravl.vsix
```
