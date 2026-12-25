// T2899: how wide the tests' editors are.

import * as vscode from "vscode";

/**
 * Gives the first editor and the one beside it these shares of the window's
 * width, with the side bar closed. A share is at least 0.25: VS Code leaves
 * the editors as they are when one would get less than its least width, 220
 * pixels, and the window on GitHub's Windows machines is 1024 wide.
 */
export async function layout(first: number, beside: number): Promise<void> {
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  await vscode.commands.executeCommand("vscode.setEditorLayout", {
    orientation: 0,
    // As pixels of a small window: VS Code takes shares below 1 only at times.
    groups: [{ size: 900 * first }, { size: 900 * beside }],
  });
}
