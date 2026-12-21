// The `ravl/run` answer and how the output channel shows it (T119); free of
// the vscode module so unit tests can load it.

/** The `ravl/run` answer (docs/vscode-model.md). */
export interface RunAnswer {
  readonly schema: number;
  readonly ok: boolean;
  readonly result: unknown;
  readonly error: string | null;
  /** The editor's text differs from the saved file, which is what ran. */
  readonly stale: boolean;
  /** `ravl derivs --json` for the case (T120), when asked for. */
  readonly derivatives?: unknown;
  /** `ravl modes --json` for the case (T1629), when asked for. */
  readonly modes?: unknown;
}

/** One finished run: what was asked and the answer. */
export interface RunEvent {
  readonly uri: string;
  readonly case: number;
  readonly answer: RunAnswer | null;
  /** T1629: the run also asked for the case's modes (a re-run asks again). */
  readonly modes?: boolean;
}

/** The lines the output channel shows for a run. */
export function runReport(file: string, n: number, a: RunAnswer | null): string[] {
  if (a === null) {
    return [`${file}, run case ${n}: the server gave no answer (is the file an .avl file on disk?)`];
  }
  const lines = [`${file}, run case ${n}: ${a.ok ? "solved" : "failed"}`];
  if (a.stale) {
    lines.push("Note: the editor has unsaved changes; the saved file was solved.");
  }
  if (a.error !== null) {
    lines.push(a.error);
  }
  if (a.result !== null) {
    lines.push(JSON.stringify(a.result, null, 2));
  }
  if (a.derivatives !== undefined && a.derivatives !== null) {
    lines.push(JSON.stringify(a.derivatives, null, 2));
  }
  if (a.modes !== undefined && a.modes !== null) {
    lines.push(JSON.stringify(a.modes, null, 2));
  }
  return lines;
}
