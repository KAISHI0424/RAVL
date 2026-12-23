// T517: go to definition and references for CONTROL names in a real VS Code.

import * as assert from "assert";
import * as path from "path";
import * as vscode from "vscode";
import type { VolarApi } from "../extension";

suite("control names", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.closeActiveEditor");
  });

  test("vanilla.avl: aileron's definition and references", async () => {
    const ext = vscode.extensions.getExtension<VolarApi>("volar.volar");
    assert.ok(ext);
    await ext.activate();
    const folder = vscode.workspace.workspaceFolders?.[0];
    assert.ok(folder);
    const uri = vscode.Uri.file(path.join(folder.uri.fsPath, "vanilla.avl"));
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
    const end = Date.now() + 20000;
    let refs: vscode.Location[] = [];
    while (refs.length === 0 && Date.now() < end) {
      refs =
        (await vscode.commands.executeCommand<vscode.Location[]>(
          "vscode.executeReferenceProvider",
          uri,
          new vscode.Position(52, 2),
        )) ?? [];
      await new Promise((r) => setTimeout(r, 100));
    }
    // T2469: the .avl lines, then vanilla.run's aileron constraint lines.
    assert.deepStrictEqual(
      refs.map(
        (l) =>
          `${path.basename(l.uri.fsPath)} ${l.range.start.line}:${l.range.start.character}-${l.range.end.character}`,
      ),
      [
        "vanilla.avl 35:0-7",
        "vanilla.avl 52:0-7",
        "vanilla.run 10:1-8",
        "vanilla.run 54:1-8",
        "vanilla.run 98:1-8",
        "vanilla.run 142:1-8",
        "vanilla.run 186:1-8",
      ],
    );
    const defs =
      (await vscode.commands.executeCommand<(vscode.Location | vscode.LocationLink)[]>(
        "vscode.executeDefinitionProvider",
        uri,
        new vscode.Position(52, 2),
      )) ?? [];
    assert.strictEqual(defs.length, 1);
    const d = defs[0];
    const range = "range" in d ? d.range : d.targetRange;
    assert.strictEqual(range.start.line, 35);
  });
});
