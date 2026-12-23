// T135: the RAVL commands in the manifest (palette, editor title bar, tree
// context menus, codicons) and their fixed texts.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import {
  COMMANDS,
  MESSAGES,
  QUANTITY_NOTES,
  SETTINGS_QUERY,
  columnItems,
  pickedColumns,
  quoted,
  rerunNote,
  stopNote,
  runAllSummary,
  stlCommand,
  sweepCommand,
  checkSweepCommand,
} from "../commands/messages";
import { ALL_CASES_QUANTITIES } from "../settings";

const PKG = JSON.parse(fs.readFileSync(path.resolve(__dirname, "..", "..", "package.json"), "utf8"));

test("the commands, their titles and codicons, exact", () => {
  assert.deepStrictEqual(PKG.contributes.commands, [
    { command: "ravl.showVersion", title: "RAVL: Show Version" },
    { command: "ravl.showGeometry", title: "RAVL: Show 3D Geometry", icon: "$(globe)" },
    { command: "ravl.openSweepEditor", title: "RAVL: Open Sweep Editor", icon: "$(list-tree)" },
    // T1762: a starter sweep file beside the .avl file.
    { command: "ravl.newSweepFile", title: "RAVL: New Sweep File", icon: "$(new-file)" },
    { command: "ravl.runCase", title: "RAVL: Run Case", icon: "$(play)" },
    { command: "ravl.trim", title: "RAVL: Trim", icon: "$(target)" },
    { command: "ravl.trimToCl", title: "RAVL: Trim to This CL...", icon: "$(target)" },
    { command: "ravl.showModes", title: "RAVL: Show Modes", icon: "$(pulse)" },
    { command: "ravl.runAllCases", title: "RAVL: Run All Cases", icon: "$(run-all)" },
    { command: "ravl.runFailedCases", title: "RAVL: Run Failed Cases", icon: "$(debug-rerun)" },
    // T1814: stops a running Run All Cases (the status bar item while cases run).
    { command: "ravl.cancelRuns", title: "RAVL: Stop Running Cases", icon: "$(debug-stop)" },
    { command: "ravl.compareCase", title: "RAVL: Compare with Case...", icon: "$(diff)" },
    { command: "ravl.allCasesColumns", title: "RAVL: All Cases Columns...", icon: "$(list-selection)" },
    { command: "ravl.runSweep", title: "RAVL: Run Sweep", icon: "$(run-all)" },
    // T2226: `ravl check FILE.toml` in a terminal.
    { command: "ravl.checkSweep", title: "RAVL: Check Sweep File", icon: "$(checklist)" },
    // T1805: the failed points of a sweep's CSV as [[parameter]] tables.
    { command: "ravl.copyFailedParameters", title: "RAVL: Copy Failed Points as Parameters", icon: "$(clippy)" },
    // T1808: the sweep editor's Rerun failed, from the tree or the palette.
    { command: "ravl.rerunFailedSweep", title: "RAVL: Rerun Failed Sweep Points", icon: "$(debug-rerun)" },
    { command: "ravl.exportStl", title: "RAVL: Export STL", icon: "$(export)" },
    { command: "ravl.openSettings", title: "RAVL: Open Settings", icon: "$(gear)" },
  ]);
  assert.deepStrictEqual(Object.values(COMMANDS), [
    "ravl.runCase",
    "ravl.trim",
    "ravl.trimToCl",
    "ravl.showModes",
    "ravl.runAllCases",
    "ravl.runFailedCases",
    "ravl.cancelRuns",
    "ravl.compareCase",
    "ravl.allCasesColumns",
    "ravl.runSweep",
    "ravl.checkSweep",
    "ravl.exportStl",
    "ravl.openSettings",
  ]);
  // T1625: the Settings editor's search for RAVL's own settings.
  assert.strictEqual(SETTINGS_QUERY, "@ext:ravl.ravl");
  assert.strictEqual(`@ext:${PKG.publisher}.${PKG.name}`, SETTINGS_QUERY);
});

test("menus and when clauses, exact", () => {
  const m = PKG.contributes.menus;
  assert.deepStrictEqual(m["editor/title"], [
    { command: "ravl.runCase", when: "resourceLangId == avl || resourceLangId == avl-run", group: "navigation" },
    { command: "ravl.showGeometry", when: "resourceLangId == avl", group: "navigation" },
    { command: "ravl.openSweepEditor", when: "resourceLangId == ravl-sweep", group: "navigation" },
    { command: "ravl.runSweep", when: "resourceLangId == ravl-sweep", group: "navigation" },
    { command: "ravl.exportStl", when: "resourceLangId == avl", group: "1_ravl" },
    { command: "ravl.trim", when: "resourceLangId == avl || resourceLangId == avl-run", group: "1_ravl" },
    { command: "ravl.showModes", when: "resourceLangId == avl || resourceLangId == avl-run", group: "1_ravl" },
    { command: "ravl.newSweepFile", when: "resourceLangId == avl", group: "1_ravl" },
    { command: "ravl.checkSweep", when: "resourceLangId == ravl-sweep", group: "1_ravl" },
  ]);
  const runCase = "view == ravl.model && viewItem == runCase";
  const config = "view == ravl.model && viewItem == configuration";
  assert.deepStrictEqual(m["view/item/context"], [
    { command: "ravl.runCase", when: runCase, group: "inline" },
    { command: "ravl.runCase", when: runCase, group: "1_run@1" },
    { command: "ravl.trim", when: runCase, group: "1_run@2" },
    { command: "ravl.trimToCl", when: runCase, group: "1_run@3" },
    { command: "ravl.showModes", when: runCase, group: "1_run@4" },
    // T1721: the Run cases node runs them all.
    { command: "ravl.runAllCases", when: "view == ravl.model && viewItem == runCases", group: "inline" },
    { command: "ravl.runAllCases", when: "view == ravl.model && viewItem == runCases", group: "1_run@1" },
    { command: "ravl.runFailedCases", when: "view == ravl.model && viewItem == runCases", group: "1_run@2" },
    // T1764: a Sweeps item runs its sweep file.
    { command: "ravl.runSweep", when: "view == ravl.model && viewItem =~ /^sweepFile/", group: "inline" },
    { command: "ravl.runSweep", when: "view == ravl.model && viewItem =~ /^sweepFile/", group: "1_run@1" },
    {
      command: "ravl.copyFailedParameters",
      when: "view == ravl.model && viewItem =~ /^sweepFile/",
      group: "1_run@2",
    },
    // T1807: inline beside Run when the sweep's CSV has failed rows.
    {
      command: "ravl.copyFailedParameters",
      when: "view == ravl.model && viewItem == sweepFileFailed",
      group: "inline",
    },
    { command: "ravl.rerunFailedSweep", when: "view == ravl.model && viewItem == sweepFileFailed", group: "1_run@3" },
    { command: "ravl.checkSweep", when: "view == ravl.model && viewItem =~ /^sweepFile/", group: "1_run@4" },
    { command: "ravl.exportStl", when: config, group: "1_export" },
    { command: "ravl.showGeometry", when: config, group: "1_export" },
  ]);
  const avl = "editorLangId == avl || view == ravl.model";
  // T2554: the run-case commands also from the .run file itself.
  const run = "editorLangId == avl || editorLangId == avl-run || view == ravl.model";
  assert.deepStrictEqual(m.commandPalette, [
    { command: "ravl.newSweepFile", when: "editorLangId == avl" },
    {
      command: "ravl.showGeometry",
      when: "editorLangId == avl || view == ravl.model || activeWebviewPanelId == ravl.geometry",
    },
    { command: "ravl.openSweepEditor", when: "editorLangId == ravl-sweep" },
    { command: "ravl.runCase", when: run },
    { command: "ravl.trim", when: run },
    // T1679: a run case's own CL needs the case: the tree's menu only.
    { command: "ravl.trimToCl", when: "false" },
    { command: "ravl.showModes", when: run },
    { command: "ravl.runAllCases", when: run },
    { command: "ravl.runFailedCases", when: run },
    { command: "ravl.cancelRuns", when: "ravl.runningCases" },
    { command: "ravl.compareCase", when: "activeWebviewPanelId == ravl.results" },
    { command: "ravl.allCasesColumns", when: "activeWebviewPanelId == ravl.results" },
    { command: "ravl.runSweep", when: "editorLangId == ravl-sweep" },
    { command: "ravl.checkSweep", when: "editorLangId == ravl-sweep" },
    { command: "ravl.copyFailedParameters", when: "editorLangId == ravl-sweep" },
    { command: "ravl.rerunFailedSweep", when: "editorLangId == ravl-sweep" },
    { command: "ravl.exportStl", when: avl },
  ]);
});

test("terminal command lines and messages, exact", () => {
  assert.strictEqual(stlCommand("/r/b737.avl"), 'ravl stl "/r/b737.avl" -o "/r/b737.stl"');
  assert.strictEqual(
    stlCommand("C:\\dev\\My Planes\\w.AVL"),
    'ravl stl "C:\\\\dev\\\\My Planes\\\\w.AVL" -o "C:\\\\dev\\\\My Planes\\\\w.stl"',
  );
  assert.strictEqual(sweepCommand("/r/fin.sweep.toml"), 'ravl sweep "/r/fin.sweep.toml"');
  // T2226: the check's line, quoted the same way.
  assert.strictEqual(checkSweepCommand("/r/fin.sweep.toml"), 'ravl check "/r/fin.sweep.toml"');
  assert.strictEqual(checkSweepCommand("C:\\My Planes\\f.toml"), 'ravl check "C:\\\\My Planes\\\\f.toml"');
  assert.strictEqual(quoted('a "b"'), '"a \\"b\\""');
  assert.strictEqual(MESSAGES.noCases, "RAVL: this file has no run cases.");
  assert.strictEqual(MESSAGES.busy, "RAVL: cases are running already; stop them first (RAVL: Stop Running Cases).");
});

// T1721: what Run All Cases says when done.
test("Run All Cases' summary, exact", () => {
  assert.strictEqual(runAllSummary([true, true, true, true, true], [1, 2, 3, 4, 5]), "RAVL: 5 cases run.");
  assert.strictEqual(
    runAllSummary([true, true, false, true, true], [1, 2, 3, 4, 5]),
    "RAVL: 5 cases run, 1 failed (case 3).",
  );
  assert.strictEqual(runAllSummary([false, true, false], [2, 4, 7]), "RAVL: 3 cases run, 2 failed (cases 2, 7).");
  assert.strictEqual(runAllSummary([true], [1]), "RAVL: 1 case run.");
  assert.strictEqual(runAllSummary([true, true], [1, 2, 3], true), "RAVL: 2 cases run, then cancelled.");
  assert.strictEqual(runAllSummary([], [1, 2], true), "RAVL: 0 cases run, then cancelled.");
});

test("T1733: the All cases Columns... items and the columns picked, exact", () => {
  const all = ["alpha", "CL", "CD", "Xnp", "spiral"];
  assert.deepStrictEqual(columnItems(all, ["CL", "alpha"]), [
    { label: "alpha", description: "angle of attack (deg)", picked: true },
    { label: "CL", description: "lift coefficient", picked: true },
    { label: "CD", description: "drag coefficient", picked: false },
    { label: "Xnp", description: "neutral point x", picked: false },
    { label: "spiral", description: "spiral stability, Clb Cnr / Clr Cnb", picked: false },
  ]);
  // Kept columns keep the setting's order; new ones follow in the list's order.
  assert.deepStrictEqual(pickedColumns(all, ["CL", "alpha"], ["spiral", "alpha", "Xnp", "CL"]), [
    "CL",
    "alpha",
    "Xnp",
    "spiral",
  ]);
  assert.deepStrictEqual(pickedColumns(all, ["CL", "alpha"], ["alpha"]), ["alpha"]);
  assert.deepStrictEqual(pickedColumns(all, [], ["CD", "alpha"]), ["alpha", "CD"]);
  assert.deepStrictEqual(pickedColumns(all, ["CL"], []), []);
  // Every quantity the setting offers has a note.
  assert.deepStrictEqual(
    ALL_CASES_QUANTITIES.filter((q) => !(q in QUANTITY_NOTES)),
    [],
  );
  assert.deepStrictEqual(Object.keys(QUANTITY_NOTES), [...ALL_CASES_QUANTITIES]);
});

test("T1812: how many rerun failed cases solved", () => {
  assert.strictEqual(rerunNote([true, false, true]), "2 of 3 failed cases solved");
  assert.strictEqual(rerunNote([false]), "0 of 1 failed case solved");
  assert.strictEqual(rerunNote([]), "");
});

test("T1823: Stop Running Cases counts the queued runs that still follow", () => {
  assert.strictEqual(stopNote(0), undefined);
  assert.strictEqual(stopNote(1), "RAVL: Run All Cases stops after the case that runs; 1 queued run still follows.");
  assert.strictEqual(stopNote(3), "RAVL: Run All Cases stops after the case that runs; 3 queued runs still follow.");
});
