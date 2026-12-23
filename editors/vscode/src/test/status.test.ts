// T518: the VOLAR status bar item in a real VS Code.

import * as assert from "assert";
import * as path from "path";
import * as vscode from "vscode";
import type { VolarApi } from "../extension";

async function until(what: string, ok: () => boolean, ms = 20000): Promise<void> {
  const end = Date.now() + ms;
  while (!ok()) {
    if (Date.now() > end) {
      throw new Error(`timed out waiting for ${what}`);
    }
    await new Promise((r) => setTimeout(r, 50));
  }
}

suite("status bar", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  });

  test("vanilla.avl counts, an error after a breaking edit, hidden for other files", async () => {
    const ext = vscode.extensions.getExtension<VolarApi>("volar.volar");
    assert.ok(ext);
    const { status, tree } = await ext.activate();
    assert.ok(status && tree, "volar-lsp was not started (build it with cargo build -p volar-lsp)");
    const folder = vscode.workspace.workspaceFolders?.[0];
    assert.ok(folder);
    const uri = vscode.Uri.file(path.join(folder.uri.fsPath, "vanilla.avl"));
    const editor = await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
    await tree.refresh();
    await until("the counts", () => status.item.text === "$(symbol-structure) 3 surfaces (5 with images), 0 bodies, 41 strips");
    assert.ok(status.visible);
    // Break the Mach line.
    await editor.edit((e) => e.replace(new vscode.Range(2, 0, 2, 4), " x  "));
    await until("the error", () => status.item.text === "$(error) VOLAR: error on line 3");
    // Another kind of file hides it.
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument({ language: "plaintext", content: "x" }));
    await until("hidden", () => !status.visible);
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  });
});
