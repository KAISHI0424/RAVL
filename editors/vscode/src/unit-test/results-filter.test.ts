// T1643: the results panel's row filter (media/results-filter.js) and the
// filter box's saved state (media/results-state.js).

import * as assert from "assert";
import * as path from "path";
import { test } from "node:test";
import { pathToFileURL } from "url";

const ROOT = path.resolve(__dirname, "..", "..");
const media = async <T>(name: string) => (await import(pathToFileURL(path.join(ROOT, "media", name)).href)) as T;

interface Filter {
  normalizedFilter(f: unknown): string;
  rowShown(filter: string, title: string, name: string): boolean;
  shownRows(filter: string, t: { title: string; rows: string[][] }): number[];
  markedParts(name: string, filter: string | undefined): { text: string; match: boolean }[];
  stripes(count: number, shown: number[]): boolean[];
  nextHeading(shown: boolean[], at: number, step: number): number;
}
interface State {
  stateOf(r: unknown, filter?: string): unknown;
  restoredFilter(state: unknown): string;
}

const NAMES = ["CL", "Cl'", "CLa", "Cla", "Cma", "CDff", "Clp", "Cnr", "e", "Xnp"];

test("rows named with the typed text, in any case", async () => {
  const f = await media<Filter>("results-filter.js");
  const shown = (filter: string) => NAMES.filter((n) => f.rowShown(filter, "ST", n));
  assert.deepStrictEqual(shown("Cl"), ["CL", "Cl'", "CLa", "Cla", "Clp"]);
  assert.deepStrictEqual(shown("cl"), shown("Cl"));
  assert.deepStrictEqual(shown("  CLA "), ["CLa", "Cla"]);
  assert.deepStrictEqual(shown("'"), ["Cl'"]);
  assert.deepStrictEqual(shown("np"), ["Xnp"]);
  assert.deepStrictEqual(shown("e"), ["e"]);
  assert.deepStrictEqual(shown("zz"), []);
  assert.deepStrictEqual(shown(""), NAMES);
  assert.deepStrictEqual(shown("   "), NAMES);
  // A table whose title holds the text keeps every row.
  assert.deepStrictEqual(
    NAMES.filter((n) => f.rowShown("deriv", "Stability derivatives (ST)", n)),
    NAMES,
  );
  assert.strictEqual(f.normalizedFilter(undefined), "");
  assert.strictEqual(f.normalizedFilter(" Cm "), "cm");
});

test("the rows of a table that show", async () => {
  const f = await media<Filter>("results-filter.js");
  const t = { title: "Forces and moments (FT)", rows: NAMES.map((n) => [n, "1.0"]) };
  assert.deepStrictEqual(f.shownRows("cl", t), [0, 1, 2, 3, 6]);
  assert.deepStrictEqual(f.shownRows("forces", t), [...NAMES.keys()]);
  assert.deepStrictEqual(f.shownRows("x", { title: "Empty", rows: [] }), []);
  assert.deepStrictEqual(f.shownRows("1.0", t), []);
});

test("the filter box's text is saved with the results", async () => {
  const s = await media<State>("results-state.js");
  const r = { heading: "h", stale: false, error: null, tables: [] };
  assert.deepStrictEqual(s.stateOf(r), { schema: 1, results: r });
  assert.deepStrictEqual(s.stateOf(r, "Cl"), { schema: 1, results: r, filter: "Cl" });
  assert.strictEqual(s.restoredFilter(s.stateOf(r, "Cl")), "Cl");
  assert.strictEqual(s.restoredFilter(s.stateOf(r)), "");
  assert.strictEqual(s.restoredFilter({ schema: 2, results: r, filter: "Cl" }), "");
  assert.strictEqual(s.restoredFilter({ schema: 1, results: r, filter: 3 }), "");
  assert.strictEqual(s.restoredFilter(undefined), "");
});

// T1650: the match marked in a row name, and stripes over the rows shown.
test("the matched text in a row name", async () => {
  const f = await media<Filter>("results-filter.js");
  const m = (name: string, filter?: string) =>
    f
      .markedParts(name, filter)
      .map((p) => (p.match ? `[${p.text}]` : p.text))
      .join("");
  assert.strictEqual(m("Cl'tot", "cl"), "[Cl]'tot");
  assert.strictEqual(m("Clb Cnr / Clr Cnb", " CL "), "[Cl]b Cnr / [Cl]r Cnb");
  assert.strictEqual(m("CLa", "a"), "CL[a]");
  assert.strictEqual(m("aaa", "aa"), "[aa]a");
  assert.strictEqual(m("Xnp", "zz"), "Xnp");
  assert.strictEqual(m("Xnp", ""), "Xnp");
  assert.strictEqual(m("Xnp"), "Xnp");
  assert.strictEqual(m("cl", "CL"), "[cl]");
  assert.deepStrictEqual(f.markedParts("", "x"), [{ text: "", match: false }]);
  assert.deepStrictEqual(f.markedParts("CL", "cl"), [{ text: "CL", match: true }]);
});

test("stripes alternate over the shown rows", async () => {
  const f = await media<Filter>("results-filter.js");
  assert.deepStrictEqual(f.stripes(4, [0, 1, 2, 3]), [true, false, true, false]);
  assert.deepStrictEqual(f.stripes(6, [1, 2, 4]), [false, true, false, false, true, false]);
  assert.deepStrictEqual(f.stripes(3, []), [false, false, false]);
  // bd's ST table under "Cl": its rows CL and Cl show, and stripe in turn.
  const st = {
    title: "Stability derivatives (ST)",
    rows: ["CL", "CY", "Cl", "Cm", "Cn"].map((n) => [n, "0"]),
  };
  const shown = f.shownRows("Cl", { ...st, title: "ST" });
  assert.deepStrictEqual(shown, [0, 2]);
  assert.deepStrictEqual(f.stripes(5, shown), [true, false, false, false, false]);
});

// T1652: Alt+Down and Alt+Up between the headings that show.
test("the next and previous heading", async () => {
  const f = await media<Filter>("results-filter.js");
  const all = [true, true, true, true];
  assert.strictEqual(f.nextHeading(all, -1, 1), 0);
  assert.strictEqual(f.nextHeading(all, -1, -1), 3);
  assert.strictEqual(f.nextHeading(all, 0, 1), 1);
  assert.strictEqual(f.nextHeading(all, 3, 1), 3, "stays at the last");
  assert.strictEqual(f.nextHeading(all, 0, -1), 0, "stays at the first");
  const some = [false, true, false, true, false];
  assert.strictEqual(f.nextHeading(some, -1, 1), 1);
  assert.strictEqual(f.nextHeading(some, 1, 1), 3);
  assert.strictEqual(f.nextHeading(some, 2, -1), 1, "from a hidden heading");
  assert.strictEqual(f.nextHeading(some, 4, -1), 3);
  assert.strictEqual(f.nextHeading(some, 3, 1), 3);
  assert.strictEqual(f.nextHeading([false, false], -1, 1), -1);
  assert.strictEqual(f.nextHeading([], 0, -1), -1);
});
