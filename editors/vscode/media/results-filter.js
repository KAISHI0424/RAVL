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

/**
 * T1650: row `name` cut into the parts the filter matches and the rest,
 * as [{text, match}], every case-insensitive match (left to right, not
 * overlapping); one unmatched part when the filter is blank or absent.
 */
export function markedParts(name, filter) {
  const text = String(name);
  const f = normalizedFilter(filter);
  if (f === "") {
    return [{ text, match: false }];
  }
  const lower = text.toLowerCase();
  const parts = [];
  let at = 0;
  for (let i = lower.indexOf(f); i !== -1; i = lower.indexOf(f, at)) {
    if (i > at) {
      parts.push({ text: text.slice(at, i), match: false });
    }
    parts.push({ text: text.slice(i, i + f.length), match: true });
    at = i + f.length;
  }
  if (at < text.length || parts.length === 0) {
    parts.push({ text: text.slice(at), match: false });
  }
  return parts;
}

/**
 * T1650: which of a table's `count` rows get the stripe when only the rows
 * in `shown` (indices) show: every other shown row, from the first.
 */
export function stripes(count, shown) {
  const keep = new Set(shown);
  let k = 0;
  return Array.from({ length: count }, (_, i) => keep.has(i) && k++ % 2 === 0);
}

/**
 * T1652: the heading Alt+Down (`step` 1) or Alt+Up (-1) moves to from
 * heading `at` (an index into `shown`, the flags of the headings that
 * show, or -1 for none): the next or previous one that shows, staying at
 * the last or first; -1 when none shows.
 */
export function nextHeading(shown, at, step) {
  const indices = shown.flatMap((s, i) => (s ? [i] : []));
  if (indices.length === 0) {
    return -1;
  }
  if (at < 0) {
    return step > 0 ? indices[0] : indices[indices.length - 1];
  }
  const later = indices.filter((i) => (step > 0 ? i > at : i < at));
  if (later.length === 0) {
    return step > 0 ? indices[indices.length - 1] : indices[0];
  }
  return step > 0 ? later[0] : later[later.length - 1];
}
