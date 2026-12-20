// The RAVL Model tree view (T506): asks the server for `ravl/model` for the
// active AVL editor, rebuilds the tree after each edit (debounced), and jumps
// to an item's line when it is clicked. T119: it also lists the run cases
// of the companion `.run` file (`ravl/runCases`); clicking one runs it.

import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";
import { RUN_CASE_COMMAND } from "../commands/run";
import { SCHEMA, type Model, type RunCases } from "./model";
import { badgeCount, buildNodes, type Node } from "./nodes";

/** Delay after the last edit before the tree is rebuilt. */
export const REFRESH_DELAY_MS = 300;

export const REVEAL_COMMAND = "ravl.revealLine";

export class ModelTreeProvider implements vscode.TreeDataProvider<Node>, vscode.Disposable {
  private readonly changed = new vscode.EventEmitter<Node | undefined>();
  readonly onDidChangeTreeData = this.changed.event;
  private nodes: Node[] = [];
  private uri: vscode.Uri | undefined;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private readonly refreshed = new vscode.EventEmitter<Model | undefined>();
  /** Fires after each rebuild with the model shown (tests wait on it). */
  readonly onDidRefresh = this.refreshed.event;
  private model: Model | undefined;
  private runCases: RunCases | undefined;
  view: vscode.TreeView<Node> | undefined;

  constructor(private readonly client: LanguageClient) {}

  /** The model now shown, if any. */
  get current(): Model | undefined {
    return this.model;
  }

  /** The run cases now shown (T119), if any. */
  get currentRunCases(): RunCases | undefined {
    return this.runCases;
  }

  /** The document the tree shows. */
  get document(): vscode.Uri | undefined {
    return this.uri;
  }

  getTreeItem(n: Node): vscode.TreeItem {
    const item = new vscode.TreeItem(
      n.label,
      n.children.length === 0
        ? vscode.TreeItemCollapsibleState.None
        : n.id === "surfaces" || n.id.split("/").length === 2
          ? vscode.TreeItemCollapsibleState.Expanded
          : vscode.TreeItemCollapsibleState.Collapsed,
    );
    item.id = n.id;
    // T135: the context menus' `viewItem` (package.json).
    item.contextValue = n.runCase !== undefined ? "runCase" : n.id === "config" ? "configuration" : undefined;
    item.description = n.description;
    item.tooltip = n.tooltip;
    item.iconPath = new vscode.ThemeIcon(
      n.icon,
      n.error === true ? new vscode.ThemeColor("errorForeground") : undefined,
    );
    if (n.runCase !== undefined && this.uri !== undefined) {
      item.command = {
        command: RUN_CASE_COMMAND,
        title: "Run case",
        arguments: [this.uri, n.runCase],
      };
    } else if (n.line !== undefined && this.uri !== undefined) {
      item.command = {
        command: REVEAL_COMMAND,
        title: "Go to line",
        arguments: [this.uri, n.line],
      };
    }
    return item;
  }

  getChildren(n?: Node): Node[] {
    return n === undefined ? this.nodes : [...n.children];
  }

  /** Rebuild soon (after edits stop for a moment). */
  schedule(): void {
    if (this.timer !== undefined) {
      clearTimeout(this.timer);
    }
    this.timer = setTimeout(() => {
      this.timer = undefined;
      void this.refresh();
    }, REFRESH_DELAY_MS);
  }

  /** Rebuild now for the active AVL editor (or keep the last AVL file). */
  async refresh(): Promise<void> {
    const editor = vscode.window.activeTextEditor;
    if (editor !== undefined && editor.document.languageId === "avl") {
      this.uri = editor.document.uri;
    }
    let model: Model | undefined;
    let runCases: RunCases | undefined;
    if (this.uri !== undefined) {
      const answer = await this.client.sendRequest<Model | null>("ravl/model", {
        textDocument: { uri: this.uri.toString() },
      });
      model = answer !== null && answer.schema === SCHEMA ? answer : undefined;
      if (model !== undefined) {
        const rc = await this.client.sendRequest<RunCases | null>("ravl/runCases", {
          textDocument: { uri: this.uri.toString() },
        });
        runCases = rc !== null && rc.schema === SCHEMA ? rc : undefined;
      }
    }
    this.model = model;
    this.runCases = runCases;
    this.nodes = model === undefined ? [] : buildNodes(model, runCases);
    if (this.view !== undefined) {
      const count = model === undefined ? 0 : badgeCount(model);
      this.view.badge =
        count === 0
          ? undefined
          : { value: count, tooltip: model?.status === "error" ? "1 error" : `${count} warnings` };
      this.view.message = model === undefined ? "Open an .avl file to see its model." : undefined;
    }
    this.changed.fire(undefined);
    this.refreshed.fire(model);
  }

  dispose(): void {
    if (this.timer !== undefined) {
      clearTimeout(this.timer);
    }
    this.changed.dispose();
    this.refreshed.dispose();
  }
}

/** Show `uri` with the cursor at the start of `line` (0-based). */
export async function revealLine(uri: vscode.Uri, line: number): Promise<void> {
  const doc = await vscode.workspace.openTextDocument(uri);
  const editor = await vscode.window.showTextDocument(doc, { preserveFocus: false });
  const pos = new vscode.Position(line, 0);
  editor.selection = new vscode.Selection(pos, pos);
  editor.revealRange(new vscode.Range(pos, pos), vscode.TextEditorRevealType.InCenterIfOutsideViewport);
}
