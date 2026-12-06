// T510: the extension runs the server bundled in its server/ folder when
// there is one (CI bundles it and sets RAVL_EXPECT_BUNDLED=1).

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";
import type { RavlApi } from "../extension";
import { EXE, findServer } from "../server";

/** Paths compare equal; on Windows the drive letter's case may differ
 *  (VS Code gives `d:` in one place and `D:` in another). */
function samePath(a: string | undefined, b: string): boolean {
  if (a === undefined) {
    return false;
  }
  return process.platform === "win32"
    ? path.resolve(a).toLowerCase() === path.resolve(b).toLowerCase()
    : path.resolve(a) === path.resolve(b);
}

suite("server", () => {
  test("the bundled server is found first and is the one running", async () => {
    const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
    assert.ok(ext);
    const api = await ext.activate();
    const bundled = path.join(ext.extensionPath, "server", EXE);
    if (process.env.RAVL_EXPECT_BUNDLED !== "1") {
      assert.ok(api.serverPath, "no server found (build it with cargo build -p ravl-lsp)");
      return;
    }
    assert.ok(fs.existsSync(bundled), `${bundled} missing`);
    assert.strictEqual(findServer(ext.extensionPath), bundled);
    assert.ok(samePath(api.serverPath, bundled), `${api.serverPath} is not ${bundled}`);
    assert.ok(api.client?.isRunning());
  });

  test("the ravl.serverPath setting wins over the bundled server", async () => {
    const config = vscode.workspace.getConfiguration("ravl");
    await config.update("serverPath", "/some/where/ravl-lsp", vscode.ConfigurationTarget.Global);
    try {
      const ext = vscode.extensions.getExtension<RavlApi>("ravl.ravl");
      assert.ok(ext);
      assert.strictEqual(findServer(ext.extensionPath), "/some/where/ravl-lsp");
    } finally {
      await config.update("serverPath", undefined, vscode.ConfigurationTarget.Global);
    }
  });
});
