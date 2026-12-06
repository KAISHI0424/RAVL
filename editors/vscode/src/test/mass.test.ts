// T514: error checks for .mass files in a real VS Code.

import * as assert from "assert";
import * as vscode from "vscode";
import type { RavlApi } from "../extension";

suite("mass checks", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  });

  test("a bad table line in a .mass document gets a warning", async () => {
    const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
    assert.ok(ext);
    const { client } = await ext.activate();
    assert.ok(client, "ravl-lsp was not started (build it with cargo build -p ravl-lsp)");
    const doc = await vscode.workspace.openTextDocument({
      language: "avl-mass",
      content: "Lunit = 1 m\n1.0 2.0 3.0 4.0\n1.0 2.0 x 4.0\n",
    });
    await vscode.window.showTextDocument(doc);
    const end = Date.now() + 20000;
    let got: vscode.Diagnostic[] = [];
    while (got.length === 0 && Date.now() < end) {
      await new Promise((r) => setTimeout(r, 100));
      got = vscode.languages.getDiagnostics(doc.uri);
    }
    assert.deepStrictEqual(
      got.map((d) => [d.range.start.line, d.severity, d.source, d.message]),
      [[2, vscode.DiagnosticSeverity.Warning, "ravl", "bad data line ignored: expected a number, found 'x'"]],
    );
  });
});
