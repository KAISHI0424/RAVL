// T507: hover help from volar-lsp in a real VS Code.

import * as assert from "assert";
import * as path from "path";
import * as vscode from "vscode";
import type { VolarApi } from "../extension";

function text(h: vscode.Hover): string {
  return h.contents
    .map((c) => (typeof c === "string" ? c : "value" in c ? c.value : ""))
    .join("\n");
}

suite("hover", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.closeActiveEditor");
  });

  test("vanilla.avl: SURFACE keyword and the Chord column", async () => {
    const ext = vscode.extensions.getExtension<VolarApi>("volar.volar");
    assert.ok(ext);
    const { client } = await ext.activate();
    assert.ok(client, "volar-lsp was not started (build it with cargo build -p volar-lsp)");
    const folder = vscode.workspace.workspaceFolders?.[0];
    assert.ok(folder);
    const uri = vscode.Uri.file(path.join(folder.uri.fsPath, "vanilla.avl"));
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
    // The client may still be starting: retry until a hover comes back.
    const hoverAt = async (line: number, ch: number): Promise<string> => {
      const end = Date.now() + 20000;
      for (;;) {
        const hs = await vscode.commands.executeCommand<vscode.Hover[]>(
          "vscode.executeHoverProvider",
          uri,
          new vscode.Position(line, ch),
        );
        const all = (hs ?? []).map(text).join("\n");
        if (all.includes("**") || Date.now() > end) {
          return all;
        }
        await new Promise((r) => setTimeout(r, 100));
      }
    };
    assert.ok((await hoverAt(12, 0)).includes("**SURFACE**"));
    assert.ok(
      (await hoverAt(25, 24)).includes(
        "**Chord** (Lunit) - the airfoil's chord (trailing edge at Xle+Chord, Yle, Zle)",
      ),
    );
  });
});
