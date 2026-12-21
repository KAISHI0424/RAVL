// T1741: the name the sweep editor writes for a file picked with a model,
// mass or run field's "..." button: relative to the sweep file's folder
// (where `ravl sweep` resolves it), with "/" between folders so the file
// works on every system. No vscode import: the unit tests load it in Node.

import * as path from "path";

/** A field with a "..." button: the file type it picks, its table, and
 * whether it names a file to write (a save dialog, T1742). */
export interface PickedFile {
  readonly label: string;
  readonly extension: string;
  readonly table: "sweep" | "output";
  readonly save: boolean;
}

/** The keys whose fields get a "..." button. */
export const PICKED_FILES: Readonly<Record<string, PickedFile>> = {
  model: { label: "AVL geometry", extension: "avl", table: "sweep", save: false },
  mass: { label: "AVL mass file", extension: "mass", table: "sweep", save: false },
  run: { label: "AVL run cases", extension: "run", table: "sweep", save: false },
  csv: { label: "CSV", extension: "csv", table: "output", save: true },
};

/**
 * `picked` relative to the folder of `sweepFile`, with "/" separators;
 * undefined when no relative name reaches it (another drive on Windows)
 * or when `picked` is the folder itself.
 */
export function relativeName(
  sweepFile: string,
  picked: string,
  windows: boolean = process.platform === "win32",
): string | undefined {
  const p = windows ? path.win32 : path.posix;
  const rel = p.relative(p.dirname(sweepFile), picked);
  if (rel === "" || p.isAbsolute(rel)) {
    return undefined;
  }
  return rel.split(p.sep).join("/");
}
