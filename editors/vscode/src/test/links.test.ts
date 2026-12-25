// T509: AFILE/BFILE links and SURFACE/BODY/SECTION folding from volar-lsp
// in a real VS Code.

import * as assert from "assert";
import * as path from "path";
import * as vscode from "vscode";
import type { VolarApi } from "../extension";

async function retry<T>(get: () => Thenable<T[] | undefined>): Promise<T[]> {
  const end = Date.now() + 20000;
  for (;;) {
    const v = (await get()) ?? [];
    if (v.length > 0 || Date.now() > end) {
      return v;
    }
    await new Promise((r) => setTimeout(r, 100));
  }
}

suite("links and folding", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.closeActiveEditor");
  });

  test("vanilla.avl: sd7037.dat links and the wing folds", async () => {
    const ext = vscode.extensions.getExtension<VolarApi>("volar.volar");
    assert.ok(ext);
    const { client } = await ext.activate();
    assert.ok(client, "volar-lsp was not started (build it with cargo build -p volar-lsp)");
    const folder = vscode.workspace.workspaceFolders?.[0];
    assert.ok(folder);
    const uri = vscode.Uri.file(path.join(folder.uri.fsPath, "vanilla.avl"));
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));

    const links = await retry(() =>
      vscode.commands.executeCommand<vscode.DocumentLink[]>("vscode.executeLinkProvider", uri),
    );
    const got = links.map((l) => `${l.range.start.line}:${l.range.start.character}-${l.range.end.character}`);
    assert.deepStrictEqual(got, ["28:0-10", "45:0-10"]);
    const target = links[0].target;
    assert.ok(target);
    assert.strictEqual(
      target.fsPath.toLowerCase(),
      path.join(folder.uri.fsPath, "sd7037.dat").toLowerCase(),
    );

    const folds = await retry(() =>
      vscode.commands.executeCommand<vscode.FoldingRange[]>("vscode.executeFoldingRangeProvider", uri),
    );
    const spans = folds.map((f) => `${f.start}-${f.end}`);
    for (const want of ["12-55", "23-38", "40-55"]) {
      assert.ok(spans.includes(want), `${want} not in ${spans.join(" ")}`);
    }
  });

  // T3067: the polar files that a section polars file names.
  test("stall.polars: stall.csv links, and its hover lists the polar", async () => {
    await vscode.extensions.getExtension<VolarApi>("volar.volar")?.activate();
    const uri = vscode.Uri.file(path.resolve(__dirname, "../../../../tests/data/polars/stall.polars"));
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
    const links = await retry(() =>
      vscode.commands.executeCommand<vscode.DocumentLink[]>("vscode.executeLinkProvider", uri),
    );
    const got = links.map(
      (l) => `${l.range.start.line}:${l.range.start.character} ${path.basename(l.target?.fsPath ?? "")}`,
    );
    assert.deepStrictEqual(got, ["1:9 stall.csv", "2:9 stall.csv", "3:11 stall.csv", "4:11 stall.csv"]);
    const hovers = await retry(() =>
      vscode.commands.executeCommand<vscode.Hover[]>("vscode.executeHoverProvider", uri, new vscode.Position(3, 12)),
    );
    const words = hovers.flatMap((h) => h.contents.map((c) => (c as vscode.MarkdownString).value));
    assert.strictEqual(words.length, 1);
    assert.match(words[0], /^\*\*stall\.csv\*\* - 1 polar\n\n- Re \S+, Mach \S+: alpha \S+ to \S+ deg, cl \S+ to \S+$/);
  });
});
