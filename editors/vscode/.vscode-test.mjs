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
    env: { VOLAR_EXPECT_BUNDLED: process.env.VOLAR_EXPECT_BUNDLED ?? "" },
  },
  {
    // T1833: the same, with a stand-in `volar` program (test/stand-in) that
    // answers bd.avl's cases 1 and 2 from the volar-lsp test fixtures.
    label: "stand-in",
    files: "out/test-standin/**/*.test.js",
    workspaceFolder: "../../reference/avl-3.52/runs",
    launchArgs: ["--disable-extensions"],
    mocha: { ui: "tdd", timeout: 60000 },
    env: {
      VOLAR_CLI: path.join(here, "test", "stand-in", process.platform === "win32" ? "volar.cmd" : "volar.js"),
    },
  },
  {
    // T2586: the tests that run cases, with a `volar` program that is not
    // there, so that every run fails (T1618 bundles a real one for "main").
    label: "no-program",
    files: ["commands", "results", "tree"].map((f) => `out/test/${f}.test.js`),
    workspaceFolder: "../../reference/avl-3.52/runs",
    launchArgs: ["--disable-extensions"],
    mocha: { ui: "tdd", timeout: 60000 },
    env: { VOLAR_CLI: path.join(here, "no-such-volar"), VOLAR_EXPECT_BUNDLED: "" },
  },
]);
