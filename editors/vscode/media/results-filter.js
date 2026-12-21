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
// T1661: a column's condition, its heading written against the sign (`alpha>0.5`).
const COLUMN_CONDITION = new RegExp(`(?:^|\\s)([a-z][\\w'/.]*)(>=|<=|>|<)\\s*(${NUMBER})(?=\\s|$)`, "i");

/**
 * T1655: `filter` split into its name part (as `normalizedFilter` gives it)
 * and its value condition `{op, bound}` (`>0.5`, `<= -1e-3`; the first one
 * typed), or null without one. Text that isn't a condition (`>x`, `>`,
 * `=1`) stays in the name part.
 */
export function parsedFilter(filter) {
  const text = String(filter ?? "");
  // T1661: a column's condition (`alpha>0.5`) first, then any column's (`>0.5`).
  const c = COLUMN_CONDITION.exec(text);
  const m = c === null ? CONDITION.exec(text) : null;
  if (c === null && m === null) {
    return { name: normalizedFilter(text), value: null };
  }
  const hit = c ?? m;
  const rest = `${text.slice(0, hit.index).trimEnd()} ${text.slice(hit.index + hit[0].length).trimStart()}`;
  const value =
    c === null
      ? { op: m[1], bound: Number(m[2]), column: null }
      : { op: c[2], bound: Number(c[3]), column: c[1].toLowerCase() };
  return { name: normalizedFilter(rest), value };
}

/**
 * T1661: the column (index into `columns`, from 1: the first column holds
 * the row names) that condition `value` tests, -1 when the table has no
 * column of that heading; 0 for a condition on any column.
 */
export function conditionColumn(value, columns) {
  if (value?.column === null || value?.column === undefined) {
    return 0;
  }
  const j = (columns ?? []).findIndex((h, k) => k > 0 && String(h).toLowerCase() === value.column);
  return j;
}

/**
 * T1661: the column `filter`'s condition names when no table of `tables`
 * has a column of that heading (the panel says so), else null.
 */
export function unknownColumn(filter, tables) {
  const { value } = parsedFilter(filter);
  if (value === null || value.column === null) {
    return null;
  }
  return tables.some((t) => conditionColumn(value, t.columns) > 0) ? null : value.column;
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
 * T1661: `alpha>0.5` tests the column headed alpha (any case) only.
 */
export function rowShown(filter, title, name, cells = [], columns = []) {
  const { name: f, value } = parsedFilter(filter);
  const named = f === "" || String(title).toLowerCase().includes(f) || String(name).toLowerCase().includes(f);
  if (!named || value === null) {
    return named;
  }
  // T1661: a column's condition tests that column only (of `columns`, the table's headings).
  const j = conditionColumn(value, columns);
  return j === 0 ? cells.slice(1).some((c) => cellPast(c, value)) : j > 0 && cellPast(cells[j], value);
}

/** The indices of the rows of table `t` ({title, columns, rows}) that show under `filter`. */
export function shownRows(filter, t) {
  return t.rows.flatMap((row, i) => (rowShown(filter, t.title, row[0] ?? "", row, t.columns) ? [i] : []));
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
