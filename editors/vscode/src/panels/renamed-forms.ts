// T2968: a sweep file renamed while its form is on show. VS Code opens the
// new name as text, since the form isn't the file's usual editor; the form
// opens again in its place.
import * as vscode from "vscode";

/** How long before a rename is told of its editors may have closed (they close a few milliseconds before it), ms. */
const JUST_CLOSED = 5000;

/** How far apart a rename closes a file's own two tabs, at most (it takes a few milliseconds), ms. */
const TOGETHER = 1000;

/** The new name of `uri` once `from` (it, or a folder it is in) is called `to`; undefined when it isn't renamed. */
export function renamedPath(uri: string, from: string, to: string): string | undefined {
  return uri === from ? to : uri.startsWith(`${from}/`) ? to + uri.slice(from.length) : undefined;
}

/**
 * Opens the custom editor `viewType` again for files matching `named` that
 * get another such name. It goes by the tabs VS Code has just closed, since
 * `onWillRenameFiles` doesn't fire when a rename is undone.
 */
export function followRenames(viewType: string, named: RegExp): vscode.Disposable {
  let closed: { uri: vscode.Uri; column: vscode.ViewColumn; form: boolean; at: number }[] = [];
  // The text tabs closed here, whose closing is no rename's.
  const own = new Set<string>();
  const recent = () => (closed = closed.filter(({ at }) => Date.now() - at < JUST_CLOSED));
  const tabs = vscode.window.tabGroups.onDidChangeTabs((e) => {
    for (const { input, group } of e.closed) {
      const form = input instanceof vscode.TabInputCustom && input.viewType === viewType;
      if (form || (input instanceof vscode.TabInputText && !own.delete(input.uri.toString()))) {
        recent().push({ uri: input.uri, column: group.viewColumn, form, at: Date.now() });
      }
    }
  });
  const did = vscode.workspace.onDidRenameFiles(async ({ files }) => {
    const gone = recent();
    closed = [];
    for (const { oldUri, newUri } of files) {
      for (const { uri, column, at } of gone.filter((c) => c.form && c.uri.scheme === oldUri.scheme)) {
        const path = renamedPath(uri.path, oldUri.path, newUri.path);
        const group = vscode.window.tabGroups.all.find((g) => g.viewColumn === column);
        const tab = group?.activeTab;
        // Only where the new name's text took the form's place on show.
        if (
          path === undefined ||
          !named.test(path) ||
          !(tab?.input instanceof vscode.TabInputText) ||
          tab.input.uri.path !== path
        ) {
          continue;
        }
        const options = { viewColumn: column, preserveFocus: group?.isActive !== true, preview: false };
        await vscode.commands.executeCommand("vscode.openWith", tab.input.uri, viewType, options);
        const hadText = gone
          .filter((c) => !c.form && c.column === column && Math.abs(c.at - at) < TOGETHER)
          .some((c) => c.uri.toString() === uri.toString());
        // Not one that VS Code would ask about.
        if (!hadText && !tab.isDirty) {
          own.add(tab.input.uri.toString());
          await vscode.window.tabGroups.close(tab, true);
        }
      }
    }
  });
  return vscode.Disposable.from(tabs, did);
}
