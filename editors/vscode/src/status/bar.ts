// The RAVL status bar item (T518): AVL's counts for the active .avl file,
// from the RAVL Model tree's ravl/model answer. Click to show the tree.

import * as vscode from "vscode";
import type { Model } from "../tree/model";
import type { ModelTreeProvider } from "../tree/provider";
import { statusText } from "./text";

export class ModelStatusBar implements vscode.Disposable {
  readonly item: vscode.StatusBarItem;
  private readonly subscriptions: vscode.Disposable[] = [];

  constructor(private readonly tree: ModelTreeProvider) {
    this.item = vscode.window.createStatusBarItem("ravl.model.status", vscode.StatusBarAlignment.Left, 50);
    this.item.name = "RAVL model";
    this.item.command = "ravl.model.focus";
    this.subscriptions.push(
      tree.onDidRefresh((m) => this.update(m)),
      vscode.window.onDidChangeActiveTextEditor(() => this.update(this.tree.current)),
    );
    this.update(tree.current);
  }

  /** Show `model`'s counts while an .avl editor showing it is active. */
  update(model: Model | undefined): void {
    const editor = vscode.window.activeTextEditor;
    const shown =
      editor !== undefined &&
      editor.document.languageId === "avl" &&
      editor.document.uri.toString() === this.tree.document?.toString();
    const t = shown ? statusText(model) : undefined;
    this.shown = t !== undefined;
    if (t === undefined) {
      this.item.hide();
      return;
    }
    this.item.text = t.text;
    this.item.tooltip = t.tooltip;
    this.item.show();
  }

  /** Whether the item is showing (for tests). */
  get visible(): boolean {
    return this.shown;
  }

  private shown = false;

  dispose(): void {
    this.subscriptions.forEach((d) => d.dispose());
    this.item.dispose();
  }
}
