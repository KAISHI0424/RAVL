// T2384: the language client watches the model, mass and run files.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import { FOLDER_FILES, FolderWatches, WATCHED_FILES } from "../watched";

test("T2384: the watched files are the .avl, .mass and .run files", () => {
  assert.strictEqual(WATCHED_FILES, "**/*.{avl,mass,run}");
  // The client hands the watcher to the server as its file events.
  const src = fs.readFileSync(path.join(__dirname, "..", "..", "src", "server.ts"), "utf8").replace(/\r\n/g, "\n");
  assert.ok(src.includes("vscode.workspace.createFileSystemWatcher(WATCHED_FILES)"));
  assert.ok(src.includes("synchronize: { fileEvents: watcher }"));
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
  assert.strictEqual(FOLDER_FILES, "*.{avl,mass,run}");
});
