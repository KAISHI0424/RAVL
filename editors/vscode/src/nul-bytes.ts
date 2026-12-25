// T2840: hides the NUL bytes AVL leaves in some `.run` files (vanilla.run
// has 4800), which VS Code would draw as red NUL boxes. The file itself is
// not changed. Free of the vscode module, so the unit tests read it;
// extension.ts draws it.

/** A run of NUL bytes: its line and its first and past-the-last character, from 0. */
export interface NulRun {
  readonly line: number;
  readonly start: number;
  readonly end: number;
}

/** The runs of NUL bytes in `text`, in order (its lines end in LF, CRLF or CR, as VS Code splits them). */
export function nulRuns(text: string): NulRun[] {
  if (!text.includes("\0")) {
    return [];
  }
  return text
    .split(/\r\n|\r|\n/)
    .flatMap((l, line) => [...l.matchAll(/\0+/g)].map((m) => ({ line, start: m.index, end: m.index + m[0].length })));
}

/** The CSS that takes a decorated range out of the line (VS Code has no option of its own for it). */
export const HIDDEN = "none; display: none";
