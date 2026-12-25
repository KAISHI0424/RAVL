// T500: the extension activates on AVL's sample files and maps each file
// kind to its language id.

import * as assert from "assert";
import * as path from "path";
import * as vscode from "vscode";
import type { VolarApi } from "../extension";

const EXTENSION_ID = "volar.volar";

function sample(name: string): vscode.Uri {
  const folder = vscode.workspace.workspaceFolders?.[0];
  assert.ok(folder, "tests must run with the AVL sample folder open");
  return vscode.Uri.file(path.join(folder.uri.fsPath, name));
}

suite("activation", () => {
  test("the extension is installed", () => {
    const ext = vscode.extensions.getExtension<VolarApi>(EXTENSION_ID);
    assert.ok(ext, `extension ${EXTENSION_ID} not found`);
  });

  test("opening vanilla.avl gives language avl and activates the extension", async () => {
    const doc = await vscode.workspace.openTextDocument(sample("vanilla.avl"));
    assert.strictEqual(doc.languageId, "avl");
    const ext = vscode.extensions.getExtension<VolarApi>(EXTENSION_ID);
    assert.ok(ext);
    const api = await ext.activate();
    assert.ok(ext.isActive);
    assert.strictEqual(api.version, ext.packageJSON.version);
    assert.match(api.version, /^\d+\.\d+\.\d+$/);
  });

  test("each AVL file kind maps to its own language id", async () => {
    const cases: [string, string][] = [
      ["b737.avl", "avl"],
      ["plane.mass", "avl-mass"],
      ["b737.mass", "avl-mass"],
      ["vanilla.run", "avl-run"],
      ["b737.run", "avl-run"],
      ["sd7037.dat", "plaintext"],
      ["../../../tests/data/polars/stall.polars", "avl-polars"], // T3066
    ];
    for (const [name, id] of cases) {
      const doc = await vscode.workspace.openTextDocument(sample(name));
      assert.strictEqual(doc.languageId, id, name);
    }
  });

  test("the show-version command is registered", async () => {
    await vscode.extensions.getExtension<VolarApi>(EXTENSION_ID)?.activate();
    const commands = await vscode.commands.getCommands(true);
    assert.ok(commands.includes("volar.showVersion"));
  });
});
