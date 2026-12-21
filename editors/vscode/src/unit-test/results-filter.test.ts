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
