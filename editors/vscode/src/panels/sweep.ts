// The sweep editor (T1616, last part of T813): a custom editor for
// `*.sweep.toml` files ("Open With: RAVL Sweep Editor") that shows the
// server's `ravl/sweep` form (media/sweep.js, media/sweep-form.js) and
// writes each form edit back to the file through `ravl/sweepEdit`, as the
// one text edit a hand edit would make (docs/vscode-model.md). The parser's
// error shows above the form; "Run sweep" runs `ravl sweep` on the file in
// a terminal (trusted folders only).

import * as crypto from "crypto";
import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";

export const SWEEP_EDITOR_VIEW_TYPE = "ravl.sweepEditor";
export const OPEN_SWEEP_EDITOR_COMMAND = "ravl.openSweepEditor";

/** What the webview reports back (tests wait on these). */
export type SweepReport =
  | { readonly type: "drawn"; readonly uri: string; readonly fields: number }
  | { readonly type: "shownError"; readonly uri: string; readonly message: string };

/** A `ravl/sweepEdit` change (see docs/vscode-model.md). */
export type SweepChange = { readonly op: string } & Record<string, unknown>;

export class SweepEditorProvider implements vscode.CustomTextEditorProvider, vscode.Disposable {
  private readonly reports = new vscode.EventEmitter<SweepReport>();
  /** Fires when an editor draws its form or shows an error. */
  readonly onDidReport = this.reports.event;

  constructor(
    private readonly extensionUri: vscode.Uri,
    private readonly client: LanguageClient,
  ) {}

  async resolveCustomTextEditor(document: vscode.TextDocument, panel: vscode.WebviewPanel): Promise<void> {
    const media = vscode.Uri.joinPath(this.extensionUri, "media");
    panel.webview.options = { enableScripts: true, localResourceRoots: [media] };
    panel.webview.html = this.html(panel.webview, media);
    let ready = false;
    const uri = document.uri.toString();
    const sendForm = async (): Promise<void> => {
      if (!ready) {
        return;
      }
      const answer = await this.client.sendRequest<unknown>("ravl/sweep", { textDocument: { uri } });
      void panel.webview.postMessage({ type: "form", answer, trusted: vscode.workspace.isTrusted });
    };
    const subs = [
      vscode.workspace.onDidChangeTextDocument((e) => {
        if (e.document.uri.toString() === uri && e.contentChanges.length > 0) {
          void sendForm();
        }
      }),
      panel.webview.onDidReceiveMessage(async (m: { type?: string } & Record<string, unknown>) => {
        if (m.type === "ready") {
          ready = true;
          await sendForm();
        } else if (m.type === "change") {
          const error = await this.applyChange(document, m.change as SweepChange);
          if (error !== undefined) {
            void panel.webview.postMessage({ type: "error", message: error });
          }
        } else if (m.type === "run") {
          this.run(document);
        } else if (m.type === "drawn") {
          this.reports.fire({ type: "drawn", uri, fields: Number(m.fields) });
        } else if (m.type === "shownError") {
          this.reports.fire({ type: "shownError", uri, message: String(m.message) });
        }
      }),
    ];
    panel.onDidDispose(() => subs.forEach((s) => s.dispose()));
  }

  /**
   * Apply one form change to `document` through `ravl/sweepEdit`;
   * the server's refusal message, if any.
   */
  async applyChange(document: vscode.TextDocument, change: SweepChange): Promise<string | undefined> {
    try {
      const edit = await this.client.sendRequest<unknown>("ravl/sweepEdit", {
        textDocument: { uri: document.uri.toString() },
        change,
      });
      if (edit === null) {
        return "not a RAVL sweep file";
      }
      const we = await this.client.protocol2CodeConverter.asWorkspaceEdit(
        edit as Parameters<typeof this.client.protocol2CodeConverter.asWorkspaceEdit>[0],
      );
      if (we !== undefined && we.size > 0) {
        await vscode.workspace.applyEdit(we);
      }
      return undefined;
    } catch (e) {
      return e instanceof Error ? e.message : String(e);
    }
  }

  private run(document: vscode.TextDocument): void {
    if (!vscode.workspace.isTrusted) {
      void vscode.window.showWarningMessage("RAVL: trust this folder to run sweeps.");
      return;
    }
    const term = vscode.window.createTerminal({ name: "RAVL sweep" });
    term.show();
    term.sendText(`ravl sweep ${JSON.stringify(document.uri.fsPath)}`);
  }

  private html(webview: vscode.Webview, media: vscode.Uri): string {
    const nonce = crypto.randomBytes(16).toString("base64");
    const main = webview.asWebviewUri(vscode.Uri.joinPath(media, "sweep.js"));
    const csp = [
      "default-src 'none'",
      `style-src ${webview.cspSource} 'unsafe-inline'`,
      `script-src 'nonce-${nonce}' ${webview.cspSource}`,
    ].join("; ");
    return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="${csp}">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>RAVL Sweep Editor</title>
<style>
  body { color: var(--vscode-foreground); background: var(--vscode-editor-background); font-family: var(--vscode-font-family); font-size: var(--vscode-font-size); padding: 8px 16px; }
  h2 { font-size: 1.1em; font-weight: 600; margin: 16px 0 6px; border-bottom: 1px solid var(--vscode-panel-border); padding-bottom: 4px; }
  .row { display: grid; grid-template-columns: 10em 1fr; gap: 8px; align-items: center; margin: 3px 0; max-width: 40em; }
  .group { border-left: 2px solid var(--vscode-textLink-foreground); padding-left: 8px; margin: 8px 0; }
  .tools { float: right; }
  input, select { color: var(--vscode-input-foreground); background: var(--vscode-input-background); border: 1px solid var(--vscode-input-border, transparent); padding: 3px 4px; font-family: inherit; }
  button { color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); border: none; padding: 4px 10px; margin: 4px 4px 4px 0; cursor: pointer; }
  button.primary { color: var(--vscode-button-foreground); background: var(--vscode-button-background); }
  button:disabled { opacity: 0.5; cursor: default; }
  #banner { color: var(--vscode-errorForeground); background: var(--vscode-inputValidation-errorBackground); border: 1px solid var(--vscode-inputValidation-errorBorder); padding: 6px 8px; margin-bottom: 8px; }
  .actions { margin-top: 16px; }
</style>
</head>
<body>
<div id="banner" hidden></div>
<div id="form">Loading…</div>
<script type="module" nonce="${nonce}" src="${main.toString()}"></script>
</body>
</html>`;
  }

  dispose(): void {
    this.reports.dispose();
  }
}
