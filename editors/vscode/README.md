# RAVL for VS Code

Work with AVL files (`.avl`, `.mass`, `.run`) in VS Code, powered by RAVL, a
GPL-3.0 Rust port of MIT's AVL 3.52 (Mark Drela and Harold Youngren).

Status: early development (Phase 7a in `TASKS.md`). The first milestone adds
syntax colours, error checks and a model tree of the airplane.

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
