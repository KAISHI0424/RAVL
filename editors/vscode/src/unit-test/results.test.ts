// T120: the results panel's tables for the b737 and bd `ravl/run` answers
// (crates/ravl-lsp/tests/run/*.json, checked against `ravl solve --json`
// and `ravl derivs --json` in crates/ravl-cli/tests/lsp_run.rs).

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import type { RunAnswer } from "../commands/report";
import { MODES_TABLE, avlNumber, modeLabel, resultTables, type Results } from "../panels/results-tables";

const FIXTURES = path.resolve(__dirname, "..", "..", "..", "..", "crates", "ravl-lsp", "tests", "run");

function load(name: string): RunAnswer {
  return JSON.parse(fs.readFileSync(path.join(FIXTURES, `${name}.json`), "utf8")) as RunAnswer;
}

/** The tables as text: a title line, then one line per row, cells joined by " | ". */
export function dumpResults(r: Results): string {
  return [
    r.heading,
    ...r.tables.flatMap((t) => [`## ${t.title}`, t.columns.join(" | "), ...t.rows.map((row) => row.join(" | "))]),
  ].join("\n");
}

const want = (name: string) =>
  fs
    .readFileSync(path.join(__dirname, "..", "..", "src", "unit-test", "results", `${name}.txt`), "utf8")
    .replace(/\r\n/g, "\n");

test("b737 tables, exact", () => {
  const r = resultTables(load("b737"), 1);
  assert.strictEqual(dumpResults(r) + "\n", want("b737"));
  assert.strictEqual(r.error, null);
  assert.strictEqual(r.stale, false);
});

test("bd tables, exact", () => {
  assert.strictEqual(dumpResults(resultTables(load("bd"), 1)) + "\n", want("bd"));
});

test("AVL's F format", () => {
  assert.strictEqual(avlNumber(1.16647, 5), "1.16647");
  assert.strictEqual(avlNumber(-1.6e-17, 5), "-0.00000");
  assert.strictEqual(avlNumber(-0, 5), "-0.00000");
  assert.strictEqual(avlNumber(0, 6), "0.000000");
  assert.strictEqual(avlNumber(4.770992030640923, 6), "4.770992");
  assert.strictEqual(avlNumber(-20.20423635781008, 6), "-20.204236");
  assert.strictEqual(avlNumber("NaN", 5), "NaN");
  assert.strictEqual(avlNumber(null, 5), "");
});

test("a failed run: the error, no tables; no derivatives: FT tables only", () => {
  const r = resultTables({ schema: 1, ok: false, result: null, error: "ravl solve: x", stale: true }, 9);
  assert.deepStrictEqual(r, { heading: "run case 9", tables: [], error: "ravl solve: x", stale: true });
  const b = load("b737");
  const only = resultTables({ ...b, derivatives: null }, 1);
  assert.deepStrictEqual(
    only.tables.map((t) => t.title),
    ["Reference", "Flight state", "Control deflections", "Forces and moments (FT)"],
  );
});

// T1629: bd case 1's modes (crates/ravl-lsp/tests/run/bd-modes.json, checked
// against `ravl modes --json` in crates/ravl-cli/tests/lsp_run.rs) after its
// FT and ST tables, as `ravl modes --table` names and orders them.
test("bd modes table, exact", () => {
  const a = { ...load("bd"), ...(load("bd-modes") as unknown as object) } as RunAnswer;
  const r = resultTables(a, 1);
  assert.strictEqual(r.tables[r.tables.length - 1].title, MODES_TABLE);
  assert.strictEqual(dumpResults(r) + "\n", want("bd") + want("bd-modes"));
  const only = resultTables({ schema: 1, ok: true, result: null, error: null, stale: false, modes: { cases: [] } }, 1);
  assert.deepStrictEqual(only.tables, []);
});

test("mode names", () => {
  assert.deepStrictEqual(["short_period", "phugoid", "dutch_roll", "roll", "spiral", "heave_like", 3].map(modeLabel), [
    "short period",
    "phugoid",
    "Dutch roll",
    "roll",
    "spiral",
    "heave like",
    "3",
  ]);
});
