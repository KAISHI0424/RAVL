// T2837: the lines under the 3D view's colour scale that name its run.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import type { RunEvent } from "../commands/report";
import { runNotes, sameText } from "../panels/run-notes";
import type { RunCases } from "../tree/model";

const LSP = path.resolve(__dirname, "..", "..", "..", "..", "crates", "volar-lsp", "tests");
const cases = (name: string) =>
  JSON.parse(fs.readFileSync(path.join(LSP, "runcases", `${name}.json`), "utf8")) as RunCases;
const run = (title: string | null, n: number, options: object = {}): RunEvent => ({
  uri: "file:///w/a.avl",
  case: n,
  answer: { schema: 1, ok: true, result: { cases: [{ title }] }, error: null, stale: false },
  ...options,
});

test("a run case is named by its title, or by what tells it from the others", () => {
  assert.deepStrictEqual(runNotes(run("0 deg. bank", 1), cases("bd"), false), ["Run case 1: 0 deg. bank"]);
  assert.deepStrictEqual(runNotes(run("-unnamed-", 2), cases("vanilla"), false), ["Run case 2: beta 5"]);
  // Without a title, or the run cases, or that case among them: the number.
  assert.deepStrictEqual(runNotes(run("-unnamed-", 1), cases("testdes"), false), ["Run case 1"]);
  assert.deepStrictEqual(runNotes(run("-unnamed-", 2), undefined, false), ["Run case 2"]);
  assert.deepStrictEqual(runNotes(run(null, 9), cases("vanilla"), false), ["Run case 9"]);
  assert.deepStrictEqual(runNotes({ ...run("", 1), answer: null }, undefined, false), ["Run case 1"]);
  // A title and more: both.
  const alike = { ...cases("vanilla") };
  assert.deepStrictEqual(runNotes(run(" Cruise ", 3), alike, false), ["Run case 3: Cruise, beta 10"]);
});

test("a trimmed run and a changed file say so", () => {
  const changed = "The file has changed since this run";
  assert.deepStrictEqual(runNotes(run("Cruise", 1, { trimCl: 0.5 }), undefined, false), [
    "Run case 1: Cruise",
    "trimmed to CL 0.5",
  ]);
  assert.deepStrictEqual(
    runNotes(run("", 1, { trimVelocity: 20, zeroMoments: { cm: ["elevator"] } }), undefined, true).slice(1),
    ["trimmed to level flight at V 20, elevator to Cm = 0", changed],
  );
  assert.deepStrictEqual(runNotes(run("Cruise", 1), undefined, true), ["Run case 1: Cruise", changed]);
});

test("line ends and a byte order mark don't change a file", () => {
  assert.ok(sameText("a\r\nb\r\n", "a\nb\n"));
  assert.ok(sameText("\ufeffa\n", "a\n"));
  assert.ok(sameText("", ""));
  assert.ok(!sameText("a\n", "a"));
  assert.ok(!sameText("a 1.0\n", "a 1.00\n"));
});
