// T2845: the root locus plot's drawing (media/roots-view.js): where its
// roots, ticks and labels are in pixels, and its texts.

import * as assert from "node:assert";
import * as fs from "node:fs";
import * as path from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const ROOT = path.resolve(__dirname, "../..");
const PLOTS = path.resolve(ROOT, "../../tests/data/plots");
const media = async (name: string) => import(pathToFileURL(path.join(ROOT, "media", name)).href);

interface Root {
  readonly re: number;
  readonly im: number;
  readonly name: string;
}
interface Case {
  readonly case: number;
  readonly roots: Root[];
}
interface Drawn {
  readonly svg: string;
  readonly points: { x: number; y: number; case: number; root: number }[];
}

async function drawing(sample: string) {
  const [view, roots] = [await media("roots-view.js"), await media("roots.js")];
  const cases = roots.rootCases(JSON.parse(fs.readFileSync(path.join(PLOTS, sample, "roots.json"), "utf8"))) as Case[];
  return { view, cases };
}

/** The tick labels with their places: `[value, x, y]`, by anchor ("" for the axis at the right). */
const ticks = (svg: string, anchor: string) =>
  [...svg.matchAll(/<text class="tick" x="([^"]+)" y="([^"]+)"([^>]*)>([^<]+)<\/text>/g)]
    .filter((m) => (anchor === "" ? !m[3].includes("anchor") : m[3].includes(`"${anchor}"`)))
    .map((m) => [Number(m[4]), Number(m[1]), Number(m[2])]);

for (const sample of ["plane", "bd"]) {
  test(`T2845: ${sample}'s roots are where the axes' labels put them`, async () => {
    const { view, cases } = await drawing(sample);
    for (const size of [
      { width: 900, height: 700 },
      { width: 500, height: 150 },
    ]) {
      const { svg, points } = view.rootsSvg(cases, size) as Drawn;
      const [xs, ys, right] = [ticks(svg, "middle"), ticks(svg, "end"), ticks(svg, "")];
      const slope = (t: number[][], k: number) => (t[t.length - 1][k] - t[0][k]) / (t[t.length - 1][0] - t[0][0]);
      // One scale for both axes, and the axis at the right in cycles.
      const [along, up] = [slope(xs, 1), -slope(ys, 2)];
      assert.ok(Math.abs(along / up - 1) < 2e-3, `${along} ${up}`);
      assert.ok(Math.abs(-slope(right, 2) / (2 * Math.PI * up) - 1) < 2e-3);
      const total = cases.reduce((n, c) => n + c.roots.length, 0);
      assert.strictEqual(points.length, total);
      for (const p of points) {
        const r = cases[p.case].roots[p.root];
        assert.ok(Math.abs(p.x - (xs[0][1] + along * (r.re - xs[0][0]))) < 0.1, `${p.x}`);
        assert.ok(Math.abs(p.y - (ys[0][2] - 4 - up * (r.im - ys[0][0]))) < 0.1, `${p.y}`);
        assert.ok(p.x >= 60 && p.x <= size.width - 63 && p.y >= 11.9 && p.y <= size.height - 43.9);
      }
      assert.strictEqual((svg.match(/<circle class="root c\d"/g) ?? []).length, total);
      // The case numbers beside the roots, with several cases only (T2912: those with room).
      const numbers = [...svg.matchAll(/class="number" x="([^"]+)" y="([^"]+)">(\d+)</g)].map((m) =>
        m.slice(1).map(Number),
      );
      assert.ok(cases.length > 1 ? numbers.length > 7 : numbers.length === 0);
      for (const [x, y, n] of numbers) {
        const beside = points.filter(
          (p) =>
            [p.x + 6, p.x - 13].some((v) => Math.abs(v - x) < 0.01) &&
            [p.y - 6, p.y + 16].some((v) => Math.abs(v - y) < 0.01),
        );
        assert.ok(
          beside.some((p) => cases[p.case].case === n),
          `${n} at ${x}, ${y}`,
        );
      }
    }
  });
}

test("T2845: other axes leave out the roots past them", async () => {
  const { view, cases } = await drawing("bd");
  const size = { width: 900, height: 700 };
  const axes = { x: { min: -4, max: 0, step: 1 }, y: { min: 0, max: 2, step: 0.5 } };
  const { points } = view.rootsSvg(cases, size, axes) as Drawn;
  const inside = cases.flatMap((c) => c.roots.filter((r) => r.re >= -4 && r.re <= 0 && r.im <= 2));
  assert.ok(inside.length > 0 && inside.length < 35);
  assert.strictEqual(points.length, inside.length);
});

test("T2902: lines from the compared run's roots", async () => {
  const { view, cases } = await drawing("bd");
  const size = { width: 900, height: 700 };
  const plain = view.rootsSvg(cases, size) as Drawn;
  assert.ok(!plain.svg.includes("moved"));
  // Case 2's roots from case 1's, then (T2916) one past the axes at either end, cut there, and one all past them.
  const at = (k: number, root: number): [number, number] => [cases[k].roots[root].re, cases[k].roots[root].im];
  const moves = [0, 1, 2].map((r) => ({ now: at(1, r), from: at(0, r) }));
  const past = [
    { now: at(1, 0), from: [1e6, 0] },
    { now: [0, 1e6], from: at(0, 0) },
    { now: [1e6, 1e6], from: [1e6, 0] },
  ];
  const drawn = view.rootsSvg(cases, size, undefined, { moved: { case: 2, moves: [...moves, ...past] } }) as Drawn;
  assert.deepStrictEqual(drawn.points, plain.points, "the plot's own roots are where they were");
  const place = (k: number, root: number) => {
    const p = plain.points.find((q) => q.case === k && q.root === root);
    assert.ok(p);
    return [p.x, p.y].map((v) => v.toFixed(2));
  };
  const lines = [...drawn.svg.matchAll(/<path class="moved c1" d="M (\S+) (\S+) L (\S+) (\S+)"\/>/g)];
  const ends = [...drawn.svg.matchAll(/<circle class="moved c1" cx="(\S+)" cy="(\S+)" r="2.5"\/>/g)];
  assert.deepStrictEqual(
    lines.slice(0, 3).map((m) => m.slice(1)),
    [0, 1, 2].map((r) => [...place(0, r), ...place(1, r)]),
  );
  assert.strictEqual(lines.length, 5);
  const { box } = (drawn as Drawn & { area: { box: { right: number; top: number } } }).area;
  const [right, up] = lines.slice(3).map((m) => m.slice(1).map(Number));
  assert.ok(Math.abs(right[0] - box.right) < 0.01 && Math.abs(up[3] - box.top) < 0.01, `${right} ${up}`);
  assert.deepStrictEqual([right.slice(2), up.slice(0, 2)], [place(1, 0).map(Number), place(0, 0).map(Number)]);
  assert.deepStrictEqual(
    ends.map((m) => m.slice(1)),
    [0, 1, 2, 0].map((r) => place(0, r)),
    "a small circle at each start on the plot",
  );
  assert.ok(drawn.svg.lastIndexOf('class="moved') < drawn.svg.indexOf('<circle class="root'), "under the roots");
  const file = view.rootsFile(cases, size, undefined, { moved: { case: 2, moves } }, "h") as string;
  assert.ok(file.includes(".moved { fill: none; stroke-width: 1; }"));
  assert.strictEqual(file.match(/<path class="moved/g)?.length, 3);
});

test("T2916: a line's part inside the axes", async () => {
  const { cutLine } = await media("roots-view.js");
  const axes = { x: { min: -2, max: 2 }, y: { min: 0, max: 1 } };
  const cut = (a: number[], b: number[]) => cutLine(a, b, axes);
  // Inside: the ends as they are.
  const [a, b] = [
    [0.1, 0.2],
    [-1.7, 0.9],
  ];
  assert.deepStrictEqual(cut(a, b), [a, b]);
  // Through both sides, either way; from inside out; along an edge; a point.
  assert.deepStrictEqual(cut([-4, 0], [4, 1]), [
    [-2, 0.25],
    [2, 0.75],
  ]);
  assert.deepStrictEqual(cut([4, 1], [-4, 0]), [
    [2, 0.75],
    [-2, 0.25],
  ]);
  assert.deepStrictEqual(cut([0, 0.5], [0, 8.5]), [
    [0, 0.5],
    [0, 1],
  ]);
  assert.deepStrictEqual(cut([-8, 1], [1, 1]), [
    [-2, 1],
    [1, 1],
  ]);
  assert.deepStrictEqual(cut(a, a), [a, a]);
  // Past them: beside, over a corner, and a point.
  assert.strictEqual(cut([-3, 0], [-3, 1]), null);
  assert.strictEqual(cut([-4, 0.5], [0, 4]), null);
  assert.strictEqual(cut([3, 0.5], [4, 0.5]), null);
  assert.strictEqual(cut([3, 3], [3, 3]), null);
});

test("T2845: the parameters' and the hover box's text", async () => {
  const { view } = await drawing("plane");
  assert.deepStrictEqual([0, 18.7266123, 0.017, 1234.56, -2.1e-6, null].map(view.parameterText), [
    "0",
    "18.73",
    "0.017",
    "1235",
    "-0.0000021",
    "-",
  ]);
  assert.deepStrictEqual(
    view.rootLines(2, {
      name: "dutch_roll",
      re: -1.5091234,
      im: 3.1971234,
      natural_frequency: 3.5354,
      damping_ratio: 0.42686,
      period: 1.9653,
      time_to_half: 0.4593,
      time_to_double: null,
    }),
    [
      "Case 2, dutch roll",
      "sigma -1.5091 1/s, omega 3.1971 rad/s",
      "natural frequency 3.5354 rad/s",
      "damping ratio 0.42686",
      "period 1.9653 s",
      "time to half 0.4593 s",
    ],
  );
  assert.deepStrictEqual(view.rootLines(1, { re: 0, im: -0 }), ["Case 1, mode", "sigma 0 1/s, omega 0 rad/s"]);
  // T2867: what tells the case from others of its title.
  assert.strictEqual(view.rootLines(2, { name: "spiral", re: 0, im: 0 }, "beta 5")[0], "Case 2 (beta 5), spiral");
});

test("T2846: a file's roots are plus signs, the selected root has a larger one, and the SVG file has the table", async () => {
  const { view, cases } = await drawing("bd");
  const size = { width: 900, height: 700 };
  const plain = view.rootsSvg(cases, size) as Drawn;
  assert.ok(!/class="(root over|selected)/.test(plain.svg));
  const first = cases[0].roots[0];
  const overlay = [
    { case: 3, re: first.re, im: first.im },
    { case: 3, re: first.re, im: -1 },
    { case: 9, re: 1e6, im: 0 },
  ];
  const drawn = view.rootsSvg(cases, size, undefined, { overlay, selected: { case: 1, root: 2 } });
  assert.deepStrictEqual(drawn.points, plain.points);
  assert.strictEqual(drawn.outside, 1, "the one far right; the lower one of a pair isn't drawn");
  const middle = (cls: string) =>
    [...drawn.svg.matchAll(new RegExp(`<path class="${cls}" d="M (\\S+) (\\S+) h (\\S+)`, "g"))].map((m) => [
      Number(m[1]) + Number(m[3]) / 2,
      Number(m[2]),
    ]);
  const near = (a: number[][], p: { x: number; y: number }) => {
    assert.strictEqual(a.length, 1);
    assert.ok(Math.abs(a[0][0] - p.x) < 0.02 && Math.abs(a[0][1] - p.y) < 0.02, `${a} for ${p.x} ${p.y}`);
  };
  near(middle("root over c2"), plain.points[0]);
  near(middle("selected"), plain.points.find((p) => p.case === 1 && p.root === 2) as { x: number; y: number });

  const svg = view.rootsFile(cases, size, undefined, { overlay }, "bd.avl, every run case", {
    magenta: "#aa00aa",
  }) as string;
  assert.ok(svg.includes(">bd.avl, every run case</text>") && svg.includes(">R turn</text>"));
  assert.ok(svg.includes(".c7 { stroke: #aa00aa; }") && svg.includes(".c0 { stroke: "));
  assert.ok(!svg.includes("var(") && !svg.includes("undefined"));
  for (let k = 1; k <= 7; k++) {
    assert.ok(svg.includes(`>${k}:</text>`));
  }
  assert.strictEqual((svg.match(/<circle class="root /g) ?? []).length, plain.points.length);
  // T2867: bd's cases have titles of their own; what tells a case apart stands after its numbers.
  const texts = (s: string) => (s.match(/<text /g) ?? []).length;
  const named = view.rootsFile(
    cases.map((c, k) => ({ ...c, apart: k === 1 ? "beta <5>" : "" })),
    size,
    undefined,
    { overlay },
    "bd.avl, every run case",
  ) as string;
  assert.ok(named.includes(">beta &lt;5&gt;</text>"));
  assert.strictEqual(texts(named), texts(svg) + 1);
  const open = (svg.match(/<(svg|g|text|style|clipPath)\b/g) ?? []).length;
  assert.strictEqual((svg.match(/<\/(svg|g|text|style|clipPath)>/g) ?? []).length, open);
});

test("T2912: the case numbers lie on no other number and on no other root", async () => {
  const { view, cases } = await drawing("bd");
  type Edges = { left: number; right: number; bottom: number };
  type Drawing = { svg: string; points: { x: number; y: number }[]; area: { box: Edges } };
  const boxes = ({ svg }: Drawing) =>
    [...svg.matchAll(/class="number" x="([-\d.]+)" y="([-\d.]+)">(\d+)</g)].map((m) => ({
      left: Number(m[1]),
      right: Number(m[1]) + 7 * m[3].length,
      top: Number(m[2]) - 10,
      bottom: Number(m[2]),
    }));
  const check = (d: Drawing) => {
    const b = boxes(d);
    b.forEach((p, k) => {
      for (const q of b.slice(k + 1)) {
        const over = Math.min(p.right, q.right) - Math.max(p.left, q.left);
        const under = Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top);
        assert.ok(over < 0.02 || under < 0.02, JSON.stringify([p, q]));
      }
      // In the plot, off its axes' labels.
      const { box } = d.area;
      assert.ok(p.left >= box.left && p.right <= box.right && p.bottom <= box.bottom && p.top >= 0);
      // Beside one root, and over none.
      const near = (r: number) =>
        d.points.filter(
          (c) =>
            c.x > p.left - r + 0.02 && c.x < p.right + r - 0.02 && c.y > p.top - r + 0.02 && c.y < p.bottom + r - 0.02,
        ).length;
      assert.strictEqual(near(4), 0, JSON.stringify(p));
      assert.ok(near(6.05) >= 1, JSON.stringify(p));
    });
    return b.length;
  };
  const counts = [250, 400, 600, 900].map((width) => {
    const d: Drawing = view.rootsSvg(cases, { width, height: 600 });
    assert.strictEqual(d.points.length, [...d.svg.matchAll(/class="root /g)].length, "every root has its circle");
    assert.strictEqual(d.points.length, 35);
    return check(d);
  });
  // The more room, the more of the 35.
  assert.deepStrictEqual(counts, [8, 17, 19, 23]);
  // A zoom on the crowd by the origin brings its numbers back.
  const axes = { x: { min: -3, max: 1, step: 0.5 }, y: { min: 0, max: 4, step: 0.5 } };
  const near: Drawing = view.rootsSvg(cases, { width: 600, height: 600 }, axes);
  const within = (d: Drawing) => check(d) / d.points.length;
  assert.ok(within(near) > within(view.rootsSvg(cases, { width: 250, height: 600 })));
});
