// Running a run case from the RAVL Model tree (T119): the click sends
// `ravl/run` for the case (with its derivatives, T120). The results panel
// shows the answer (it listens to onDidRun); the "RAVL Results" output
// channel keeps the JSON `ravl solve --json` and `ravl derivs --json`
// print.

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

  /**
   * Runs case `n` of the `.avl` file `uri` and shows the answer; with
   * `modes` (T1629) also the case's modes (`ravl modes --json`).
   */
  async run(uri: vscode.Uri, n: number, modes = false): Promise<RunAnswer | null> {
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
          derivatives: true,
          ...(modes ? { modes: true } : {}),
        }),
    );
    this.channel ??= vscode.window.createOutputChannel("RAVL Results");
    this.channel.clear();
    for (const line of runReport(name, n, answer)) {
      this.channel.appendLine(line);
    }
    if (answer !== null && !answer.ok) {
      void vscode.window.showErrorMessage(`RAVL: ${name} case ${n} failed: ${answer.error ?? "no message"}`);
    }
    this.ran.fire({ uri: uri.toString(), case: n, answer, ...(modes ? { modes: true } : {}) });
    return answer;
  }

  dispose(): void {
    this.ran.dispose();
    this.channel?.dispose();
  }
}
