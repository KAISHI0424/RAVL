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

/**
 * T1762: the starter sweep file "RAVL: New Sweep File" writes for the
 * model `avlName` (a file name beside it): alpha from -4 to 10 by 2 and
 * the columns CL, CD, Cm (crates/ravl-lsp/tests/sweep/starter.sweep.toml
 * is the one for vanilla.avl, which the sweep parser's test reads).
 */
export function starterSweep(avlName: string): string {
  return `# A sweep of ${avlName} (made by RAVL: New Sweep File). Run it with
# RAVL: Run Sweep or \`ravl sweep FILE\`; docs/sweep.md lists every key.
[sweep]
model = ${JSON.stringify(avlName)}

[[parameter]]
path = "alpha"
start = -4
stop = 10
step = 2

[output]
columns = ["CL", "CD", "Cm"]
`;
}

/**
 * T1762: the first free name for a new sweep file of `stem` among the
 * names `exists` says are taken: STEM.sweep.toml, then STEM-2.sweep.toml,
 * STEM-3.sweep.toml, ...
 */
export function freeSweepName(stem: string, exists: (name: string) => boolean): string {
  for (let k = 1; ; k++) {
    const name = k === 1 ? `${stem}.sweep.toml` : `${stem}-${k}.sweep.toml`;
    if (!exists(name)) {
      return name;
    }
  }
}

/**
 * T1772: what to watch for the summary of a sweep: the folder and file
 * name of the `csv` path a `ravl/sweepSummary` answer names; undefined when
 * the answer names none (no csv key, no answer).
 */
export function summaryWatch(
  reply: unknown,
  windows: boolean = process.platform === "win32",
): { folder: string; file: string } | undefined {
  const csv = (reply as { csv?: unknown } | null | undefined)?.csv;
  if (typeof csv !== "string" || csv === "") {
    return undefined;
  }
  const p = windows ? path.win32 : path.posix;
  return { folder: p.dirname(csv), file: p.basename(csv) };
}
