// T516: keyword completion from ravl-lsp in a real VS Code.

import * as assert from "assert";
import * as vscode from "vscode";
import type { RavlApi } from "../extension";

suite("completion", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  });

  test("SECTION is offered after a surface, with its data line as a snippet", async () => {
    const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
    assert.ok(ext);
    await ext.activate();
    const doc = await vscode.workspace.openTextDocument({
      language: "avl",
      content: "Plane\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nWing\n8 1.0\nSE\n",
    });
    await vscode.window.showTextDocument(doc);
    const end = Date.now() + 20000;
    let section: vscode.CompletionItem | undefined;
    while (section === undefined && Date.now() < end) {
      const list = await vscode.commands.executeCommand<vscode.CompletionList>(
        "vscode.executeCompletionItemProvider",
        doc.uri,
        new vscode.Position(8, 2),
      );
      section = list?.items.find((i) => (typeof i.label === "string" ? i.label : i.label.label) === "SECTION");
      await new Promise((r) => setTimeout(r, 100));
    }
    assert.ok(section, "SECTION was not offered");
    const insert = section.insertText;
    assert.ok(insert instanceof vscode.SnippetString);
    assert.strictEqual(insert.value, "SECTION\n${1:Xle}  ${2:Yle}  ${3:Zle}  ${4:Chord}  ${5:Ainc}");
  });
});
