// T2385: open sweep files outside the workspace get a watcher on their
// folder, whose model, mass and run changes go to the server as
// `workspace/didChangeWatchedFiles` (the client's own watcher, T2384,
// sees only workspace folders).

import * as path from "path";
import * as vscode from "vscode";
import { DidChangeWatchedFilesNotification, FileChangeType, LanguageClient } from "vscode-languageclient/node";
import { FOLDER_FILES, FolderWatches } from "./watched";

/** Watch the folders of sweep documents outside the workspace. */
export function watchSweepFolders(client: LanguageClient): vscode.Disposable {
  const counts = new FolderWatches();
  const watchers = new Map<string, vscode.FileSystemWatcher>();
  const folderOf = (d: vscode.TextDocument): string | undefined =>
    d.languageId === "volar-sweep" &&
    d.uri.scheme === "file" &&
    vscode.workspace.getWorkspaceFolder(d.uri) === undefined
      ? path.dirname(d.uri.fsPath)
      : undefined;
  const send = (uri: vscode.Uri, type: FileChangeType) =>
    void client.sendNotification(DidChangeWatchedFilesNotification.type, {
      changes: [{ uri: uri.toString(), type }],
    });
  const opened = (d: vscode.TextDocument) => {
    const folder = folderOf(d);
    if (folder === undefined || !counts.open(folder)) {
      return;
    }
    const w = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(folder, FOLDER_FILES));
    w.onDidChange((u) => send(u, FileChangeType.Changed));
    w.onDidCreate((u) => send(u, FileChangeType.Created));
    w.onDidDelete((u) => send(u, FileChangeType.Deleted));
    watchers.set(folder, w);
  };
  const closed = (d: vscode.TextDocument) => {
    const folder = folderOf(d);
    if (folder !== undefined && counts.close(folder)) {
      watchers.get(folder)?.dispose();
      watchers.delete(folder);
    }
  };
  vscode.workspace.textDocuments.forEach(opened);
  const subs = [vscode.workspace.onDidOpenTextDocument(opened), vscode.workspace.onDidCloseTextDocument(closed)];
  return new vscode.Disposable(() => {
    subs.forEach((s) => s.dispose());
    watchers.forEach((w) => w.dispose());
    watchers.clear();
  });
}
