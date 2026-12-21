// The results panel's saved webview state (T131): what the webview keeps
// with `setState` so VS Code can restore the tables after a reload, and
// the check that a restored state has the shape the panel draws. Pure,
// tested in src/unit-test/settings.test.ts.

export const STATE_SCHEMA = 1;

/** The state to save for drawn results `r` (T1643: and the filter box's text, when not blank). */
export function stateOf(r, filter = "") {
  return { schema: STATE_SCHEMA, results: r, ...(filter !== "" ? { filter } : {}) };
}

/** T1643: the filter box's text in a restored `state` ("" when it has none). */
export function restoredFilter(state) {
  return state?.schema === STATE_SCHEMA && typeof state.filter === "string" ? state.filter : "";
}

const strings = (a) => Array.isArray(a) && a.every((x) => typeof x === "string");

/** The results in a restored `state`, or null when it isn't one this panel saved. */
export function restoredResults(state) {
  const r = state?.schema === STATE_SCHEMA ? state.results : undefined;
  if (
    r === null ||
    typeof r !== "object" ||
    typeof r.heading !== "string" ||
    typeof r.stale !== "boolean" ||
    !(r.error === null || typeof r.error === "string") ||
    !Array.isArray(r.tables) ||
    !r.tables.every(
      (t) => typeof t?.title === "string" && strings(t.columns) && Array.isArray(t.rows) && t.rows.every(strings),
    )
  ) {
    return null;
  }
  return r;
}
