// T506: the RAVL Model tree in a real VS Code, with the ravl-lsp server
// (built by `cargo build -p ravl-lsp` before the tests run).

import * as assert from "assert";
import * as path from "path";
import * as vscode from "vscode";
import type { RavlApi } from "../extension";
import type { Node } from "../tree/nodes";

function sample(name: string): vscode.Uri {
  const folder = vscode.workspace.workspaceFolders?.[0];
  assert.ok(folder);
  return vscode.Uri.file(path.join(folder.uri.fsPath, name));
}

async function until<T>(what: string, get: () => T | undefined, ms = 20000): Promise<T> {
  const end = Date.now() + ms;
  for (;;) {
    const v = get();
    if (v !== undefined) {
      return v;
    }
    if (Date.now() > end) {
      throw new Error(`timed out waiting for ${what}`);
    }
    await new Promise((r) => setTimeout(r, 50));
  }
}

async function api(): Promise<RavlApi> {
  const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
  assert.ok(ext);
  return ext.activate();
}

suite("model tree", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  });

  test("vanilla.avl: labels, click to jump, error badge after a breaking edit", async () => {
    const uri = sample("vanilla.avl");
    const editor = await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
    const { tree, client } = await api();
    assert.ok(client, "ravl-lsp was not started (build it with cargo build -p ravl-lsp)");
    assert.ok(tree);
    await tree.refresh();
    const top = await until("the model", () =>
      tree.current?.status === "loaded" && tree.document?.toString() === uri.toString()
        ? tree.getChildren()
        : undefined,
    );
    assert.deepStrictEqual(
      top.map((n) => n.label),
      ["Plane Vanilla", "Surfaces (3)", "Bodies (0)", "Controls (4)", "Design variables (0)"],
    );
    const surfaces = tree.getChildren(top[1]);
    assert.deepStrictEqual(
      surfaces.map((n) => n.label),
      ["Wing", "H-stab", "V-stab"],
    );
    const sections = tree.getChildren(surfaces[0]);
    assert.deepStrictEqual(
      sections.map((n) => `${n.label} ${n.description}`),
      ["Section 1 y 0., chord 1.0", "Section 2 y 5.0, chord 0.6"],
    );
    assert.deepStrictEqual(
      tree.getChildren(top[3]).map((n: Node) => n.label),
      ["flap", "aileron", "elevator", "rudder"],
    );
    assert.strictEqual(tree.view?.badge, undefined);

    // Clicking Section 2 runs its command, which moves the cursor to its line.
    const item = tree.getTreeItem(sections[1]);
    assert.ok(item.command);
    await vscode.commands.executeCommand(item.command.command, ...(item.command.arguments ?? []));
    assert.strictEqual(vscode.window.activeTextEditor?.document.uri.toString(), uri.toString());
    assert.strictEqual(vscode.window.activeTextEditor?.selection.active.line, 40);
    assert.strictEqual(vscode.window.activeTextEditor?.selection.active.character, 0);

    // Breaking a number line gives an error on the configuration node, a
    // badge of 1, and an error diagnostic at that line.
    const line = editor.document.lineAt(4); // "0       0       0.0" (iYsym iZsym Zsym)
    assert.strictEqual(line.text.trim(), "0       0       0.0");
    await editor.edit((e) => e.replace(new vscode.Range(4, 0, 4, 1), "x"));
    const config = await until("the error", () =>
      tree.current?.status === "error" ? tree.getChildren()[0] : undefined,
    );
    assert.strictEqual(config.icon, "error");
    assert.strictEqual(config.description, "error, line 5");
    assert.strictEqual((tree.view as vscode.TreeView<Node> | undefined)?.badge?.value, 1);
    // The items stay while the file has an error.
    assert.deepStrictEqual(
      tree.getChildren(tree.getChildren()[1]).map((n) => n.label),
      ["Wing", "H-stab", "V-stab"],
    );
    const diags = await until("the diagnostic", () => {
      const d = vscode.languages.getDiagnostics(uri);
      return d.length > 0 ? d : undefined;
    });
    assert.strictEqual(diags.length, 1);
    assert.strictEqual(diags[0].severity, vscode.DiagnosticSeverity.Error);
    assert.strictEqual(diags[0].range.start.line, 4);
    assert.strictEqual(diags[0].source, "ravl");
  });
});
