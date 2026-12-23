// The VOLAR status bar item (T518): AVL's counts for the active .avl file,
// from the VOLAR Model tree's volar/model answer. Click to show the tree.

import * as vscode from "vscode";
import type { Model } from "../tree/model";
import type { ModelTreeProvider } from "../tree/provider";
import { statusText, type StatusText } from "./text";

export class ModelStatusBar implements vscode.Disposable {
  readonly item: vscode.StatusBarItem;
  private readonly subscriptions: vscode.Disposable[] = [];

  constructor(private readonly tree: ModelTreeProvider) {
    this.item = vscode.window.createStatusBarItem("volar.model.status", vscode.StatusBarAlignment.Left, 50);
    this.item.name = "VOLAR model";
    this.item.command = "volar.model.focus";
    this.onDidChangeProgress = this.changed.event;
    this.subscriptions.push(
      tree.onDidRefresh((m) => this.update(m)),
      vscode.window.onDidChangeActiveTextEditor(() => this.update(this.tree.current)),
    );
    this.update(tree.current);
  }

  /**
   * T1813: show `progress` (a run of cases) instead of the counts, in any
   * editor, until it is set back to undefined.
   */
  setProgress(progress: StatusText | undefined): void {
    this.progress = progress;
    this.update(this.tree.current);
    this.changed.fire(this.shown ? this.item.text : "");
  }

  /** T1822, for tests: the item's tooltip now. */
  get tooltip(): string | undefined {
    const t = this.item.tooltip;
    return typeof t === "string" ? t : t?.value;
  }

  /** T1813, for tests: fires with the item's text after each progress change ("" when hidden). */
  readonly onDidChangeProgress: vscode.Event<string>;

  /** Show `model`'s counts while an .avl editor showing it is active. */
  update(model: Model | undefined): void {
    // T1814: while cases run, a click stops them.
    this.item.command = this.progress !== undefined ? "volar.cancelRuns" : "volar.model.focus";
    if (this.progress !== undefined) {
      this.shown = true;
      this.item.text = this.progress.text;
      this.item.tooltip = this.progress.tooltip;
      this.item.show();
      return;
    }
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
  private progress: StatusText | undefined;
  private readonly changed = new vscode.EventEmitter<string>();

  dispose(): void {
    this.subscriptions.forEach((d) => d.dispose());
    this.changed.dispose();
    this.item.dispose();
  }
}
