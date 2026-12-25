// T1627: where a jump from a web view opens its text document.

/** A visible text editor, or a tab of one: its document's URI and its editor group (column). */
export interface ShownEditor {
  uri: string;
  column: number | undefined;
}

/**
 * The editor group a jump to `uri` should use: the group already showing
 * `uri`, else (T2838) the group with a tab of it behind another, else the
 * group of any visible text editor, else `undefined` (the
 * first group). Never the active group as such: when a web view panel (the
 * 3D view) is active, that is the panel's own group, and a document opened
 * there would cover it.
 */
export function jumpColumn(
  uri: string,
  editors: readonly ShownEditor[],
  tabs: readonly ShownEditor[] = [],
): number | undefined {
  const same = [...editors, ...tabs].find((e) => e.uri === uri && e.column !== undefined);
  if (same !== undefined) {
    return same.column;
  }
  return editors.find((e) => e.column !== undefined)?.column;
}
