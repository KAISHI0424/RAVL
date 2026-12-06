// Extension tests run inside a real VS Code (T500). The workspace is the AVL
// sample folder, so tests open AVL's own files.
import { defineConfig } from "@vscode/test-cli";

export default defineConfig({
  files: "out/test/**/*.test.js",
  workspaceFolder: "../../reference/avl-3.52/runs",
  launchArgs: ["--disable-extensions"],
  mocha: { ui: "tdd", timeout: 60000 },
});
