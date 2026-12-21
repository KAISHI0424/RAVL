// T119: the output channel's report of a `ravl/run` answer.

import * as assert from "assert";
import { test } from "node:test";
import { runParams, runReport, trimTarget } from "../commands/report";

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

// T1629, T1630: the ravl/run parameters a run sends, exact.
test("ravl/run parameters for each kind of run", () => {
  const u = "file:///r/b737.avl";
  assert.deepStrictEqual(runParams(u, 1), { textDocument: { uri: u }, case: 1, derivatives: true });
  assert.deepStrictEqual(runParams(u, 2, { modes: true }), {
    textDocument: { uri: u },
    case: 2,
    derivatives: true,
    modes: true,
  });
  assert.deepStrictEqual(runParams(u, 1, { trimCl: 0.5 }), {
    textDocument: { uri: u },
    case: 1,
    derivatives: true,
    trimCl: 0.5,
  });
  assert.deepStrictEqual(runParams(u, 3, { trimCl: -0.25, modes: false }), {
    textDocument: { uri: u },
    case: 3,
    derivatives: true,
    trimCl: -0.25,
  });
  assert.deepStrictEqual(runParams(u, 1, { modes: false, trimCl: undefined }), runParams(u, 1));
});

test("Trim's typed target", () => {
  assert.deepStrictEqual(trimTarget("0.5"), { cl: 0.5 });
  assert.deepStrictEqual(trimTarget("  1.2e-1 "), { cl: 0.12 });
  assert.deepStrictEqual(trimTarget("-.3"), { cl: -0.3 });
  assert.deepStrictEqual(trimTarget("+2."), { cl: 2 });
  assert.deepStrictEqual(trimTarget(""), { cl: undefined });
  assert.deepStrictEqual(trimTarget("   "), { cl: undefined });
  const no = { error: "a number, such as 0.5, or blank for the run case's own constraints" };
  for (const t of ["abc", "0.5.1", "1e400", "Infinity", "NaN", "0x10", "1,5", "--1"]) {
    assert.deepStrictEqual(trimTarget(t), no, t);
  }
});
