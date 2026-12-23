// T518: the status bar text for the volar/model snapshots of
// crates/volar-lsp/tests/model/ and for a file with an error.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import type { Model } from "../tree/model";
import { progressText, statusText } from "../status/text";

const SNAPS = path.resolve(__dirname, "..", "..", "..", "..", "crates", "volar-lsp", "tests", "model");

function load(name: string): Model {
  return JSON.parse(fs.readFileSync(path.join(SNAPS, `${name}.json`), "utf8")) as Model;
}

test("vanilla.avl", () => {
  assert.deepStrictEqual(statusText(load("vanilla.avl")), {
    text: "$(symbol-structure) 3 surfaces (5 with images), 0 bodies, 41 strips",
    tooltip:
      "Plane Vanilla: 294 vortices, 4 controls, 0 design variables. Counts include YDUPLICATE copies, as AVL counts them.",
  });
});

test("bd.avl and testdes.avl", () => {
  assert.strictEqual(statusText(load("bd.avl"))?.text, "$(symbol-structure) 3 surfaces (5 with images), 1 body, 83 strips");
  assert.strictEqual(statusText(load("testdes.avl"))?.text, "$(symbol-structure) 1 surface, 0 bodies, 16 strips");
  assert.ok(statusText(load("testdes.avl"))?.tooltip.includes("5 design variables"));
});

test("warnings and errors", () => {
  const base = load("vanilla.avl");
  const warned: Model = { ...base, warnings: 2 };
  assert.strictEqual(statusText(warned)?.text, "$(symbol-structure) 3 surfaces (5 with images), 0 bodies, 41 strips $(warning) 2");
  assert.ok(statusText(warned)?.tooltip.includes(", 2 warnings."));
  const broken: Model = {
    ...base,
    status: "error",
    summary: null,
    header: null,
    warnings: 0,
    error: { line: 2, column: 5, message: "expected a number, found 'x'" },
  };
  assert.deepStrictEqual(statusText(broken), {
    text: "$(error) VOLAR: error on line 3",
    tooltip: "expected a number, found 'x'",
  });
  assert.strictEqual(statusText(undefined), undefined);
});

test("T1813: the status bar text while cases run", () => {
  assert.deepStrictEqual(progressText(2, 5, "vanilla.avl"), {
    text: "$(sync~spin) VOLAR: case 2 of 5",
    tooltip: "Running the cases of vanilla.avl; click to stop",
  });
});

test("T1822: the tooltip names the cases waiting their turn", () => {
  const tip = (w: number[]) => progressText(2, 5, "vanilla.avl", w).tooltip;
  assert.strictEqual(tip([]), "Running the cases of vanilla.avl; click to stop");
  assert.strictEqual(tip([4]), "Running the cases of vanilla.avl; then case 4; click to stop");
  assert.strictEqual(tip([4, 3]), "Running the cases of vanilla.avl; then cases 4 and 3; click to stop");
  assert.strictEqual(tip([4, 3, 4]), "Running the cases of vanilla.avl; then cases 4, 3 and 4; click to stop");
  assert.strictEqual(progressText(2, 5, "vanilla.avl", [4]).text, "$(sync~spin) VOLAR: case 2 of 5");
});
