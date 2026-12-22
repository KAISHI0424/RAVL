// Extension tests run inside a real VS Code (T500). The workspace is the AVL
// sample folder, so tests open AVL's own files.
import { defineConfig } from "@vscode/test-cli";
import * as path from "path";
import { fileURLToPath } from "url";

const here = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig([
  {
    label: "main",
    files: "out/test/**/*.test.js",
    workspaceFolder: "../../reference/avl-3.52/runs",
    launchArgs: ["--disable-extensions"],
    mocha: { ui: "tdd", timeout: 60000 },
    // T510: CI sets this when the server is bundled in server/.
    env: { RAVL_EXPECT_BUNDLED: process.env.RAVL_EXPECT_BUNDLED ?? "" },
  },
  {
    // T1833: the same, with a stand-in `ravl` program (test/stand-in) that
    // answers bd.avl's cases 1 and 2 from the ravl-lsp test fixtures.
    label: "stand-in",
    files: "out/test-standin/**/*.test.js",
    workspaceFolder: "../../reference/avl-3.52/runs",
    launchArgs: ["--disable-extensions"],
    mocha: { ui: "tdd", timeout: 60000 },
    env: {
      RAVL_CLI: path.join(here, "test", "stand-in", process.platform === "win32" ? "ravl.cmd" : "ravl.js"),
    },
  },
]);
