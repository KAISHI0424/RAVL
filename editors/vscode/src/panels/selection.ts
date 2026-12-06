// What a model-tree item selects in the 3D view (T513). Kept free of the
// vscode module so the unit tests can load it; media/geometry-scene.js has
// the same rule for the webview.

/** What the panel selects: a surface or body by its 0-based file index. */
export interface Selection {
  readonly kind: "surface" | "body";
  readonly index: number;
}

/** The selection for a model-tree item id (same rule as the webview's). */
export function selectionOf(nodeId: string | undefined): Selection | null {
  const m = nodeId === undefined ? null : /^(surface|body)\/(\d+)(\/|$)/.exec(nodeId);
  return m === null ? null : { kind: m[1] as Selection["kind"], index: Number(m[2]) };
}

