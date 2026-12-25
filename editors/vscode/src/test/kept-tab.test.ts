// T2911: a panel's tab that a restart left behind another one comes back with
// the command that shows the panel, instead of a second tab beside it. A test
// can't restart VS Code: it opens a tab of the panel's view type itself and
// gives it to the extension once it shows, as VS Code does.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";
import type { RunAnswer, RunShown } from "../commands/report";
import type { VolarApi } from "../extension";
import { ResultsPanel, type ResultsReport } from "../panels/results";

async function until(what: string, ok: () => boolean): Promise<void> {
  for (const start = Date.now(); !ok(); ) {
    assert.ok(Date.now() - start < 30000, `timed out waiting until ${what}`);
    await new Promise((r) => setTimeout(r, 50));
  }
}

suite("Tabs kept over a restart", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  });

  const tabsOf = (viewType: string) =>
    vscode.window.tabGroups.all
      .flatMap((g) => g.tabs)
      .filter((t) => t.input instanceof vscode.TabInputWebview && t.input.viewType.endsWith(`-${viewType}`));

  /** The API, and bd.avl in the first editor with a tab of `viewType` behind bd.mass beside it. */
  async function kept(viewType: string) {
    const folder = vscode.workspace.workspaceFolders?.[0];
    assert.ok(folder);
    const file = (name: string) => vscode.Uri.file(path.join(folder.uri.fsPath, name));
    const uri = file("bd.avl");
    const api = await vscode.extensions.getExtension<VolarApi>("volar.volar")?.activate();
    assert.ok(api);
    await vscode.window.showTextDocument(uri, { viewColumn: vscode.ViewColumn.One, preview: false });
    const old = vscode.window.createWebviewPanel(viewType, "kept", { viewColumn: 2, preserveFocus: true });
    await until("the tab shows", () => old.visible);
    await vscode.window.showTextDocument(file("bd.mass"), {
      viewColumn: vscode.ViewColumn.Two,
      preserveFocus: true,
      preview: false,
    });
    await until("the tab is behind", () => !old.visible && tabsOf(viewType).length === 1);
    assert.strictEqual(vscode.window.activeTextEditor?.document.uri.toString(), uri.toString());
    return { api, uri, old };
  }

  /** One tab of `viewType`, in the second group, with the focus still in bd.avl. */
  function one(viewType: string, uri: vscode.Uri) {
    const tabs = tabsOf(viewType);
    assert.deepStrictEqual(
      tabs.map((t) => [t.group.viewColumn, t.isActive]),
      [[2, true]],
    );
    assert.strictEqual(vscode.window.tabGroups.all.length, 2);
    assert.strictEqual(vscode.window.activeTextEditor?.document.uri.toString(), uri.toString());
  }

  test("the root locus, the Trefftz plane and the 3D view", async () => {
    for (const [viewType, name, command] of [
      ["volar.roots", "roots", "volar.showRootLocus"],
      ["volar.trefftz", "trefftz", "volar.showTrefftz"],
      ["volar.geometry", "geometry", "volar.showGeometry"],
    ] as const) {
      const { api, uri, old } = await kept(viewType);
      const panel = api[name];
      assert.ok(panel && !panel.visible, name);
      let given = false;
      old.onDidChangeViewState(() => {
        if (old.visible && !given) {
          given = true;
          void panel.restore(old);
        }
      });
      await vscode.commands.executeCommand(command, uri, 1);
      await until(`${name} is back`, () => panel.visible && old.title.includes("bd.avl"));
      assert.ok(given);
      one(viewType, uri);
      await vscode.commands.executeCommand("workbench.action.closeAllEditors");
      await until(`${name} is closed`, () => !panel.visible);
    }
  });

  test("the results panel, for two runs at once", async () => {
    const { api, uri, old } = await kept("volar.results");
    const { results } = api;
    assert.ok(results);
    let given = false;
    old.onDidChangeViewState(() => {
      if (old.visible && !given) {
        given = true;
        results.restore(old);
      }
    });
    const drawn: string[] = [];
    const reports = results.onDidReport((r) => r.type === "drawn" && drawn.push(r.heading));
    await Promise.all([1, 2].map((n) => vscode.commands.executeCommand("volar.runCase", uri, n)));
    await until("the tables are drawn", () => drawn.length > 0);
    reports.dispose();
    assert.ok(given);
    one("volar.results", uri);
  });

  test("T2919: a restored results page's run is made again, and compared as before", async () => {
    const { extensionUri } = vscode.extensions.getExtension<VolarApi>("volar.volar") ?? {};
    assert.ok(extensionUri);
    const uri = "file:///nowhere/bd.avl";
    const runs = path.resolve(__dirname, ...Array<string>(4).fill(".."), "crates", "volar-lsp", "tests", "run");
    const answer = (name: string) => JSON.parse(fs.readFileSync(path.join(runs, name), "utf8")) as RunAnswer;
    const run = { uri, case: 1, answer: answer("bd.json"), shear: true };
    type Drawn = Extract<ResultsReport, { type: "drawn" }>;
    const drawnBy = (p: ResultsPanel, ok: (r: Drawn) => boolean) => {
      let report: Drawn | undefined;
      const d = p.onDidReport((r) => {
        if (r.type === "drawn" && ok(r)) {
          report = r;
        }
      });
      return async () => {
        await until("the tables are drawn", () => report !== undefined);
        d.dispose();
        return report as Drawn;
      };
    };
    const inside = (p: ResultsPanel) => p as unknown as { panel: vscode.WebviewPanel; shown: unknown };
    /** `p`'s page in the hands of a new session's panel object, and the run it says it shows. */
    const restarted = async (p: ResultsPanel) => {
      // The old session is over: it has nothing to post.
      inside(p).shown = undefined;
      const next = new ResultsPanel(extensionUri);
      let back: RunShown | undefined;
      next.onDidComeBack((w) => (back = w));
      const drawn = drawnBy(next, () => true);
      next.restore(inside(p).panel);
      const report = await drawn();
      await until("the page says what it shows", () => back !== undefined);
      return { next, report, back };
    };
    const first = new ResultsPanel(extensionUri);
    const compared = drawnBy(first, (r) => r.comparedWith === 2);
    first.show(run);
    assert.ok(first.compareWith(2, answer("bd-2.json")));
    const before = await compared();

    const { next, report, back } = await restarted(first);
    assert.deepStrictEqual(back, { uri, case: 1, options: { shear: true }, with: 2 });
    assert.deepStrictEqual([report.tables, report.differences], [before.tables, before.differences], "as it was");
    assert.strictEqual(await next.copy("Stability"), undefined, "no numbers to work on yet");
    // The run made again asks for the case it was compared with.
    const again = drawnBy(next, (r) => r.comparedWith === 2);
    const asked: number[] = [];
    next.onDidNeedComparison((c) => {
      asked.push(c.case);
      void next.compareWhen(c.case, Promise.resolve(answer("bd-2.json")));
    });
    next.show(run);
    const after = await again();
    assert.deepStrictEqual([asked, after.comparedText], [[2], before.comparedText]);
    assert.deepStrictEqual([after.tables, after.differences], [before.tables, before.differences]);
    assert.match((await next.copy("Stability")) ?? "", /^Stability/);

    // Clear ends the comparison for good.
    const plain = drawnBy(next, (r) => r.comparedWith === null);
    assert.ok(next.clearDifferences());
    await plain();
    const third = await restarted(next);
    assert.deepStrictEqual(third.back, { uri, case: 1, options: { shear: true } });
    third.next.onDidNeedComparison(() => assert.fail("nothing to compare with"));
    const alone = drawnBy(third.next, (r) => r.comparedWith === null);
    third.next.show(run);
    assert.strictEqual((await alone()).differences, 0);
    [first, next, third.next].forEach((p) => p.dispose());
  });

  test("a tab that never comes back is closed", async () => {
    const { api, uri, old } = await kept("volar.roots");
    let gone = false;
    old.onDidDispose(() => (gone = true));
    await vscode.commands.executeCommand("volar.showRootLocus", uri);
    await until("the root locus shows", () => api.roots?.visible === true);
    assert.ok(gone);
    await until("one tab is left", () => tabsOf("volar.roots").length === 1);
  });
});
