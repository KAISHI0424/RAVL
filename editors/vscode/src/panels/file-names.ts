// T2866, T2832: the names of the files the panels save: the frames of a mode's
// animation and a sweep's plot; T1820: and the next free name of a file.

/** The name offered for the first frame of mode `mode` (from 0) of run case `n` of the model file `model`. */
export function firstFrameName(model: string, n: number, mode: number): string {
  return `${model.replace(/\.avl$/i, "")}-case-${n}-mode-${mode + 1}-001.png`;
}

/**
 * The names of `count` frames, the first at `first` (a name ending in
 * `-001.png`, or any: the numbers are added to it), three digits each.
 */
export function frameNames(first: string, count: number): string[] {
  const stem = first.replace(/\.png$/i, "").replace(/-001$/, "");
  return Array.from({ length: count }, (_, k) => `${stem}-${String(k + 1).padStart(3, "0")}.png`);
}

/** T2832: the name offered for a plot of `column` of the CSV file named `csv`: letters, digits, `.`, `_` and `-` only. */
export function plotFileName(csv: string, column: string): string {
  const safe = column.replace(/[^\w.-]+/g, "-").replace(/^-+|-+$/g, "");
  return `${csv.replace(/\.csv$/i, "")}-${safe === "" ? "plot" : safe}.svg`;
}

/** T1820: `path` with `-k` before its extension ("bd-case-1.volar-solve.json" gives "bd-case-1-2.volar-solve.json"). */
export function numberedPath(path: string, k: number): string {
  return path.replace(/((\.volar-[a-z-]+)?\.[^./]*)?$/, (ext: string) => `-${k}${ext}`);
}
