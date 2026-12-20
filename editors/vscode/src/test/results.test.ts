// T120: the results panel opens beside vanilla.avl when a run case runs
// from the tree, and draws the answer. CI's extension tests have only
// ravl-lsp (the `ravl` program comes with T1618), so the panel shows the
// server's "can't find the ravl program" message there; with `ravl` on
// PATH it draws vanilla's tables.

import * as assert from "assert";
import * as path from "path";
import * as vscode from "vscode";
import type { RavlApi } from "../extension";
import type { ResultsReport } from "../panels/results";

suite("results panel", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  });

  test("running vanilla's case 1 opens the panel and draws the answer", async () => {
    const folder = vscode.workspace.workspaceFolders?.[0];
    assert.ok(folder);
    const uri = vscode.Uri.file(path.join(folder.uri.fsPath, "vanilla.avl"));
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
    const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
    assert.ok(ext);
    const a = await ext.activate();
    assert.ok(a.results && a.runner, "the server is running");
    const results = a.results;
    const drawn = new Promise<ResultsReport>((resolve) => {
      const d = results.onDidReport((r) => {
        d.dispose();
        resolve(r);
      });
    });
    await vscode.commands.executeCommand("ravl.runCase", uri, 1);
    const r = await drawn;
    assert.strictEqual(results.last?.case, 1);
    assert.strictEqual(results.last?.uri, uri.toString());
    const shown = results.current;
    assert.ok(shown);
    if (results.last?.answer?.ok === true) {
      assert.strictEqual(r.heading, "Plane Vanilla, run case 1: -unnamed-");
      assert.strictEqual(r.tables, 7);
      assert.strictEqual(shown.error, null);
    } else {
      assert.strictEqual(r.heading, "run case 1");
      assert.strictEqual(r.tables, 0);
      assert.ok(shown.error?.startsWith("can't find the ravl program"), String(shown.error));
    }
  });
});
