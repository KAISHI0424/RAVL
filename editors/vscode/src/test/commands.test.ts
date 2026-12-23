// T135: every VOLAR command is registered and runs, or answers with its
// exact "not yet" message. T1629: Show Modes runs the case with its modes;
// T1630: Trim trims it to a CL target.

import * as assert from "assert";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import * as vscode from "vscode";
import { COMMANDS } from "../commands/messages";
import type { RunAnswer, RunEvent } from "../commands/report";
import type { VolarApi } from "../extension";

suite("commands", () => {
  teardown(async () => {
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  });

  test("all registered; Show Modes and Trim run; Export STL, Run Sweep and Check Sweep File start a terminal", async () => {
    const ext = vscode.extensions.getExtension<VolarApi>("volar.volar");
    assert.ok(ext);
    const a = await ext.activate();
    assert.ok(a.client, "the server is running");
    const all = await vscode.commands.getCommands(true);
    for (const c of Object.values(COMMANDS)) {
      assert.ok(all.includes(c), c);
    }
    // Show Modes answers as volar/run does (ok: false in CI, which has no
    // volar program), and the results panel shows the run.
    const vanilla = vscode.Uri.file(path.join(vscode.workspace.workspaceFolders?.[0]?.uri.fsPath ?? "", "vanilla.avl"));
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(vanilla));
    const ran: RunEvent[] = [];
    const sub = a.runner?.onDidRun((e) => ran.push(e));
    const modes = (await vscode.commands.executeCommand(COMMANDS.showModes, vanilla, 1)) as RunAnswer | null;
    sub?.dispose();
    assert.ok(modes !== null && modes !== undefined && modes.schema === 1, JSON.stringify(modes));
    assert.deepStrictEqual(
      ran.map((e) => [e.case, e.modes]),
      [[1, true]],
    );
    if (modes.ok) {
      assert.ok(modes.modes !== null && modes.modes !== undefined, "the modes JSON");
    }
    // T1630: Trim with a CL target (given, so no input box) answers as
    // volar/run does and fires one run that remembers the target.
    const sub2 = a.runner?.onDidRun((e) => ran.push(e));
    const trimmed = (await vscode.commands.executeCommand(COMMANDS.trim, vanilla, 1, 0.8)) as RunAnswer | null;
    sub2?.dispose();
    assert.ok(trimmed !== null && trimmed !== undefined && trimmed.schema === 1, JSON.stringify(trimmed));
    assert.deepStrictEqual(ran[1], { uri: vanilla.toString(), case: 1, answer: trimmed, trimCl: 0.8 });
    if (trimmed.ok) {
      const cl = (trimmed.result as { cases: { totals: { CL: number } }[] }).cases[0].totals.CL;
      assert.ok(Math.abs(cl - 0.8) < 1e-10, String(cl));
    }
    // T1648: Trim with run options (given, so no questions) keeps only the
    // targets set: an empty zero-moment list is no target.
    const sub3 = a.runner?.onDidRun((e) => ran.push(e));
    const level = (await vscode.commands.executeCommand(COMMANDS.trim, vanilla, 1, {
      trimVelocity: 30,
      zeroMoments: { cm: [], roll: ["aileron"] },
      modes: true,
    })) as RunAnswer | null;
    sub3?.dispose();
    assert.ok(level !== null && level !== undefined && level.schema === 1, JSON.stringify(level));
    // T1673: with modes, the trimmed case's modes come too.
    assert.deepStrictEqual(ran[2], {
      uri: vanilla.toString(),
      case: 1,
      answer: level,
      trimVelocity: 30,
      zeroMoments: { roll: ["aileron"] },
      modes: true,
    });
    if (level.ok) {
      assert.ok(level.modes !== null && level.modes !== undefined, "the trimmed modes JSON");
    }
    // T1679: Trim to This CL with a given CL runs the trim as Trim does.
    const sub4 = a.runner?.onDidRun((e) => ran.push(e));
    const atCl = (await vscode.commands.executeCommand(COMMANDS.trimToCl, vanilla, 1, 0.9)) as RunAnswer | null;
    sub4?.dispose();
    assert.ok(atCl !== null && atCl !== undefined && atCl.schema === 1, JSON.stringify(atCl));
    assert.deepStrictEqual(ran[3], { uri: vanilla.toString(), case: 1, answer: atCl, trimCl: 0.9 });
    // T1625: Open Settings searches VS Code's settings for VOLAR's own.
    assert.strictEqual(await vscode.commands.executeCommand(COMMANDS.openSettings), "@ext:volar.volar");
    await vscode.commands.executeCommand("workbench.action.closeActiveEditor");
    // Copies, so nothing is written next to the samples.
    const folder = vscode.workspace.workspaceFolders?.[0];
    assert.ok(folder);
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "volar-commands-"));
    fs.copyFileSync(path.join(folder.uri.fsPath, "vanilla.avl"), path.join(dir, "vanilla.avl"));
    fs.writeFileSync(path.join(dir, "v.sweep.toml"), 'schema = 1\nmodel = "vanilla.avl"\n');
    const trusted = vscode.workspace.isTrusted;
    const before = vscode.window.terminals.length;
    assert.strictEqual(
      await vscode.commands.executeCommand(COMMANDS.exportStl, vscode.Uri.file(path.join(dir, "vanilla.avl"))),
      trusted,
    );
    assert.strictEqual(
      await vscode.commands.executeCommand(COMMANDS.runSweep, vscode.Uri.file(path.join(dir, "v.sweep.toml"))),
      trusted,
    );
    // T2227: Check Sweep File starts its own terminal.
    assert.strictEqual(
      await vscode.commands.executeCommand(COMMANDS.checkSweep, vscode.Uri.file(path.join(dir, "v.sweep.toml"))),
      trusted,
    );
    if (trusted) {
      const names = vscode.window.terminals.slice(before).map((t) => t.name);
      assert.deepStrictEqual(names, ["VOLAR STL", "VOLAR sweep", "VOLAR check"]);
    }
    // Without a sweep file (no argument, no sweep editor) it warns and starts nothing.
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    const count = vscode.window.terminals.length;
    assert.strictEqual(await vscode.commands.executeCommand(COMMANDS.checkSweep), false);
    assert.strictEqual(vscode.window.terminals.length, count);
    vscode.window.terminals.slice(before).forEach((t) => t.dispose());
    // Run Case with a case number runs it (the results panel shows it).
    const uri = vscode.Uri.file(path.join(folder.uri.fsPath, "vanilla.avl"));
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
    const answer = await vscode.commands.executeCommand<{ schema: number } | null>(COMMANDS.runCase, uri, 3);
    assert.strictEqual(answer?.schema, 1);
    assert.strictEqual(a.results?.last?.case, 3);
  });
});
