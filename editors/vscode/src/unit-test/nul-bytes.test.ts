// T2840: the NUL bytes AVL leaves in `.run` files.
import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import { nulRuns } from "../nul-bytes";

const RUNS = path.resolve(__dirname, "..", "..", "..", "..", "reference", "avl-3.52", "runs");

test("T2840: each run of NUL bytes, by line and character", () => {
  assert.deepStrictEqual(nulRuns(""), []);
  assert.deepStrictEqual(nulRuns("alpha = 1\nbeta = 2\n"), []);
  assert.deepStrictEqual(nulRuns("\0"), [{ line: 0, start: 0, end: 1 }]);
  assert.deepStrictEqual(nulRuns("a\0\0b\0\n\nc\0"), [
    { line: 0, start: 1, end: 3 },
    { line: 0, start: 4, end: 5 },
    { line: 2, start: 1, end: 2 },
  ]);
  // The same places whatever ends the lines.
  for (const eol of ["\r\n", "\r"]) {
    assert.deepStrictEqual(nulRuns(["x", "y\0\0", "\0z"].join(eol)), nulRuns("x\ny\0\0\n\0z"));
  }
});

test("T2840: vanilla.run's 4800 NUL bytes, after each parameter, and no other sample's", () => {
  const text = fs.readFileSync(path.join(RUNS, "vanilla.run"), "latin1");
  const lines = text.split(/\r\n|\n/);
  const runs = nulRuns(text);
  assert.strictEqual(
    runs.reduce((n, r) => n + r.end - r.start, 0),
    4800,
  );
  for (const r of runs) {
    assert.match(lines[r.line].slice(0, r.start), / = /);
    // Nothing but the bytes is hidden.
    assert.match(lines[r.line].slice(r.start, r.end), /^\0+$/);
  }
  for (const f of fs.readdirSync(RUNS).filter((n) => n.endsWith(".run") && n !== "vanilla.run")) {
    assert.deepStrictEqual(nulRuns(fs.readFileSync(path.join(RUNS, f), "latin1")), [], f);
  }
});
