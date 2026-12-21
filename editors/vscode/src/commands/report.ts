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
  /** T1630: the run trimmed alpha to this CL (a re-run trims again). */
  readonly trimCl?: number;
}

/** What a run asks for besides the solve and its derivatives. */
export interface RunOptions {
  /** T1629: the case's modes (`ravl modes --json`). */
  readonly modes?: boolean;
  /** T1630: trim alpha to this CL (`ravl trim --cl`), not with `modes`. */
  readonly trimCl?: number;
}

/** The `ravl/run` parameters for case `n` of the document `uri` (docs/vscode-model.md). */
export function runParams(uri: string, n: number, opts: RunOptions = {}): Record<string, unknown> {
  return {
    textDocument: { uri },
    case: n,
    derivatives: true,
    ...(opts.modes === true ? { modes: true } : {}),
    ...(opts.trimCl !== undefined ? { trimCl: opts.trimCl } : {}),
  };
}

/**
 * T1630: Trim's target as typed: a finite number is the CL to trim to,
 * blank keeps the run case's own constraints, anything else is refused
 * with the message to show.
 */
export function trimTarget(text: string): { cl: number | undefined } | { error: string } {
  const t = text.trim();
  if (t === "") {
    return { cl: undefined };
  }
  const cl = Number(t);
  return /^[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?$/.test(t) && Number.isFinite(cl)
    ? { cl }
    : { error: "a number, such as 0.5, or blank for the run case's own constraints" };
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
