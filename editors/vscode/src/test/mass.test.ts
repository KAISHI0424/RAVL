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

suite("mass hover and hints", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  });

  test("table columns are named in hovers and hints", async () => {
    const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
    assert.ok(ext);
    await ext.activate();
    const doc = await vscode.workspace.openTextDocument({
      language: "avl-mass",
      content: "Lunit = 1 m\n 2.0 1.0 0 0\n",
    });
    await vscode.window.showTextDocument(doc);
    const end = Date.now() + 20000;
    let hover = "";
    while (!hover.includes("**x**") && Date.now() < end) {
      const hs = await vscode.commands.executeCommand<vscode.Hover[]>(
        "vscode.executeHoverProvider",
        doc.uri,
        new vscode.Position(1, 5),
      );
      hover = (hs ?? [])
        .flatMap((h) => h.contents.map((c) => (typeof c === "string" ? c : "value" in c ? c.value : "")))
        .join("\n");
      await new Promise((r) => setTimeout(r, 100));
    }
    assert.ok(hover.includes("**x** (Lunit) - x of the item's own CG"), hover);
    const hints = await vscode.commands.executeCommand<vscode.InlayHint[]>(
      "vscode.executeInlayHintProvider",
      doc.uri,
      new vscode.Range(0, 0, 2, 0),
    );
    assert.deepStrictEqual(
      (hints ?? []).map((h) => (typeof h.label === "string" ? h.label : "")),
      // T2409: and the total after the last row.
      ["mass:", "x:", "y:", "z:", "total 2 Munit, CG x 1 y 0 z 0 m"],
    );
  });
});
