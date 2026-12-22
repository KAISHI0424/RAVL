// T1952: the sweep quick fixes from ravl-lsp (T1946) reach a real VS Code:
// an unknown [output] column offers the nearest known names.

import * as assert from "assert";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import * as vscode from "vscode";
import type { RavlApi } from "../extension";

const TEXT = `[sweep]
model = "vanilla.avl"

[[parameter]]
path = "alpha"
values = [0, 2]

[output]
columns = ["CL", "Cmm"]
`;

suite("sweep quick fixes", () => {
  test("an unknown column offers Cm, Cmq and Cma", async () => {
    const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
    assert.ok(ext);
    const { client } = await ext.activate();
    assert.ok(client, "ravl-lsp was not started (build it with cargo build -p ravl-lsp)");
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ravl-fix-"));
    const uri = vscode.Uri.file(path.join(dir, "t.sweep.toml"));
    fs.writeFileSync(uri.fsPath, TEXT);
    const doc = await vscode.workspace.openTextDocument(uri);
    assert.strictEqual(doc.languageId, "ravl-sweep");
    const line = new vscode.Range(8, 0, 8, 0);
    // The client may still be starting: retry until the fixes come back.
    const end = Date.now() + 20000;
    let titles: string[] = [];
    while (Date.now() < end) {
      const actions = await vscode.commands.executeCommand<vscode.CodeAction[]>(
        "vscode.executeCodeActionProvider",
        uri,
        line,
        vscode.CodeActionKind.QuickFix.value,
      );
      // Only fixes that edit the file: VS Code 1.151's own "Fix" and
      // "Explain" (chat commands) come back too.
      titles = (actions ?? []).filter((a) => a.edit !== undefined).map((a) => a.title);
      if (titles.length > 0) {
        break;
      }
      await new Promise((r) => setTimeout(r, 250));
    }
    assert.deepStrictEqual(titles, ["Change to `Cm`", "Change to `Cmq`", "Change to `Cma`"]);
    fs.rmSync(dir, { recursive: true, force: true });
  });

  // T2315: a misspelt model name offers the file beside the sweep file (T2313).
  test("a misspelt model name offers vanilla.avl", async () => {
    const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
    assert.ok(ext);
    const { client } = await ext.activate();
    assert.ok(client, "ravl-lsp was not started (build it with cargo build -p ravl-lsp)");
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ravl-fix-file-"));
    fs.writeFileSync(path.join(dir, "vanilla.avl"), "x\n");
    const uri = vscode.Uri.file(path.join(dir, "t.sweep.toml"));
    fs.writeFileSync(uri.fsPath, TEXT.replace('"vanilla.avl"', '"vanila.avl"'));
    const doc = await vscode.workspace.openTextDocument(uri);
    assert.strictEqual(doc.languageId, "ravl-sweep");
    const line = new vscode.Range(1, 0, 1, 0);
    const end = Date.now() + 20000;
    let titles: string[] = [];
    while (Date.now() < end) {
      const actions = await vscode.commands.executeCommand<vscode.CodeAction[]>(
        "vscode.executeCodeActionProvider",
        uri,
        line,
        vscode.CodeActionKind.QuickFix.value,
      );
      titles = (actions ?? []).filter((a) => a.edit !== undefined).map((a) => a.title);
      if (titles.length > 0) {
        break;
      }
      await new Promise((r) => setTimeout(r, 250));
    }
    assert.deepStrictEqual(titles, ["Change to `vanilla.avl`"]);
    fs.rmSync(dir, { recursive: true, force: true });
  });
});
