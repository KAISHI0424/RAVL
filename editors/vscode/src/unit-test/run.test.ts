// T119: the output channel's report of a `ravl/run` answer.

import * as assert from "assert";
import { test } from "node:test";
import { runReport } from "../commands/report";

test("a solved case: header, then the JSON", () => {
  assert.deepStrictEqual(
    runReport("vanilla.avl", 2, {
      schema: 1,
      ok: true,
      result: { a: 1 },
      error: null,
      stale: false,
    }),
    ["vanilla.avl, run case 2: solved", '{\n  "a": 1\n}'],
  );
});

test("a failed, stale case: the note and the error", () => {
  assert.deepStrictEqual(
    runReport("v.avl", 9, {
      schema: 1,
      ok: false,
      result: null,
      error: "run case 9 does not exist",
      stale: true,
    }),
    [
      "v.avl, run case 9: failed",
      "Note: the editor has unsaved changes; the saved file was solved.",
      "run case 9 does not exist",
    ],
  );
});

test("no answer", () => {
  assert.deepStrictEqual(runReport("x.avl", 1, null), [
    "x.avl, run case 1: the server gave no answer (is the file an .avl file on disk?)",
  ]);
});
