// The status bar text for an AVL model (T518). Kept free of the vscode API
// so the unit tests can run it on the volar/model snapshots.

import type { Model } from "../tree/model";

export interface StatusText {
  readonly text: string;
  readonly tooltip: string;
}

function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** The status bar text for `model`, or `undefined` for no model. */
export function statusText(model: Model | undefined): StatusText | undefined {
  if (model === undefined) {
    return undefined;
  }
  if (model.status === "error" || model.summary === null) {
    const line = model.error === null ? "" : ` on line ${model.error.line + 1}`;
    return {
      text: `$(error) VOLAR: error${line}`,
      tooltip: model.error?.message ?? "VOLAR could not load this file",
    };
  }
  const s = model.summary;
  // T2558: the file's surfaces, as the tree counts them, and with their
  // YDUPLICATE images when there are any, as the 3D view words it.
  const own = model.surfaces.length;
  const surfaces = plural(own, "surface") + (s.surfaces === own ? "" : ` (${s.surfaces} with images)`);
  const parts = [surfaces, plural(s.bodies, "body", "bodies"), plural(s.strips, "strip")];
  let text = `$(symbol-structure) ${parts.join(", ")}`;
  if (model.warnings > 0) {
    text += ` $(warning) ${model.warnings}`;
  }
  const tooltip =
    `${model.header?.title ?? "AVL model"}: ${plural(s.vortices, "vortex", "vortices")}, ` +
    `${plural(s.controls, "control")}, ${plural(s.designs, "design variable")}` +
    (model.warnings > 0 ? `, ${plural(model.warnings, "warning")}` : "") +
    ". Counts include YDUPLICATE copies, as AVL counts them.";
  return { text, tooltip };
}

/**
 * T1813: the status bar text while Run All Cases (or Run Failed Cases) runs
 * case `k` of `n` of `file`; (T1822) the tooltip names the cases a Run Case,
 * Trim or Show Modes queued meanwhile, in their order ("then cases 4 and 3").
 */
export function progressText(k: number, n: number, file: string, waiting: readonly number[] = []): StatusText {
  const then =
    waiting.length === 0
      ? ""
      : waiting.length === 1
        ? `; then case ${waiting[0]}`
        : `; then cases ${waiting.slice(0, -1).join(", ")} and ${waiting[waiting.length - 1]}`;
  return {
    text: `$(sync~spin) VOLAR: case ${k} of ${n}`,
    tooltip: `Running the cases of ${file}${then}; click to stop`,
  };
}
