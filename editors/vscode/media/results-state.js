// The results panel's saved webview state (T131): what the webview keeps
// with `setState` so VS Code can restore the tables after a reload, and
// the check that a restored state has the shape the panel draws. Pure,
// tested in src/unit-test/settings.test.ts.

export const STATE_SCHEMA = 1;

/**
 * The state to save for drawn results `r` (T1643: and the filter box's
 * text, when not blank; T1668: and the recent filters, when there are any;
 * T1683: and the folded tables opened, by title, when there are any;
 * T1685: and the title of the table at the top of the view, if any;
 * T1702: and the Delta Cp chart, `{table, lines}`, when one is shown;
 * T1706: and the difference mode, when it is "relative").
 */
export function stateOf(r, filter = "", recent = [], opened = [], top = null, chart = null, differences = "absolute") {
  return {
    schema: STATE_SCHEMA,
    results: r,
    ...(filter !== "" ? { filter } : {}),
    ...(recent.length > 0 ? { recent } : {}),
    ...(opened.length > 0 ? { opened } : {}),
    ...(typeof top === "string" ? { top } : {}),
    ...(chart !== null ? { chart } : {}),
    ...(differences === "relative" ? { differences } : {}),
  };
}

/**
 * T1706: the difference mode in a restored `state`: "relative" (percent)
 * when it says so, else "absolute".
 */
export function restoredDifferences(state) {
  return state?.schema === STATE_SCHEMA && state.differences === "relative" ? "relative" : "absolute";
}

/**
 * T1702: the Delta Cp chart in a restored `state`, `{table, lines}` (the
 * table's title and the charted strips, `{label, points}` with finite
 * [x/c, Delta Cp] pairs, at most 4, the last kept); lines that aren't such
 * are dropped; null when none is left or there is no table title.
 */
export function restoredChart(state) {
  const c = state?.schema === STATE_SCHEMA ? state.chart : undefined;
  if (typeof c?.table !== "string" || !Array.isArray(c.lines)) {
    return null;
  }
  const pair = (p) => Array.isArray(p) && p.length === 2 && Number.isFinite(p[0]) && Number.isFinite(p[1]);
  const lines = c.lines
    .filter((l) => typeof l?.label === "string" && Array.isArray(l.points) && l.points.every(pair))
    .slice(-4)
    .map((l) => ({ label: l.label, points: l.points }));
  return lines.length === 0 ? null : { table: c.table, lines };
}

/** T1685: the title of the table at the top of the view in a restored `state`, or null. */
export function restoredTop(state) {
  return state?.schema === STATE_SCHEMA && typeof state.top === "string" ? state.top : null;
}

/** T1683: the opened folded tables' titles in a restored `state` ([] when none or not strings). */
export function restoredOpened(state) {
  const o = state?.schema === STATE_SCHEMA ? state.opened : undefined;
  return Array.isArray(o) && o.every((x) => typeof x === "string") ? o : [];
}

/** T1668: how many filters Up and Down in the filter box recall. */
export const MAX_RECENT = 10;

/**
 * T1668: the recent filters after `filter` is used: it comes first (its
 * text trimmed; blank changes nothing), an earlier copy goes, and only
 * the last MAX_RECENT stay.
 */
export function rememberedFilters(recent, filter) {
  const f = String(filter).trim();
  if (f === "") {
    return recent;
  }
  return [f, ...recent.filter((x) => x !== f)].slice(0, MAX_RECENT);
}

/** T1668: the recent filters in a restored `state` ([] when it has none or they aren't strings). */
export function restoredRecent(state) {
  const r = state?.schema === STATE_SCHEMA ? state.recent : undefined;
  return Array.isArray(r) && r.every((x) => typeof x === "string" && x.trim() !== "") ? r.slice(0, MAX_RECENT) : [];
}

/**
 * T1668: Up (step 1) or Down (step -1) in the filter box from recalled
 * filter `at` (-1: none, the text typed): the next one at and its text,
 * Down past the newest giving back `typed`; null when there is nothing
 * further that way. The first Up skips the newest when it is the text
 * typed (just used).
 */
export function recalled(recent, at, step, typed) {
  const same = at === -1 && step === 1 && recent[0] === String(typed).trim();
  const next = at + step + (same ? 1 : 0);
  if (next >= recent.length || next < -1) {
    return null;
  }
  return { at: next, filter: next === -1 ? typed : recent[next] };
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

/** T1682: the Recent dropdown's "Clear recent" item's value (no filter can be it). */
export const CLEAR_RECENT = "\u0000clear";

/**
 * T1682: the Recent dropdown's items for the recent filters `recent`
 * (newest first): a "Recent" heading, each filter, then "Clear recent";
 * only the heading when there are none.
 */
export function recentOptions(recent) {
  const items = (Array.isArray(recent) ? recent : []).filter((f) => typeof f === "string" && f !== "");
  return [
    { value: "", label: "Recent" },
    ...items.map((f) => ({ value: f, label: f })),
    ...(items.length > 0 ? [{ value: CLEAR_RECENT, label: "Clear recent" }] : []),
  ];
}
