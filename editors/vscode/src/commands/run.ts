// Running a run case from the RAVL Model tree (T119): the click sends
// `ravl/run` for the case and shows the answer. The results panel (T120)
// takes over the display; until then the answer goes to the "RAVL
// Results" output channel as the JSON `ravl solve --json` prints.

import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";
import { runReport, type RunAnswer, type RunEvent } from "./report";

export type { RunAnswer, RunEvent } from "./report";

export const RUN_CASE_COMMAND = "ravl.runCase";

export class CaseRunner implements vscode.Disposable {
  private readonly ran = new vscode.EventEmitter<RunEvent>();
  /** Fires after each run (tests and the results panel wait on it). */
  readonly onDidRun = this.ran.event;
  private channel: vscode.OutputChannel | undefined;

  constructor(private readonly client: LanguageClient) {}

  /** Runs case `n` of the `.avl` file `uri` and shows the answer. */
  async run(uri: vscode.Uri, n: number): Promise<RunAnswer | null> {
    const name = uri.path.split("/").pop() ?? uri.toString();
    const answer = await vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Window,
        title: `RAVL: solving ${name} case ${n}`,
      },
      () =>
        this.client.sendRequest<RunAnswer | null>("ravl/run", {
          textDocument: { uri: uri.toString() },
          case: n,
        }),
    );
    this.channel ??= vscode.window.createOutputChannel("RAVL Results");
    this.channel.clear();
    for (const line of runReport(name, n, answer)) {
      this.channel.appendLine(line);
    }
    this.channel.show(true);
    if (answer !== null && !answer.ok) {
      void vscode.window.showErrorMessage(`RAVL: ${name} case ${n} failed: ${answer.error ?? "no message"}`);
    }
    this.ran.fire({ uri: uri.toString(), case: n, answer });
    return answer;
  }

  dispose(): void {
    this.ran.dispose();
    this.channel?.dispose();
  }
}
