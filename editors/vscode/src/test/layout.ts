// T2899: how wide the tests' editors are.

import * as vscode from "vscode";

/** Gives the first editor and the one beside it these shares of the window's width, with the side bar closed. */
export async function layout(first: number, beside: number): Promise<void> {
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  await vscode.commands.executeCommand("vscode.setEditorLayout", {
    orientation: 0,
    groups: [{ size: first }, { size: beside }],
  });
}
