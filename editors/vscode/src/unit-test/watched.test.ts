// T2384: the language client watches the model, mass and run files.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import { WATCHED_FILES } from "../watched";

test("T2384: the watched files are the .avl, .mass and .run files", () => {
  assert.strictEqual(WATCHED_FILES, "**/*.{avl,mass,run}");
  // The client hands the watcher to the server as its file events.
  const src = fs.readFileSync(path.join(__dirname, "..", "..", "src", "server.ts"), "utf8").replace(/\r\n/g, "\n");
  assert.ok(src.includes("vscode.workspace.createFileSystemWatcher(WATCHED_FILES)"));
  assert.ok(src.includes("synchronize: { fileEvents: watcher }"));
  assert.ok(src.includes("context.subscriptions.push(watcher)"));
});
