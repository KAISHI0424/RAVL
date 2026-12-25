// Running a run case from the VOLAR Model tree (T119): the click sends
// `volar/run` for the case (with its derivatives, T120). The results panel
// shows the answer (it listens to onDidRun); the "VOLAR Results" output
// channel keeps the JSON `volar solve --json` and `volar derivs --json`
// print.

import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";
import { casesApart } from "../panels/ran-files";
import {
  runDescription,
  runParams,
  runReport,
  type ModesSettings,
  type RunAnswer,
  type RunEvent,
  type RunOptions,
} from "./report";

export type { RunAnswer, RunEvent } from "./report";

export const RUN_CASE_COMMAND = "volar.runCase";

/**
 * T2554: the server answers for open documents only, and a command from a
 * `.run` file names an `.avl` file no editor may show: open it (without
 * showing it) first. A file that can't be read stays closed, and the
 * server answers null as before.
 */
export async function openForServer(uri: vscode.Uri): Promise<void> {
  try {
    await vscode.workspace.openTextDocument(uri);
  } catch {
    // The server's null answer says it.
  }
}

export class CaseRunner implements vscode.Disposable {
  private readonly ran = new vscode.EventEmitter<RunEvent>();
  /** Fires after each run (tests and the results panel wait on it). */
  readonly onDidRun = this.ran.event;
  private channel: vscode.OutputChannel | undefined;
  /** T1680: each case's last answer, by "uri#n". */
  private readonly answers = new Map<string, RunAnswer | null>();

  /** `modesSettings`: the settings a run with modes takes (T1907, T1890), read at each run. */
  constructor(
    private readonly client: LanguageClient,
    private readonly modesSettings: () => ModesSettings = () => ({}),
  ) {}

  /**
   * T1642: case `n`'s answer without showing it (no output channel, no
   * run event), for a comparison; T1675: trimmed to `opts`' targets;
   * T2924: or for what `why` ends the progress message with. T2961: a file
   * without a `.run` file flies the case of the file `casesOf`.
   */
  async answer(
    uri: vscode.Uri,
    n: number,
    opts: RunOptions = {},
    why = " to compare",
    casesOf?: string,
  ): Promise<RunAnswer | null> {
    const name = uri.path.split("/").pop() ?? uri.toString();
    return vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Window,
        title: `VOLAR: ${runDescription(opts)} ${name} case ${n}${why}`,
      },
      async () => {
        await openForServer(uri);
        return this.client.sendRequest<RunAnswer | null>(
          "volar/run",
          runParams(uri.toString(), n, opts, this.modesSettings(), casesOf),
        );
      },
    );
  }

  /**
   * Runs case `n` of the `.avl` file `uri` and shows the answer; `opts`
   * also asks for the case's modes (T1629) or trims to a CL (T1630).
   * T2919: with `wanted`, a run that fails, or is not wanted any more when it
   * ends, says and shows nothing.
   */
  async run(uri: vscode.Uri, n: number, opts: RunOptions = {}, wanted?: () => boolean): Promise<RunAnswer | null> {
    const name = uri.path.split("/").pop() ?? uri.toString();
    const [answer, apart] = await vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Window,
        title: `VOLAR: ${runDescription(opts)} ${name} case ${n}`,
      },
      async () => {
        await openForServer(uri);
        return Promise.all([
          this.client.sendRequest<RunAnswer | null>(
            "volar/run",
            runParams(uri.toString(), n, opts, this.modesSettings()),
          ),
          casesApart(this.client, uri.toString()),
        ]);
      },
    );
    if (wanted !== undefined && (answer?.ok !== true || !wanted())) {
      return answer;
    }
    this.channel ??= vscode.window.createOutputChannel("VOLAR Results");
    this.channel.clear();
    for (const line of runReport(name, n, answer)) {
      this.channel.appendLine(line);
    }
    if (answer !== null && !answer.ok) {
      void vscode.window.showErrorMessage(`VOLAR: ${name} case ${n} failed: ${answer.error ?? "no message"}`);
    }
    this.answers.set(`${uri.toString()}#${n}`, answer);
    this.ran.fire({ uri: uri.toString(), case: n, answer, ...opts, apart: apart.get(n) ?? "" });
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
