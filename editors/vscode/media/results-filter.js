// The results panel's row filter (T1643): which table rows a typed filter
// keeps. Pure, tested in src/unit-test/results-filter.test.ts.

/** The filter as compared: trimmed and lower case. */
export function normalizedFilter(filter) {
  return String(filter ?? "")
    .trim()
    .toLowerCase();
}

// T1655: a number as the tables print it (AVL's F format or 6 significant digits).
const NUMBER = "[+-]?(?:\\d+\\.?\\d*|\\.\\d+)(?:e[+-]?\\d+)?";
const IS_NUMBER = new RegExp(`^${NUMBER}$`, "i");
const CONDITION = new RegExp(`(?:^|\\s)(>=|<=|>|<)\\s*(${NUMBER})(?=\\s|$)`, "i");

/**
 * T1655: `filter` split into its name part (as `normalizedFilter` gives it)
 * and its value condition `{op, bound}` (`>0.5`, `<= -1e-3`; the first one
 * typed), or null without one. Text that isn't a condition (`>x`, `>`,
 * `=1`) stays in the name part.
 */
export function parsedFilter(filter) {
  const text = String(filter ?? "");
  const m = CONDITION.exec(text);
  if (m === null) {
    return { name: normalizedFilter(text), value: null };
  }
  const rest = `${text.slice(0, m.index).trimEnd()} ${text.slice(m.index + m[0].length).trimStart()}`;
  return { name: normalizedFilter(rest), value: { op: m[1], bound: Number(m[2]) } };
}

/** T1655: whether table cell `cell` is a number past condition `value` ({op, bound}). */
export function cellPast(cell, value) {
  const text = String(cell ?? "").trim();
  if (!IS_NUMBER.test(text)) {
    return false;
  }
  const v = Number(text);
  switch (value.op) {
    case ">":
      return v > value.bound;
    case ">=":
      return v >= value.bound;
    case "<":
      return v < value.bound;
    default:
      return v <= value.bound;
  }
}

/**
 * Whether a row named `name` (its first cell) of the table titled `title`
 * shows under `filter`: every row when the filter is blank or the title
 * holds it, else the rows whose name holds it (case-insensitive).
 * T1655: with a value condition, only those of them with a number past it
 * among their other cells `cells` (the whole row; its first cell is the name).
 */
export function rowShown(filter, title, name, cells = []) {
  const { name: f, value } = parsedFilter(filter);
  const named = f === "" || String(title).toLowerCase().includes(f) || String(name).toLowerCase().includes(f);
  return named && (value === null || cells.slice(1).some((c) => cellPast(c, value)));
}

/** The indices of the rows of table `t` ({title, rows}) that show under `filter`. */
export function shownRows(filter, t) {
  return t.rows.flatMap((row, i) => (rowShown(filter, t.title, row[0] ?? "", row) ? [i] : []));
}

/**
 * T1650: row `name` cut into the parts the filter matches and the rest,
 * as [{text, match}], every case-insensitive match (left to right, not
 * overlapping); one unmatched part when the filter is blank or absent.
 */
export function markedParts(name, filter) {
  const text = String(name);
  // T1655: only the name part of the filter is marked.
  const f = parsedFilter(filter).name;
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

/**
 * T1658: the heading Home (`last` false) or End (true) moves to: the first
 * or last of the headings whose flag in `shown` is set; -1 when none shows.
 */
export function edgeHeading(shown, last) {
  return nextHeading(shown, -1, last ? -1 : 1);
}
