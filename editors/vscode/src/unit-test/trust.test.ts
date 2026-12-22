// T519: Restricted Mode support and where the 3D view command shows up.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import { serverEnv, serverPathSetting } from "../trust";

const PKG = JSON.parse(fs.readFileSync(path.resolve(__dirname, "..", "..", "package.json"), "utf8"));

test("the extension runs in Restricted Mode with the server path restricted", () => {
  const u = PKG.capabilities.untrustedWorkspaces;
  assert.strictEqual(u.supported, "limited");
  assert.match(u.description, /ravl\.serverPath/);
  assert.match(u.description, /ravl\.cliPath/);
  // Every setting is restricted unless it is known to be safe in an
  // untrusted folder; ravl.serverPath names a program to run. T121's
  // ravl.autoRun only re-runs a case the user ran (the `ravl` program
  // comes from RAVL_CLI, beside ravl-lsp or PATH, never from the folder);
  // T131's other settings only choose a case, colours and number format
  // (T1665: and how changes are written).
  const settings = Object.keys(PKG.contributes.configuration.properties).sort();
  const SAFE: string[] = [
    "ravl.autoRun",
    "ravl.allCasesColumns",
    "ravl.defaultRunCase",
    "ravl.colourMap",
    "ravl.numberFormat",
    "ravl.differences",
    // T1907: a category and class for the modes' levels.
    "ravl.levels",
    // T1890: a column of the modes table.
    "ravl.conditionNumbers",
  ];
  assert.deepStrictEqual(
    [...u.restrictedConfigurations].sort(),
    settings.filter((s) => !SAFE.includes(s)),
  );
  // T1633: ravl.cliPath names a program to run too.
  assert.deepStrictEqual(u.restrictedConfigurations, ["ravl.serverPath", "ravl.cliPath"]);
});

test("activation needs no trust-only event", () => {
  assert.deepStrictEqual(PKG.activationEvents, [
    "onLanguage:avl",
    "onLanguage:avl-mass",
    "onLanguage:avl-run",
    "onLanguage:ravl-sweep",
    // T131: the results and 3D panels come back after a reload.
    "onWebviewPanel:ravl.results",
    "onWebviewPanel:ravl.geometry",
  ]);
});

test("the 3D view command is on the .avl editor title bar, the tree title bar and the palette", () => {
  const menus = PKG.contributes.menus;
  const has = (menu: string, entry: object) =>
    assert.ok(
      (menus[menu] as object[]).some((e) => JSON.stringify(e) === JSON.stringify(entry)),
      `${menu}: ${JSON.stringify(entry)}`,
    );
  has("editor/title", { command: "ravl.showGeometry", when: "resourceLangId == avl", group: "navigation" });
  has("editor/title", { command: "ravl.openSweepEditor", when: "resourceLangId == ravl-sweep", group: "navigation" });
  assert.deepStrictEqual(menus["view/title"], [
    { command: "ravl.showGeometry", when: "view == ravl.model", group: "navigation" },
    { command: "ravl.openSettings", when: "view == ravl.model", group: "navigation" },
  ]);
  has("commandPalette", {
    command: "ravl.showGeometry",
    when: "editorLangId == avl || view == ravl.model || activeWebviewPanelId == ravl.geometry",
  });
  has("commandPalette", { command: "ravl.openSweepEditor", when: "editorLangId == ravl-sweep" });
  // The whole menus are checked in commands.test.ts (T135).
  const cmd = PKG.contributes.commands.find((c: { command: string }) => c.command === "ravl.showGeometry");
  assert.deepStrictEqual(cmd, { command: "ravl.showGeometry", title: "RAVL: Show 3D Geometry", icon: "$(globe)" });
});

test("trusted folders use the most specific ravl.serverPath", () => {
  assert.strictEqual(serverPathSetting(undefined, true), "");
  assert.strictEqual(serverPathSetting({}, true), "");
  assert.strictEqual(serverPathSetting({ globalValue: " /u/ravl-lsp " }, true), "/u/ravl-lsp");
  assert.strictEqual(serverPathSetting({ globalValue: "/u", workspaceValue: "/w" }, true), "/w");
  assert.strictEqual(
    serverPathSetting({ globalValue: "/u", workspaceValue: "/w", workspaceFolderValue: "/f" }, true),
    "/f",
  );
  // An empty folder value still wins over the user's, as VS Code's get() does.
  assert.strictEqual(serverPathSetting({ globalValue: "/u", workspaceValue: "" }, true), "");
});

test("untrusted folders use only the user's own ravl.serverPath", () => {
  assert.strictEqual(serverPathSetting(undefined, false), "");
  assert.strictEqual(serverPathSetting({ workspaceValue: "./evil" }, false), "");
  assert.strictEqual(serverPathSetting({ workspaceFolderValue: "./evil" }, false), "");
  assert.strictEqual(
    serverPathSetting({ globalValue: "/u/ravl-lsp", workspaceValue: "./evil", workspaceFolderValue: "./evil" }, false),
    "/u/ravl-lsp",
  );
  assert.strictEqual(serverPathSetting({ globalValue: "  " }, false), "");
});

// T1633: ravl.cliPath reaches the server as RAVL_CLI; an untrusted folder's
// own value is ignored (the same pick as ravl.serverPath).
test("the server's environment for ravl.cliPath", () => {
  const base = { PATH: "/usr/bin", HOME: "/h" };
  assert.strictEqual(serverEnv("", base), undefined);
  assert.deepStrictEqual(serverEnv("/u/ravl", base), { PATH: "/usr/bin", HOME: "/h", RAVL_CLI: "/u/ravl" });
  assert.deepStrictEqual(serverEnv("C:\\dev\\RAVL\\ravl.exe", { RAVL_CLI: "/old" }), {
    RAVL_CLI: "C:\\dev\\RAVL\\ravl.exe",
  });
  assert.deepStrictEqual(base, { PATH: "/usr/bin", HOME: "/h" }, "base unchanged");
  const untrusted = serverPathSetting({ globalValue: "/u/ravl", workspaceValue: "./evil" }, false);
  assert.deepStrictEqual(serverEnv(untrusted, base), { ...base, RAVL_CLI: "/u/ravl" });
  assert.strictEqual(serverEnv(serverPathSetting({ workspaceValue: "./evil" }, false), base), undefined);
});
