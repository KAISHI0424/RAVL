// RAVL extension entry point (T500).
//
// Every feature registers itself here: commands live in `src/commands/`,
// tree nodes in `src/tree/`, side panels in `src/panels/` (see the design plan,
// https://claude.ai/artifact/2zVZaKdha9JCV3MmJ29Gs2).

import * as vscode from "vscode";

/** Language ids contributed in `package.json`, one per AVL file kind. */
export const LANGUAGE_IDS = {
  configuration: "avl",
  mass: "avl-mass",
  run: "avl-run",
} as const;

/** What `activate` returns; tests use it to see that activation ran. */
export interface RavlApi {
  /** The extension's version from `package.json`. */
  readonly version: string;
}

export function activate(context: vscode.ExtensionContext): RavlApi {
  const version: string = context.extension.packageJSON.version;
  context.subscriptions.push(
    vscode.commands.registerCommand("ravl.showVersion", () =>
      vscode.window.showInformationMessage(`RAVL ${version}`),
    ),
  );
  return { version };
}

export function deactivate(): void {
  // Nothing to clean up yet: subscriptions are disposed by VS Code.
}
