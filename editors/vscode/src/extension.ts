// RAVL extension entry point (T500, T506).
//
// Every feature registers itself here: commands live in `src/commands/`,
// tree nodes in `src/tree/`, side panels in `src/panels/` (the 3D view, T513) (see the design plan,
// https://claude.ai/artifact/2zVZaKdha9JCV3MmJ29Gs2).

import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";
import { startClient } from "./server";
import { GeometryPanel, SHOW_GEOMETRY_COMMAND } from "./panels/geometry";
import { ModelStatusBar } from "./status/bar";
import { ModelTreeProvider, REVEAL_COMMAND, revealLine } from "./tree/provider";

/** Language ids contributed in `package.json`, one per AVL file kind. */
export const LANGUAGE_IDS = {
  configuration: "avl",
  mass: "avl-mass",
  run: "avl-run",
  sweep: "ravl-sweep",
} as const;

/** What `activate` returns; tests use it to reach the extension's parts. */
export interface RavlApi {
  /** The extension's version from `package.json`. */
  readonly version: string;
  /** The language client, if the server was found and started. */
  readonly client: LanguageClient | undefined;
  /** The RAVL Model tree, if the server is running. */
  readonly tree: ModelTreeProvider | undefined;
  /** The server binary in use, if one was found. */
  readonly serverPath: string | undefined;
  /** The status bar item with the active model's counts, if the server is running. */
  readonly status: ModelStatusBar | undefined;
  /** The 3D geometry panel (T513), if the server is running. */
  readonly geometry: GeometryPanel | undefined;
}

let client: LanguageClient | undefined;

export async function activate(context: vscode.ExtensionContext): Promise<RavlApi> {
  const version: string = context.extension.packageJSON.version;
  context.subscriptions.push(
    vscode.commands.registerCommand("ravl.showVersion", () =>
      vscode.window.showInformationMessage(`RAVL ${version}`),
    ),
    vscode.commands.registerCommand(REVEAL_COMMAND, revealLine),
  );
  const started = await startClient(context);
  client = started?.client;
  let tree: ModelTreeProvider | undefined;
  let status: ModelStatusBar | undefined;
  let geometry: GeometryPanel | undefined;
  if (client !== undefined) {
    tree = new ModelTreeProvider(client);
    const view = vscode.window.createTreeView("ravl.model", { treeDataProvider: tree, showCollapseAll: true });
    tree.view = view;
    const t = tree;
    context.subscriptions.push(
      tree,
      view,
      vscode.window.onDidChangeActiveTextEditor(() => t.schedule()),
      vscode.workspace.onDidChangeTextDocument((e) => {
        if (e.document.uri.toString() === t.document?.toString()) {
          t.schedule();
        }
      }),
    );
    status = new ModelStatusBar(tree);
    context.subscriptions.push(status);
    const panel = new GeometryPanel(context.extensionUri, client, tree);
    geometry = panel;
    context.subscriptions.push(panel);
    await tree.refresh();
  }
  context.subscriptions.push(
    vscode.commands.registerCommand(SHOW_GEOMETRY_COMMAND, async () => {
      if (geometry === undefined) {
        void vscode.window.showWarningMessage("RAVL: the 3D view needs the ravl-lsp server, which is not running.");
        return;
      }
      await geometry.show();
    }),
  );
  return { version, client, tree, serverPath: started?.serverPath, status, geometry };
}

export async function deactivate(): Promise<void> {
  await client?.stop();
}
