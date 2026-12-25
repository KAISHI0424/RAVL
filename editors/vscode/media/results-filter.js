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
// T1655: a condition on any column (`>0.5`); T1661: on one column, its
// heading written against the sign (`alpha>0.5`).
const CONDITIONS = new RegExp(`(?:^|\\s)(?:([a-z][\\w'/.]*)(>=|<=|>|<)|(>=|<=|>|<))\\s*(${NUMBER})(?=\\s|$)`, "gi");
/** T1666: the most conditions a filter holds; later ones stay in its name part. */
export const MAX_CONDITIONS = 4;

/**
 * T1655: `filter` split into its name part (as `normalizedFilter` gives it)
 * and its value condition `{op, bound, column}` (`>0.5`, `<= -1e-3`;
 * T1661: `alpha>0.5`, column "alpha", else column null), or null without
 * one. Text that isn't a condition (`>x`, `>`, `=1`) stays in the name
 * part. T1666: `values` lists every condition in the order typed (up to
 * MAX_CONDITIONS), `value` is the first.
 */
export function parsedFilter(filter) {
  const text = String(filter ?? "");
  const values = [];
  let rest = "";
  let at = 0;
  let extra = 0;
  for (const m of text.matchAll(CONDITIONS)) {
    if (values.length === MAX_CONDITIONS) {
      extra += 1;
      continue;
    }
    values.push(
      m[1] === undefined
        ? { op: m[3], bound: Number(m[4]), column: null }
        : { op: m[2], bound: Number(m[4]), column: m[1].toLowerCase() },
    );
    rest += ` ${text.slice(at, m.index)}`;
    at = m.index + m[0].length;
  }
  rest += ` ${text.slice(at)}`;
  const name = normalizedFilter(rest.replace(/\s+/g, " "));
  // T1667: `extra` counts the conditions past MAX_CONDITIONS (left as text).
  return { name: values.length === 0 ? normalizedFilter(text) : name, value: values[0] ?? null, values, extra };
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
  // T1666: the first condition whose column no table has.
  const missing = parsedFilter(filter).values.find(
    (v) => v.column !== null && !tables.some((t) => conditionColumn(v, t.columns) > 0),
  );
  return missing?.column ?? null;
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
 * T1666: with several conditions, the row meets them all.
 */
export function rowShown(filter, title, name, cells = [], columns = []) {
  const { name: f, values } = parsedFilter(filter);
  const named = f === "" || String(title).toLowerCase().includes(f) || String(name).toLowerCase().includes(f);
  // T1661: a column's condition tests that column only (of `columns`, the
  // table's headings); T1666: the row meets every condition.
  return (
    named &&
    values.every((value) => {
      const j = conditionColumn(value, columns);
      return j === 0 ? cells.slice(1).some((c) => cellPast(c, value)) : j > 0 && cellPast(cells[j], value);
    })
  );
}

/** The indices of the rows of table `t` ({title, columns, rows}) that show under `filter`. */
export function shownRows(filter, t) {
  return t.rows.flatMap((row, i) => (rowShown(filter, t.title, row[0] ?? "", row, t.columns) ? [i] : []));
}

/**
 * T2974: the indices of the rows of table `t` that differ from the run it
 * is compared with: those with a change beside a number (`diffs`) and those
 * it can't give one for (`unlike`: a row only this run has, other text).
 * A number that changed by less than its last digit shown is no change.
 */
export function changedRows(t) {
  const unlike = new Set(t.unlike ?? []);
  return t.rows.flatMap((_, i) =>
    unlike.has(i) || (t.diffs?.[i] ?? []).some((d) => typeof d === "string" && d !== "") ? [i] : [],
  );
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

/**
 * T1661, T1667: the note under the filter box for `filter` over `tables`:
 * a column no table has, or conditions past MAX_CONDITIONS; "" for none.
 */
export function filterNote(filter, tables) {
  const unknown = unknownColumn(filter, tables);
  if (unknown !== null) {
    return `No table has a column "${unknown}".`;
  }
  const { extra } = parsedFilter(filter);
  return extra > 0
    ? `Only the first ${MAX_CONDITIONS} conditions are used; ${extra === 1 ? "the next one is" : `the next ${extra} are`} read as text.`
    : "";
}

/**
 * T1669: the table heading at the top of the view, from the headings' tops
 * relative to the view's top edge (`tops`, in page order): the last one at
 * or above the edge (its table fills the top of the view), or -1 when the
 * first is still below it (the view is at the start of the page).
 */
export function topHeading(tops) {
  let at = -1;
  tops.forEach((t, i) => {
    if (t <= 1) {
      at = i;
    }
  });
  return at;
}

/**
 * T1672: the table a redraw keeps at the top of the view: `title` when the
 * new tables (`after`, titles) still have it, else the nearest one before
 * it in the old order (`before`) that they have, else null (the page's
 * start).
 */
export function nearestTitle(title, before, after) {
  if (title === null || title === undefined) {
    return null;
  }
  if (after.includes(title)) {
    return title;
  }
  for (let i = before.indexOf(title) - 1; i >= 0; i--) {
    if (after.includes(before[i])) {
      return before[i];
    }
  }
  return null;
}

/**
 * T1681: the table a redraw keeps at the top, remembering one T1672 moved
 * away from: `top` is the table at the top before (null at the start),
 * `heading` the results' heading, `displaced` the last move ({from, to,
 * heading}, or null), `before` and `after` the old and new titles. When
 * the view still shows the table moved to, the results are of the same
 * case and the table moved away from is back, that table is kept again.
 * Returns the title to keep (or null) and the move to remember.
 */
export function keptTitle(top, heading, displaced, before, after) {
  if (
    top !== null &&
    displaced !== null &&
    displaced.heading === heading &&
    top === displaced.to &&
    after.includes(displaced.from)
  ) {
    return { keep: displaced.from, displaced: null };
  }
  const keep = nearestTitle(top, before, after);
  if (keep !== null && keep !== top) {
    return { keep, displaced: { from: top, to: keep, heading } };
  }
  // Still showing the table moved to (no scroll): keep remembering the move.
  const still = displaced !== null && displaced.heading === heading && top === displaced.to;
  return { keep, displaced: still ? displaced : null };
}

/**
 * T1726: the order (indices into `rows`) that sorts a table by column
 * `column`'s numbers, ascending or (`descending`) descending; rows whose
 * cell is no number (a failed case) come last, and ties keep their order.
 */
export function sortOrder(rows, column, descending) {
  const value = (row) => {
    const cell = String(row[column] ?? "").trim();
    const v = cell === "" ? NaN : Number(cell);
    return Number.isFinite(v) ? v : null;
  };
  return rows
    .map((row, i) => ({ i, v: value(row) }))
    .sort((a, b) => {
      if (a.v === null || b.v === null) {
        return a.v === null && b.v === null ? a.i - b.i : a.v === null ? 1 : -1;
      }
      return (descending ? b.v - a.v : a.v - b.v) || a.i - b.i;
    })
    .map((x) => x.i);
}

/**
 * T1727: which of the `columns` columns of `rows` hold text: a column
 * aligns left when any cell is neither blank nor a number (JSON's "NaN"
 * and "Infinity" count as numbers, and so (T2834) does the "-" of a missing
 * value beside a number; a column of "-" alone stays text).
 */
export function textColumns(rows, columns) {
  const kind = (cell) => {
    const c = String(cell ?? "").trim();
    if (c === "" || c === "-") {
      return c;
    }
    return /^[+-]?(NaN|Infinity)$/.test(c) || Number.isFinite(Number(c)) ? "number" : "text";
  };
  return Array.from({ length: columns }, (_, j) => {
    const kinds = new Set(rows.map((row) => kind(row[j])));
    return kinds.has("text") || (kinds.has("-") && !kinds.has("number"));
  });
}
