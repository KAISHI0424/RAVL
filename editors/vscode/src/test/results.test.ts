// T120: the results panel opens beside vanilla.avl when a run case runs
// from the tree, and draws the answer. CI's extension tests have only
// ravl-lsp (the `ravl` program comes with T1618), so the panel shows the
// server's "can't find the ravl program" message there; with `ravl` on
// PATH it draws vanilla's tables.

import * as assert from "assert";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import * as vscode from "vscode";
import type { RavlApi } from "../extension";
import type { RunEvent } from "../commands/report";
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
    const drawn = new Promise<Extract<ResultsReport, { type: "drawn" }>>((resolve) => {
      const d = results.onDidReport((r) => {
        if (r.type === "drawn") {
          d.dispose();
          resolve(r);
        }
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
      // 7, then the 5 surfaces' strip tables (T1626).
      assert.strictEqual(r.tables, 12);
      assert.strictEqual(shown.error, null);
    } else {
      assert.strictEqual(r.heading, "run case 1");
      assert.strictEqual(r.tables, 0);
      assert.ok(shown.error?.startsWith("can't find the ravl program"), String(shown.error));
    }
    // T1626: a strip node scrolls the panel to its row (only after a run
    // that gave the strips; another case or no strips: nothing).
    assert.strictEqual(results.revealStrip(2, 0, 3), false, "another case");
    if (results.last?.answer?.ok === true) {
      const scrolled = new Promise<ResultsReport>((resolve) => {
        const d = results.onDidReport((m) => {
          if (m.type === "scrolled") {
            d.dispose();
            resolve(m);
          }
        });
      });
      assert.strictEqual(results.revealStrip(1, 2, 3), true);
      assert.deepStrictEqual(await scrolled, { type: "scrolled", title: "Strips: H-stab", found: true, row: 3 });
    } else {
      assert.strictEqual(results.revealStrip(1, 0, 0), false, "no strips");
    }
  });
  test("saving the .avl file re-runs the shown case, unless ravl.autoRun is off", async () => {
    const folder = vscode.workspace.workspaceFolders?.[0];
    assert.ok(folder);
    // A copy, so the samples stay as they are.
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ravl-autorun-"));
    // vanilla has no .mass file.
    for (const ext of ["avl", "run"]) {
      fs.copyFileSync(path.join(folder.uri.fsPath, `vanilla.${ext}`), path.join(dir, `vanilla.${ext}`));
    }
    const uri = vscode.Uri.file(path.join(dir, "vanilla.avl"));
    const editor = await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
    const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
    assert.ok(ext);
    const a = await ext.activate();
    assert.ok(a.results && a.runner);
    const runner = a.runner;
    const runs: RunEvent[] = [];
    const sub = runner.onDidRun((e) => runs.push(e));
    const config = vscode.workspace.getConfiguration("ravl");
    try {
      await vscode.commands.executeCommand("ravl.runCase", uri, 2);
      assert.strictEqual(runs.length, 1);
      const cl = (e: RunEvent) =>
        (e.answer?.result as { cases?: { totals?: { CL?: number } }[] } | null)?.cases?.[0]?.totals?.CL;
      // A changed chord in the wing's first section, saved twice quickly: one re-run.
      const line = editor.document.lineAt(25);
      assert.match(line.text, /^0\.\s+0\.\s+0\.\s+1\.0/, line.text);
      await editor.edit((e) => e.replace(line.range, line.text.replace("1.0", "1.2")));
      await editor.document.save();
      await editor.edit((e) => e.replace(editor.document.lineAt(25).range, line.text.replace("1.0", "1.3")));
      await editor.document.save();
      const end = Date.now() + 10000;
      while (runs.length < 2 && Date.now() < end) {
        await new Promise((r) => setTimeout(r, 50));
      }
      await new Promise((r) => setTimeout(r, 600));
      assert.strictEqual(runs.length, 2, "one re-run after the saves");
      assert.strictEqual(runs[1].case, 2);
      assert.strictEqual(runs[1].uri, uri.toString());
      if (runs[0].answer?.ok === true) {
        assert.notStrictEqual(cl(runs[1]), undefined);
        // Case 2 trims CL, so the chord shows in alpha instead.
        const alpha = (e: RunEvent) =>
          (e.answer?.result as { cases?: { state?: { alpha?: number } }[] } | null)?.cases?.[0]?.state?.alpha;
        assert.notStrictEqual(alpha(runs[1]), alpha(runs[0]));
      }
      // Off: a save runs nothing.
      await config.update("autoRun", false, vscode.ConfigurationTarget.Global);
      await editor.edit((e) => e.replace(editor.document.lineAt(25).range, line.text));
      await editor.document.save();
      await new Promise((r) => setTimeout(r, 1000));
      assert.strictEqual(runs.length, 2, "no re-run with ravl.autoRun off");
    } finally {
      sub.dispose();
      await config.update("autoRun", undefined, vscode.ConfigurationTarget.Global);
    }
  });
});
