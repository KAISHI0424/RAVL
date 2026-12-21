// The results panel's row filter (T1643): which table rows a typed filter
// keeps. Pure, tested in src/unit-test/results-filter.test.ts.

/** The filter as compared: trimmed and lower case. */
export function normalizedFilter(filter) {
  return String(filter ?? "")
    .trim()
    .toLowerCase();
}

/**
 * Whether a row named `name` (its first cell) of the table titled `title`
 * shows under `filter`: every row when the filter is blank or the title
 * holds it, else the rows whose name holds it (case-insensitive).
 */
export function rowShown(filter, title, name) {
  const f = normalizedFilter(filter);
  return f === "" || String(title).toLowerCase().includes(f) || String(name).toLowerCase().includes(f);
}

/** The indices of the rows of table `t` ({title, rows}) that show under `filter`. */
export function shownRows(filter, t) {
  return t.rows.flatMap((row, i) => (rowShown(filter, t.title, row[0] ?? "") ? [i] : []));
}
