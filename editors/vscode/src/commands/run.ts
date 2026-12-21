// Running a run case from the RAVL Model tree (T119): the click sends
// `ravl/run` for the case (with its derivatives, T120). The results panel
// shows the answer (it listens to onDidRun); the "RAVL Results" output
// channel keeps the JSON `ravl solve --json` and `ravl derivs --json`
// print.

import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";
import { runDescription, runParams, runReport, type RunAnswer, type RunEvent, type RunOptions } from "./report";

export type { RunAnswer, RunEvent } from "./report";

export const RUN_CASE_COMMAND = "ravl.runCase";

export class CaseRunner implements vscode.Disposable {
  private readonly ran = new vscode.EventEmitter<RunEvent>();
  /** Fires after each run (tests and the results panel wait on it). */
  readonly onDidRun = this.ran.event;
  private channel: vscode.OutputChannel | undefined;
  /** T1680: each case's last answer, by "uri#n". */
  private readonly answers = new Map<string, RunAnswer | null>();

  /** `levels`: T1907's `ravl.levels` setting, read at each run. */
  constructor(
    private readonly client: LanguageClient,
    private readonly levels: () => string = () => "",
  ) {}

  /**
   * T1642: case `n`'s answer without showing it (no output channel, no
   * run event), for a comparison; T1675: trimmed to `opts`' targets.
   */
  async answer(uri: vscode.Uri, n: number, opts: RunOptions = {}): Promise<RunAnswer | null> {
    const name = uri.path.split("/").pop() ?? uri.toString();
    return vscode.window.withProgress(
      { location: vscode.ProgressLocation.Window, title: `RAVL: ${runDescription(opts)} ${name} case ${n} to compare` },
      () => this.client.sendRequest<RunAnswer | null>("ravl/run", runParams(uri.toString(), n, opts, this.levels())),
    );
  }

  /**
   * Runs case `n` of the `.avl` file `uri` and shows the answer; `opts`
   * also asks for the case's modes (T1629) or trims to a CL (T1630).
   */
  async run(uri: vscode.Uri, n: number, opts: RunOptions = {}): Promise<RunAnswer | null> {
    const name = uri.path.split("/").pop() ?? uri.toString();
    const answer = await vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Window,
        title: `RAVL: ${runDescription(opts)} ${name} case ${n}`,
      },
      () => this.client.sendRequest<RunAnswer | null>("ravl/run", runParams(uri.toString(), n, opts, this.levels())),
    );
    this.channel ??= vscode.window.createOutputChannel("RAVL Results");
    this.channel.clear();
    for (const line of runReport(name, n, answer)) {
      this.channel.appendLine(line);
    }
    if (answer !== null && !answer.ok) {
      void vscode.window.showErrorMessage(`RAVL: ${name} case ${n} failed: ${answer.error ?? "no message"}`);
    }
    this.answers.set(`${uri.toString()}#${n}`, answer);
    this.ran.fire({ uri: uri.toString(), case: n, answer, ...opts });
    return answer;
  }

  /** T1680: case `n`'s last answer from `run`, if it has run. */
  lastAnswer(uri: vscode.Uri, n: number): RunAnswer | null | undefined {
    return this.answers.get(`${uri.toString()}#${n}`);
  }

  dispose(): void {
    this.ran.dispose();
    this.channel?.dispose();
  }
}
