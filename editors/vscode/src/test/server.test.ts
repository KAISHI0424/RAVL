// T510: the extension runs the server bundled in its server/ folder when
// there is one (CI bundles it and sets RAVL_EXPECT_BUNDLED=1).

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";
import type { RavlApi } from "../extension";
import { EXE, findServer } from "../server";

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
    assert.strictEqual(api.serverPath, bundled);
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
