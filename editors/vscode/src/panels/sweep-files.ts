// T1741: the name the sweep editor writes for a file picked with a model,
// mass or run field's "..." button: relative to the sweep file's folder
// (where `ravl sweep` resolves it), with "/" between folders so the file
// works on every system. No vscode import: the unit tests load it in Node.

import * as path from "path";

/** The keys whose fields get a "..." button, and the file type each picks. */
export const PICKED_FILES: Readonly<Record<string, { readonly label: string; readonly extension: string }>> = {
  model: { label: "AVL geometry", extension: "avl" },
  mass: { label: "AVL mass file", extension: "mass" },
  run: { label: "AVL run cases", extension: "run" },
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
