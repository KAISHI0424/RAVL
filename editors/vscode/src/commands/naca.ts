// T2577: "Use the real NACA 23012": the quick fix volar-lsp offers on its
// warning that AVL misreads a NACA number (`naca_fixes` in
// crates/volar-lsp/src/links.rs). Writes the section's coordinates beside
// the model and makes AFILE lines of the NACA ones.

import * as fs from "fs";
import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";

/** The command volar-lsp's action names. */
export const NACA_AIRFOIL_COMMAND = "volar.useNacaAirfoil";

type TextEdits = Parameters<LanguageClient["protocol2CodeConverter"]["asTextEdits"]>[0];

/** The command's argument. */
export interface NacaFix {
  readonly uri: string;
  /** Where the airfoil file goes; its name is `file`. */
  readonly path: string;
  readonly file: string;
  /** What to write; null when the file is there already. */
  readonly text: string | null;
  readonly edits: TextEdits;
}

/** Writes the file (never over another one) and edits the model; whether both worked. */
export async function useNacaAirfoil(client: LanguageClient, fix: NacaFix): Promise<boolean> {
  if (fix.text !== null) {
    try {
      await fs.promises.writeFile(fix.path, fix.text, { flag: "wx" });
    } catch (e) {
      const why = e instanceof Error ? e.message : String(e);
      void vscode.window.showErrorMessage(`VOLAR: can't write ${fix.file}: ${why}`);
      return false;
    }
  }
  const edit = new vscode.WorkspaceEdit();
  edit.set(vscode.Uri.parse(fix.uri), (await client.protocol2CodeConverter.asTextEdits(fix.edits)) ?? []);
  return vscode.workspace.applyEdit(edit);
}
