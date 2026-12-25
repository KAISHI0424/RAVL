// T2384: the language client watches the model, mass and run files.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import { FOLDER_FILES, FolderWatches, TREE_WATCH_GLOB, WATCHED_FILES, treeWatches } from "../watched";

test("T2384: the watched files are the .avl, .mass and .run files", () => {
  assert.strictEqual(WATCHED_FILES, "**/*.{avl,mass,run,dat,polars,csv,pol,txt}"); // T2391: .dat too; T3066: polars
  // The client hands the watcher to the server as its file events.
  const src = fs.readFileSync(path.join(__dirname, "..", "..", "src", "server.ts"), "utf8").replace(/\r\n/g, "\n");
  assert.ok(src.includes("vscode.workspace.createFileSystemWatcher(WATCHED_FILES)"));
  assert.ok(src.includes("synchronize: { fileEvents: watcher,"));
  assert.ok(src.includes("context.subscriptions.push(watcher)"));
});

test("T2385: one folder watcher while any sweep file of the folder is open", () => {
  const w = new FolderWatches();
  assert.strictEqual(w.open("/a"), true, "the first opens the watcher");
  assert.strictEqual(w.open("/a"), false, "a second shares it");
  assert.strictEqual(w.open("/b"), true);
  assert.deepStrictEqual(w.folders(), ["/a", "/b"]);
  assert.strictEqual(w.close("/a"), false, "one still open");
  assert.strictEqual(w.close("/a"), true, "the last closes it");
  assert.deepStrictEqual(w.folders(), ["/b"]);
  assert.strictEqual(w.close("/a"), false, "nothing left to close");
  assert.strictEqual(w.close("/c"), false, "never opened");
  assert.strictEqual(w.close("/b"), true);
  assert.deepStrictEqual(w.folders(), []);
  assert.strictEqual(FOLDER_FILES, "*.{avl,mass,run,dat,polars}"); // T2391: .dat too
});

test("T2387: the model tree rebuilds on model, mass and run changes too", () => {
  assert.strictEqual(TREE_WATCH_GLOB, "{*.sweep.toml,*.csv,*.avl,*.mass,*.run,*.dat}"); // T2393: .dat too
  for (const name of ["b.sweep.toml", "out.csv", "plane.avl", "plane.MASS", "plane.run"]) {
    assert.strictEqual(treeWatches(name), true, name);
  }
  for (const name of ["notes.txt", "sweep.toml.bak", "plane.dat.bak", "run"]) {
    assert.strictEqual(treeWatches(name), false, name);
  }
  const src = fs
    .readFileSync(path.join(__dirname, "..", "..", "src", "tree", "provider.ts"), "utf8")
    .replace(/\r\n/g, "\n");
  assert.ok(src.includes("new vscode.RelativePattern(vscode.Uri.file(folder), TREE_WATCH_GLOB)"));
});

test("T2388: the sweep editor form refetches on model, mass and run changes", () => {
  const src = fs
    .readFileSync(path.join(__dirname, "..", "..", "src", "panels", "sweep.ts"), "utf8")
    .replace(/\r\n/g, "\n");
  assert.ok(
    src.includes("new vscode.RelativePattern(vscode.Uri.file(path.dirname(document.uri.fsPath)), FOLDER_FILES)"),
  );
  for (const event of ["onDidCreate", "onDidChange", "onDidDelete"]) {
    assert.ok(src.includes(`files?.${event}(refetch)`), event);
  }
  assert.ok(src.includes("const refetch = (): void => void sendForm();"));
  // Disposed with the panel.
  assert.ok(src.includes("{ dispose: () => files?.dispose() },"));
});

test("T2390: docs/vscode-model.md names the watched files and the refresh", () => {
  const doc = fs
    .readFileSync(path.join(__dirname, "..", "..", "..", "..", "docs", "vscode-model.md"), "utf8")
    .replace(/\r\n/g, "\n");
  const at = doc.indexOf("\n# Files changed on disk (T2383)\n");
  assert.ok(at >= 0, "the section is there");
  const section = doc.slice(at).replace(/\s+/g, " ");
  for (const words of [
    `\`${WATCHED_FILES}\``,
    `\`${FOLDER_FILES}\``,
    "`workspace/didChangeWatchedFiles`",
    "`workspace/inlayHint/refresh`",
  ]) {
    assert.ok(section.includes(words), words);
  }
});

test("T2393: the 3D view follows airfoil and body files through the tree", () => {
  for (const name of ["sd7037.dat", "FUSE.DAT"]) {
    assert.strictEqual(treeWatches(name), true, name);
  }
  // The geometry panel redraws on every tree refresh.
  const src = fs
    .readFileSync(path.join(__dirname, "..", "..", "src", "panels", "geometry.ts"), "utf8")
    .replace(/\r\n/g, "\n");
  assert.ok(src.includes("tree.onDidRefresh(() => void this.update())"));
});
