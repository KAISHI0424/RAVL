// T1763: the RAVL Model tree's Sweeps node: which sweep files name a
// model, and the node built from them.

import * as assert from "assert";
import { test } from "node:test";
import { sweepDescription, sweepItemFile, sweepModel, sweepsModel } from "../tree/sweeps";
import { sweepsNode } from "../tree/nodes";

test("T1763: the model key of a sweep file", () => {
  assert.strictEqual(sweepModel('[sweep]\nmodel = "vanilla.avl"\n'), "vanilla.avl");
  assert.strictEqual(sweepModel("# c\n[sweep]\r\nmodel='sub/b737.avl' # x\r\n"), "sub/b737.avl");
  assert.strictEqual(sweepModel('[sweep]\nmodel = "a\\\\b.avl"\n'), "a\\b.avl");
  assert.strictEqual(sweepModel('[[parameter]]\nmodel = "x.avl"\n[sweep]\ncase = 1\n'), undefined);
  assert.strictEqual(sweepModel("[sweep]\nmodels = 'x'\n"), undefined);
  assert.strictEqual(sweepModel(""), undefined);
});

test("T1763: which sweep files sweep a model", () => {
  const avl = "/w/planes/vanilla.avl";
  const text = (m: string) => `[sweep]\nmodel = ${JSON.stringify(m)}\n`;
  assert.strictEqual(sweepsModel("/w/planes/a.sweep.toml", text("vanilla.avl"), avl, false), true);
  assert.strictEqual(sweepsModel("/w/sweeps/a.sweep.toml", text("../planes/vanilla.avl"), avl, false), true);
  assert.strictEqual(sweepsModel("/w/x/a.sweep.toml", text("/w/planes/vanilla.avl"), avl, false), true);
  assert.strictEqual(sweepsModel("/w/planes/a.sweep.toml", text("vanilla.AVL"), avl, false), true);
  assert.strictEqual(sweepsModel("/w/planes/a.sweep.toml", text("Vanilla.avl"), avl, false), false);
  assert.strictEqual(sweepsModel("/w/planes/a.sweep.toml", text("b737.avl"), avl, false), false);
  assert.strictEqual(sweepsModel("/w/planes/a.sweep.toml", "[sweep]\n", avl, false), false);
  const win = "C:\\w\\planes\\vanilla.avl";
  assert.strictEqual(sweepsModel("c:\\W\\planes\\a.sweep.toml", text("Vanilla.avl"), win, true), true);
  assert.strictEqual(sweepsModel("C:\\w\\planes\\a.sweep.toml", text("sub/../vanilla.avl"), win, true), true);
  assert.strictEqual(sweepsModel("D:\\w\\planes\\a.sweep.toml", text("vanilla.avl"), win, true), false);
});

test("T1763: the Sweeps node", () => {
  assert.deepStrictEqual(sweepsNode(["/w/planes/alpha.sweep.toml", "/w/planes/chord.sweep.toml"]), {
    id: "sweeps",
    label: "Sweeps (2)",
    tooltip: "The sweep files beside the .avl file that sweep it",
    icon: "graph-line",
    children: [
      {
        id: "sweeps/alpha.sweep.toml",
        label: "alpha.sweep.toml",
        tooltip: "/w/planes/alpha.sweep.toml",
        icon: "list-tree",
        command: "ravl.openSweepEditor",
        commandUri: "/w/planes/alpha.sweep.toml",
        children: [],
      },
      {
        id: "sweeps/chord.sweep.toml",
        label: "chord.sweep.toml",
        tooltip: "/w/planes/chord.sweep.toml",
        icon: "list-tree",
        command: "ravl.openSweepEditor",
        commandUri: "/w/planes/chord.sweep.toml",
        children: [],
      },
    ],
  });
});

test("T1764: Run Sweep takes a Sweeps tree item's file", () => {
  const node = sweepsNode(["/w/planes/alpha.sweep.toml"]).children[0];
  assert.strictEqual(sweepItemFile(node), "/w/planes/alpha.sweep.toml");
  assert.strictEqual(sweepItemFile(sweepsNode([])), undefined, "the Sweeps node itself");
  assert.strictEqual(sweepItemFile({ id: "config", commandUri: "/x" }), undefined);
  assert.strictEqual(sweepItemFile("/w/a.sweep.toml"), undefined);
  assert.strictEqual(sweepItemFile(null), undefined);
});

test("T1766: a Sweeps item's description", () => {
  const ok = { schema: 1, error: null, sweep: { sampling: { kind: "factorial" } }, points: 8 };
  assert.deepStrictEqual(sweepDescription(ok), { text: "8 points, factorial", error: false });
  assert.deepStrictEqual(sweepDescription({ ...ok, points: 1, sweep: { sampling: { kind: "lhs" } } }), {
    text: "1 point, lhs",
    error: false,
  });
  assert.deepStrictEqual(sweepDescription({ ...ok, points: null }), {
    text: "too many points, factorial",
    error: false,
  });
  assert.deepStrictEqual(sweepDescription({ schema: 1, error: { line: 2, message: "x" }, sweep: null }), {
    text: "does not parse",
    error: true,
  });
  assert.strictEqual(sweepDescription(null), undefined);
  const node = sweepsNode(
    ["/w/a.sweep.toml", "/w/b.sweep.toml", "/w/c.sweep.toml"],
    new Map([
      ["/w/a.sweep.toml", { text: "8 points, factorial", error: false }],
      ["/w/b.sweep.toml", { text: "does not parse", error: true }],
    ]),
  );
  assert.deepStrictEqual(
    node.children.map((n) => [n.label, n.description, n.icon, n.error]),
    [
      ["a.sweep.toml", "8 points, factorial", "list-tree", undefined],
      ["b.sweep.toml", "does not parse", "error", true],
      ["c.sweep.toml", undefined, "list-tree", undefined],
    ],
  );
});

test("T1782: a written CSV's counts follow the point count", () => {
  const ok = { error: null, points: 6, sweep: { sampling: { kind: "factorial" }, csv: "out.csv" } };
  const summary = (solved: number, failed: number) => ({
    csv: "/w/out.csv",
    summary: { solved, failed, failed_rows: [], columns: [] },
    error: null,
  });
  assert.deepStrictEqual(sweepDescription(ok, summary(6, 0)), {
    text: "6 points, factorial; 6 solved, 0 failed",
    error: false,
  });
  assert.deepStrictEqual(sweepDescription(ok, summary(4, 2)), {
    text: "6 points, factorial; 4 solved, 2 failed",
    error: false,
  });
  const waiting = { csv: "/w/out.csv", summary: null, error: "out.csv is not written yet: run the sweep" };
  assert.deepStrictEqual(sweepDescription(ok, waiting), { text: "6 points, factorial", error: false });
  assert.deepStrictEqual(sweepDescription(ok, undefined), { text: "6 points, factorial", error: false });
  assert.deepStrictEqual(sweepDescription({ ...ok, error: { line: 1 } }, summary(1, 0)), {
    text: "does not parse",
    error: true,
  });
});
