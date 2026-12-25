// Starting the VOLAR language server, volar-lsp (T506).
//
// The server is found, in order: the `volar.serverPath` setting; a copy
// bundled in the extension's `server/` folder (T510); the debug build in the
// repository (`target/debug/volar-lsp`), for running the extension from source.
// In an untrusted folder only the user's own `volar.serverPath` counts (T519).

import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";
import { LanguageClient, LanguageClientOptions, ServerOptions } from "vscode-languageclient/node";
import { serverEnv, serverPathSetting } from "./trust";
import { WATCHED_FILES } from "./watched";

/** The server's file name on this system. */
export const EXE = process.platform === "win32" ? "volar-lsp.exe" : "volar-lsp";

/** Where the server binary is, or `undefined` if none is found. */
export function findServer(extensionPath: string): string | undefined {
  const configured = serverPathSetting(
    vscode.workspace.getConfiguration("volar").inspect<string>("serverPath"),
    vscode.workspace.isTrusted,
  );
  if (configured !== "") {
    return configured;
  }
  const candidates = [
    path.join(extensionPath, "server", EXE),
    path.join(extensionPath, "..", "..", "target", "debug", EXE),
  ];
  return candidates.find((p) => fs.existsSync(p));
}

/** A started client and the server it runs. */
export interface Started {
  readonly client: LanguageClient;
  readonly serverPath: string;
}

/** Start the language client for AVL files; `undefined` if no server is found. */
export async function startClient(context: vscode.ExtensionContext): Promise<Started | undefined> {
  const command = findServer(context.extensionPath);
  if (command === undefined) {
    void vscode.window.showWarningMessage(
      "VOLAR: the volar-lsp server was not found, so error checks and the model tree are off. " +
        "Set 'volar.serverPath' or build it with 'cargo build -p volar-lsp'.",
    );
    return undefined;
  }
  // T1633: `volar.cliPath` names the `volar` program the server runs.
  const env = serverEnv(
    serverPathSetting(
      vscode.workspace.getConfiguration("volar").inspect<string>("cliPath"),
      vscode.workspace.isTrusted,
    ),
    process.env,
  );
  const options = env === undefined ? undefined : { env };
  const serverOptions: ServerOptions = { run: { command, options }, debug: { command, options } };
  // T2384: model, mass and run files changed on disk reach the server.
  const watcher = vscode.workspace.createFileSystemWatcher(WATCHED_FILES);
  context.subscriptions.push(watcher);
  const clientOptions: LanguageClientOptions = {
    // T2507: the server gives some hints only by a setting, and hears of its changes.
    synchronize: { fileEvents: watcher, configurationSection: "volar" },
    documentSelector: [
      { scheme: "file", language: "avl" },
      { scheme: "untitled", language: "avl" },
      { scheme: "file", language: "avl-mass" },
      { scheme: "untitled", language: "avl-mass" },
      { scheme: "file", language: "volar-sweep" },
      { scheme: "untitled", language: "volar-sweep" },
      // T1619: open .run editors, so the run cases follow unsaved edits.
      { scheme: "file", language: "avl-run" },
      // T3066: a side file is read with the model beside it, so only a saved one.
      { scheme: "file", language: "avl-polars" },
    ],
  };
  const client = new LanguageClient("volar", "VOLAR", serverOptions, clientOptions);
  await client.start();
  return { client, serverPath: command };
}
