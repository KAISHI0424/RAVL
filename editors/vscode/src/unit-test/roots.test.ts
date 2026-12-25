// T2845: the root locus plot (media/roots.js) against the hardcopies AVL
// itself made of it (tests/data/plots, T2841).
import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { pathToFileURL } from "url";
import { test } from "node:test";
import { avlPlot, type AvlLine } from "./avl-plot";

interface Axis {
  min: number;
  max: number;
  step: number;
}
interface Root {
  re: number;
  im: number;
  mode: number;
  name: string;
}
interface Case {
  case: number;
  parameters: (number | null)[];
  roots: Root[];
}
interface Module {
  PARAMETERS: [string, string, string][];
  axisAdjust2(min: number, max: number): Axis;
  rootCases(result: unknown, apart?: Record<string, string>): Case[];
  rootAxes(cases: Case[]): { x: Axis; y: Axis } | null;
  hertzAxis(y: Axis): Axis;
  caseColour(n: number): number;
  numbered(cases: Case[]): boolean;
}

const ROOT = path.resolve(__dirname, "..", "..");
const PLOTS = path.resolve(ROOT, "..", "..", "tests", "data", "plots");
const load = async (): Promise<Module> =>
  (await import(pathToFileURL(path.join(ROOT, "media", "roots.js")).href)) as Module;
const result = (sample: string): { cases: Record<string, unknown>[] } =>
  JSON.parse(fs.readFileSync(path.join(PLOTS, sample, "roots.json"), "utf8"));

/** The colours of run cases 1 to 8 in AVL's hardcopies. */
const COLOURS = ["235 0 0", "235 130 0", "235 200 0", "0 170 0", "0 195 205", "0 55 235", "145 0 235"];
// The plot's width of 1 in hardcopy units: SIZE, 9 in.
const WIDTH = 9 * 720;
const TOL = 1.5;

const middle = (l: AvlLine): [number, number] => {
  const at = (k: 0 | 1) => l.points.map((p) => p[k]);
  return [0, 1].map((k) => (Math.min(...at(k as 0)) + Math.max(...at(k as 0))) / 2) as [number, number];
};

for (const [sample, cases] of [
  ["plane", 1],
  ["bd", 7],
] as const) {
  test(`T2845: ${sample}'s root locus is AVL's`, async () => {
    const m = await load();
    const data = m.rootCases(result(sample));
    assert.deepStrictEqual(
      data.map((c) => c.case),
      Array.from({ length: cases }, (_, k) => k + 1),
    );
    const axes = m.rootAxes(data);
    assert.ok(axes);
    const { x, y } = axes;
    const hz = m.hertzAxis(y);
    const drawn = avlPlot(sample, "roots");
    // The first line is the grid's at omega = 0, from the left end.
    const [x0, y0] = drawn[0].points[0];
    // PLEMAP leaves room for the table: DYLAB = 2.3 * 0.55 CH a row.
    const room = 0.75 - 2.3 * 0.55 * 0.017 * (1.3 + cases);
    const scale = WIDTH * Math.min(1 / (x.max - x.min), room / (y.max - y.min));
    const at = (re: number, im: number) => [x0 + scale * (re - x.min), y0 + scale * (im - y.min)];
    const count = (a: Axis, step: number) => Math.round((a.max - a.min) / step);

    // The grid: dashed lines at every half step of both axes, both ends included.
    const grid = drawn.filter((l) => l.width === 0.25).map((l) => l.points);
    const flat = grid.filter(([a, b]) => a[1] === b[1]);
    const upright = grid.filter(([a, b]) => a[0] === b[0]);
    assert.strictEqual(flat.length, count(y, y.step / 2) + 1);
    assert.strictEqual(upright.length, count(x, x.step / 2) + 1);
    const sorted = (v: number[]) => [...v].sort((a, b) => a - b);
    sorted(flat.map(([a]) => a[1])).forEach((v, k) =>
      assert.ok(Math.abs(v - at(0, y.min + (k * y.step) / 2)[1]) <= TOL, `omega ${k}`),
    );
    sorted(upright.map(([a]) => a[0])).forEach((v, k) =>
      assert.ok(Math.abs(v - at(x.min + (k * x.step) / 2, 0)[0]) <= TOL, `sigma ${k}`),
    );

    // The ticks of the axis at the right, omega / 2 pi.
    const right = at(x.max, 0)[0];
    const ticks = drawn
      .filter((l) => l.width === 0.5 && l.dash === "" && l.points.length === 2)
      .map((l) => l.points)
      .filter(([a, b]) => a[1] === b[1] && Math.abs((a[0] + b[0]) / 2 - right) <= 15 && Math.abs(a[0] - b[0]) < 40);
    const want = Array.from({ length: count(hz, hz.step) + 1 }, (_, k) => hz.min + k * hz.step);
    assert.strictEqual(ticks.length, want.length, `${want}`);
    sorted(ticks.map(([a]) => a[1])).forEach((v, k) =>
      assert.ok(Math.abs(v - at(0, 2 * Math.PI * want[k])[1]) <= TOL, `Hz ${want[k]}`),
    );

    // The roots: one circle each in the case's colour, and none besides.
    const symbols = drawn.filter((l) => l.width === 1.25);
    assert.strictEqual(
      symbols.length,
      data.reduce((n, c) => n + c.roots.length, 0),
    );
    for (const c of data) {
      const own = symbols.filter((l) => l.colour === COLOURS[m.caseColour(c.case)]).map(middle);
      assert.strictEqual(own.length, c.roots.length, `case ${c.case}`);
      for (const r of c.roots) {
        const [px, py] = at(r.re, r.im);
        assert.ok(
          own.some(([u, v]) => Math.abs(u - px) <= TOL && Math.abs(v - py) <= TOL),
          `case ${c.case} ${r.re} ${r.im}: ${own.join("; ")} for ${px} ${py}`,
        );
      }
    }
    assert.strictEqual(m.numbered(data), cases > 1);
  });
}

test("T2845: the axes' rules: omega from 0, no absurd aspect, no step for round-off", async () => {
  const m = await load();
  const one = (roots: [number, number][]): Case[] => [
    { case: 1, parameters: [], roots: roots.map(([re, im], mode) => ({ re, im, mode, name: "" })) },
  ];
  const near = (a: Axis | undefined, b: number[]) => {
    assert.ok(a);
    [a.min, a.max, a.step].forEach((v, k) => assert.ok(Math.abs(v - b[k]) < 1e-9, `${JSON.stringify(a)} for ${b}`));
  };
  // Real roots only: omega spans two steps of sigma.
  const real = m.rootAxes(
    one([
      [-10, 0],
      [0, 0],
    ]),
  );
  near(real?.x, [-10, 0, 2]);
  near(real?.y, [0, 4, 1]);
  // Roots far up beside a short sigma: sigma spans two steps of omega.
  const tall = m.rootAxes(one([[-0.1, 10]]));
  near(tall?.y, [0, 10, 2]);
  assert.ok(tall && tall.x.max - tall.x.min >= 2 * tall.y.step - 1e-9);
  assert.strictEqual(
    m.rootAxes(
      one([
        [-10, 1],
        [1e-15, 0],
      ]),
    )?.x.max,
    0,
  );
  assert.strictEqual(m.rootAxes([]), null);
  near(m.axisAdjust2(0, 1.05), [0, 1.1, 0.1]);
  near(m.axisAdjust2(0, 2), [0, 2, 0.2]);
  near(m.axisAdjust2(3, 3), [3, 3, 0.1]);
  // Every tick of the Hz axis is inside the omega axis.
  for (const y of [
    { min: 0, max: 8, step: 2 },
    { min: 0, max: 0.1, step: 0.02 },
    { min: 5, max: 7, step: 0.5 },
  ]) {
    const h = m.hertzAxis(y);
    assert.ok(h.min * 2 * Math.PI >= y.min - 1e-9 && h.max * 2 * Math.PI <= y.max + 1e-9, JSON.stringify(h));
    assert.ok(h.max > h.min);
  }
  assert.deepStrictEqual([1, 2, 8, 9].map(m.caseColour), [0, 1, 7, 0]);
});

test("T2845: the cases' parameters and roots, and what is left out", async () => {
  const m = await load();
  const r = result("bd");
  const [, second] = m.rootCases(r);
  const c = r.cases[1] as { state: Record<string, number>; parameters: Record<string, number>; modes: Root[] };
  assert.deepStrictEqual(
    m.PARAMETERS.map(([name]) => name),
    ["alpha", "beta", "CL", "CDo", "bank", "V", "rho", "R turn", "X cg", "Z cg", "mass"],
  );
  assert.strictEqual(second.parameters[0], c.state.alpha);
  assert.strictEqual(second.parameters[4], 10);
  assert.strictEqual(second.parameters[10], c.state.mass);
  // A pair once, by its upper root; the index is the mode's in the answer.
  for (const root of second.roots) {
    assert.ok(root.im >= 0);
    assert.strictEqual(c.modes[root.mode].name, root.name);
  }
  assert.strictEqual(second.roots.length, 5);
  const small = m.rootCases({ cases: [{ case: 3, state: { alpha: 1e-9 }, modes: [{ re: -1, im: -5e-5 }] }] });
  assert.strictEqual(small[0].parameters[0], 0);
  assert.strictEqual(small[0].parameters[1], null);
  assert.strictEqual(small[0].roots.length, 1);
  // T2867: what tells the cases apart, by number.
  const named = m.rootCases(r, { 2: "beta 5" }) as (Case & { apart: string })[];
  assert.deepStrictEqual(
    named.map((x) => x.apart),
    ["", "beta 5", "", "", "", "", ""],
  );
  for (const bad of [
    null,
    {},
    { cases: "x" },
    { cases: [{ case: 1 }] },
    { cases: [{ modes: [{ re: "NaN", im: 0 }] }] },
  ]) {
    assert.deepStrictEqual(m.rootCases(bad), []);
  }
});

test("T2846: an eigenvalue file's roots over the plot are AVL's", async () => {
  const m = await load();
  const data = m.rootCases(result("plane"));
  const axes = m.rootAxes(data);
  assert.ok(axes);
  // The server's answer to that file (crates/volar-lsp/tests/run.rs checks it).
  const answer = JSON.parse(fs.readFileSync(path.join(PLOTS, "plane", "overlay.json"), "utf8"));
  assert.strictEqual(answer.error, null);
  const roots = answer.roots as { case: number; re: number; im: number }[];

  // AVL's plus signs: what its plot has more than the one without the file.
  const key = (l: AvlLine) => JSON.stringify(l);
  const without = new Set(avlPlot("plane", "roots").map(key));
  const drawn = avlPlot("plane", "roots-overlay");
  const strokes = drawn.filter((l) => !without.has(key(l)));
  const [x0, y0] = drawn[0].points[0];
  const room = 0.75 - 2.3 * 0.55 * 0.017 * (1.3 + 1);
  const { x, y } = axes;
  const scale = WIDTH * Math.min(1 / (x.max - x.min), room / (y.max - y.min));
  const own = strokes.map((l) => ({ at: middle(l), colour: l.colour }));
  const shown = roots.filter((r) => r.im >= -1e-4);
  assert.strictEqual(shown.length, roots.length - 1);
  const used = new Set<number>();
  for (const r of shown) {
    const [px, py] = [x0 + scale * (r.re - x.min), y0 + scale * (r.im - y.min)];
    const hits = own.flatMap((s, k) =>
      Math.abs(s.at[0] - px) <= TOL && Math.abs(s.at[1] - py) <= TOL && s.colour === COLOURS[m.caseColour(r.case)]
        ? [k]
        : [],
    );
    assert.ok(hits.length > 0, `case ${r.case} ${r.re} ${r.im}`);
    hits.forEach((k) => used.add(k));
  }
  assert.strictEqual(used.size, own.length, "and AVL draws none besides");
});
