// T1952: the sweep quick fixes from volar-lsp (T1946) reach a real VS Code:
// an unknown [output] column offers the nearest known names.

import * as assert from "assert";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import * as vscode from "vscode";
import type { VolarApi } from "../extension";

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
    const ext = vscode.extensions.getExtension<VolarApi>("volar.volar");
    assert.ok(ext);
    const { client } = await ext.activate();
    assert.ok(client, "volar-lsp was not started (build it with cargo build -p volar-lsp)");
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "volar-fix-"));
    const uri = vscode.Uri.file(path.join(dir, "t.sweep.toml"));
    fs.writeFileSync(uri.fsPath, TEXT);
    const doc = await vscode.workspace.openTextDocument(uri);
    assert.strictEqual(doc.languageId, "volar-sweep");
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
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  });

  // T2315: a misspelt model name offers the file beside the sweep file (T2313).
  test("a misspelt model name offers vanilla.avl", async () => {
    const ext = vscode.extensions.getExtension<VolarApi>("volar.volar");
    assert.ok(ext);
    const { client } = await ext.activate();
    assert.ok(client, "volar-lsp was not started (build it with cargo build -p volar-lsp)");
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "volar-fix-file-"));
    fs.writeFileSync(path.join(dir, "vanilla.avl"), "x\n");
    const uri = vscode.Uri.file(path.join(dir, "t.sweep.toml"));
    fs.writeFileSync(uri.fsPath, TEXT.replace('"vanilla.avl"', '"vanila.avl"'));
    const doc = await vscode.workspace.openTextDocument(uri);
    assert.strictEqual(doc.languageId, "volar-sweep");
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
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  });

  // T2428: a .run file's unknown control name is marked (T2424) and
  // offers the model's control (T2425); applying it clears the mark.
  test("bd.run: a misspelt rudder line offers rudder", async () => {
    const ext = vscode.extensions.getExtension<VolarApi>("volar.volar");
    assert.ok(ext);
    const { client } = await ext.activate();
    assert.ok(client, "volar-lsp was not started (build it with cargo build -p volar-lsp)");
    const runs = path.resolve(__dirname, "..", "..", "..", "..", "reference", "avl-3.52", "runs");
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "volar-fix-run-"));
    fs.copyFileSync(path.join(runs, "bd.avl"), path.join(dir, "bd.avl"));
    const text = fs
      .readFileSync(path.join(runs, "bd.run"), "utf8")
      .replace(/\r\n/g, "\n")
      .replace(" rudder       ->", " rudderr      ->");
    const uri = vscode.Uri.file(path.join(dir, "bd.run"));
    fs.writeFileSync(uri.fsPath, text);
    const doc = await vscode.workspace.openTextDocument(uri);
    assert.strictEqual(doc.languageId, "avl-run");
    const row = text.split("\n").findIndex((l) => l.startsWith(" rudderr "));
    const end = Date.now() + 20000;
    let marks: vscode.Diagnostic[] = [];
    while (marks.length === 0 && Date.now() < end) {
      marks = vscode.languages.getDiagnostics(uri);
      await new Promise((r) => setTimeout(r, 100));
    }
    assert.deepStrictEqual(
      marks.map((d) => [d.range.start.line, d.message]),
      [[row, "Ignoring unrecognized variable: rudderr"]],
    );
    const actions = await vscode.commands.executeCommand<vscode.CodeAction[]>(
      "vscode.executeCodeActionProvider",
      uri,
      new vscode.Range(row, 0, row, 0),
      vscode.CodeActionKind.QuickFix.value,
    );
    const fixes = (actions ?? []).filter((a) => a.edit !== undefined);
    assert.deepStrictEqual(
      fixes.map((a) => a.title),
      ["Change to `rudder`"],
    );
    assert.ok(fixes[0].edit && (await vscode.workspace.applyEdit(fixes[0].edit)));
    assert.ok(doc.lineAt(row).text.startsWith(" rudder       ->"), doc.lineAt(row).text);
    const cleared = Date.now() + 20000;
    while (vscode.languages.getDiagnostics(uri).length > 0 && Date.now() < cleared) {
      await new Promise((r) => setTimeout(r, 100));
    }
    assert.deepStrictEqual(vscode.languages.getDiagnostics(uri), []);
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  });
});
