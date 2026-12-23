// T2554: the run-case commands from a `.run` file: they act on the `.avl`
// file of the same name, open or not, and Run Case runs the case the cursor
// is in. Runs after results.test.ts, whose toolbar checks want no All cases table.

import * as assert from "assert";
import * as path from "path";
import * as vscode from "vscode";
import { COMMANDS } from "../commands/messages";
import type { VolarApi } from "../extension";

suite("run cases from a .run file", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  });

  test("bd.run: the cursor's case, and Run All Cases", async () => {
    const a = await vscode.extensions.getExtension<VolarApi>("volar.volar")?.activate();
    assert.ok(a?.client, "the server is running");
    const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ?? "";
    // By the palette (no argument) and by the title bar's button (the .run file's URI).
    const runUri = vscode.Uri.file(path.join(folder, "bd.run"));
    const doc = await vscode.workspace.openTextDocument(runUri);
    const editor = await vscode.window.showTextDocument(doc, vscode.ViewColumn.One);
    const header = (n: number) =>
      doc
        .getText()
        .split(/\r?\n/)
        .findIndex((l) => new RegExp(`Run case\\s+${n}:`).test(l));
    for (const [n, args] of [
      [2, []],
      [4, [runUri]],
    ] as const) {
      const at = new vscode.Position(header(n) + 3, 0);
      editor.selection = new vscode.Selection(at, at);
      const from = await vscode.commands.executeCommand<{ schema: number } | null>(COMMANDS.runCase, ...args);
      assert.strictEqual(from?.schema, 1, `case ${n}`);
      assert.strictEqual(a.results?.last?.case, n);
      assert.match(a.results?.last?.uri ?? "", /\/bd\.avl$/);
      await vscode.window.showTextDocument(doc, vscode.ViewColumn.One);
    }
    // Run All Cases from the .run file: every case of bd.avl, which no editor shows.
    const summary = await vscode.commands.executeCommand<string | undefined>(COMMANDS.runAllCases);
    assert.match(summary ?? "", /^VOLAR: 7 cases run/);
    assert.ok(!vscode.window.visibleTextEditors.some((e) => e.document.uri.path.endsWith("/bd.avl")));
  });
});
