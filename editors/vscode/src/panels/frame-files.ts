// T2866: the files of a mode's animation, one for each frame.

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
