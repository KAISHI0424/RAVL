// T3009: the stall curve plot (media/stall.js): the points drawn are `volar
// stall --json`'s (tests/data/plots/test/stall.json, which lsp_stall.rs keeps what
// the program gives), the marks and labels where its numbers are, and what a
// state without a solution leaves out.

import * as assert from "node:assert";
import * as fs from "node:fs";
import * as path from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const ROOT = path.resolve(__dirname, "../..");
const media = async (name: string) => import(pathToFileURL(path.join(ROOT, "media", name)).href);

interface Point {
  alpha: number;
  CL: number | null;
  CL_lattice: number | null;
  CDvis: number | null;
  stalled: number[];
  on_branch: boolean;
  message: string | null;
}
interface Result {
  points: Point[];
  CLmax: { alpha: number; CL: number } | null;
  onset: { alpha: number; at: { strip: number; surface: string; y: number } | null } | null;
}
const result = () =>
  JSON.parse(fs.readFileSync(path.resolve(ROOT, "../../tests/data/plots/test/stall.json"), "utf8")) as Result;

const SIZE = { width: 800, height: 500 };

/** The values that the axes' own labels give the pixel `x`, `y` of the plot `svg`. */
function scales(svg: string) {
  const ticks = (anchor: string) =>
    [...svg.matchAll(/<text class="tick" x="([^"]+)" y="([^"]+)" text-anchor="([^"]+)">([^<]+)<\/text>/g)]
      .filter((m) => m[3] === anchor)
      .map((m) => [Number(m[4]), Number(m[1]), Number(m[2])]);
  const [xs, ys] = [ticks("middle"), ticks("end")];
  const line = (t: number[][], k: number, off: number) => {
    const [a, b] = [t[0], t[t.length - 1]];
    return (px: number) => a[0] + ((px - (a[k] + off)) / (b[k] - a[k])) * (b[0] - a[0]);
  };
  // A label is 4 pixels under its line.
  return { x: line(xs, 1, 0), y: line(ys, 2, -4), xs: xs.map((t) => t[0]), ys: ys.map((t) => t[0]) };
}

const near = (a: number, b: number, tol: number, what: string) =>
  assert.ok(Math.abs(a - b) <= tol, `${what}: ${a}, not ${b}`);

/** The points of the path of class `cls` in pixels, a list per unbroken piece. */
function pieces(svg: string, cls: string): number[][][] {
  const paths = [...svg.matchAll(/<path class="(\w+)" d="([^"]*)"\/>/g)].filter((m) => m[1] === cls);
  const d = paths[paths.length - 1][2];
  return d
    .split("M ")
    .slice(1)
    .map((piece) => piece.split("L ").map((p) => p.trim().split(" ").map(Number)));
}

test("T3009: the lines and circles are at the program's numbers, by the axes' labels", async () => {
  const s = await media("stall.js");
  const r = result();
  for (const size of [SIZE, { width: 300, height: 200 }]) {
    const { svg, points, area } = s.stallSvg(s.stallCurve(r), size);
    const at = scales(svg);
    const [tx, ty] = [0.02, 0.02].map((v, k) => v * (k === 0 ? 800 / size.width : 500 / size.height));
    assert.strictEqual(points.length, 5);
    for (const [cls, key] of [
      ["stall", "CL"],
      ["lattice", "CL_lattice"],
    ] as const) {
      const [line, ...more] = pieces(svg, cls);
      assert.strictEqual(more.length, 0);
      assert.strictEqual(line.length, 5);
      line.forEach(([px, py], k) => {
        near(at.x(px), r.points[k].alpha, tx, `${cls} ${k}`);
        near(at.y(py), r.points[k][key] ?? Number.NaN, ty, `${cls} ${k}`);
      });
    }
    for (const p of points as { x: number; y: number; state: number }[]) {
      near(at.x(p.x), r.points[p.state].alpha, tx, "a point");
      near(at.y(p.y), r.points[p.state].CL ?? Number.NaN, ty, "a point");
      assert.ok(svg.includes(`<circle class="state" cx="${p.x.toFixed(2)}" cy="${p.y.toFixed(2)}"`));
    }
    // The largest lift's ring and the line where stall starts.
    const ring = /<circle class="peak" cx="([^"]+)" cy="([^"]+)"/.exec(svg);
    const start = /<path class="onset" d="M ([\d.]+) /.exec(svg);
    assert.ok(ring && start && r.CLmax && r.onset);
    near(at.x(Number(ring[1])), r.CLmax.alpha, tx, "the largest lift");
    near(at.y(Number(ring[2])), r.CLmax.CL, ty, "the largest lift");
    near(at.x(Number(start[1])), r.onset.alpha, tx, "the start of stall");
    assert.deepStrictEqual(
      [area.x, area.y],
      [
        { min: 0, max: 20 },
        { min: 0, max: 3 },
      ],
    );
    assert.deepStrictEqual([at.xs[0], at.xs.at(-1), at.ys[0], at.ys.at(-1)], [0, 20, 0, 3]);
    assert.ok(area.box.left >= 0 && area.box.right <= size.width && area.box.bottom < size.height);
  }
});

test("T3009: the labels, and the numbers beside the mouse", async () => {
  const s = await media("stall.js");
  const curve = s.stallCurve(result());
  const { svg } = s.stallSvg(curve, SIZE);
  const text = (cls: string) => new RegExp(`<text class="${cls}"[^>]*>([^<]*)</text>`).exec(svg)?.[1];
  assert.strictEqual(text("peak-text"), "largest CL 1.282 at 10 deg");
  assert.strictEqual(text("onset-text"), "stall starts at 9.746 deg, strip 6 (Wing, y 2.174)");
  assert.deepStrictEqual(s.stallLines(curve.points[0]), [
    "alpha 0 deg",
    "CL 0.81141",
    "the lattice's CL 0.87824",
    "CDvis 0.019013",
    "no strip stalled",
  ]);
  assert.strictEqual(s.stallLines(curve.points[2])[4], "8 strips stalled");
  const one = { ...curve.points[2], stalled: 1, onBranch: false, CDvis: null };
  assert.deepStrictEqual(s.stallLines(one).slice(-3), [
    "the lattice's CL 1.8241",
    "1 strip stalled",
    "does not continue the state before it",
  ]);
  // The largest lift's label doesn't cross the line where stall starts, and is under the curve.
  const line = Number(/<path class="onset" d="M ([\d.]+) /.exec(svg)?.[1]);
  const [, lx, ly] = /<text class="peak-text" x="([^"]+)" y="([^"]+)"/.exec(svg) ?? [];
  const ring = Number(/<circle class="peak" cx="[^"]+" cy="([^"]+)"/.exec(svg)?.[1]);
  assert.ok(Number(lx) - 3.1 * "largest CL 1.282 at 10 deg".length > line, `${lx}, ${line}`);
  assert.ok(Number(ly) - 12 > ring + 6, `${ly}, ${ring}`);
  // In a narrow panel the largest lift's label stays inside the plot, and the strip goes from the other.
  const thin = s.stallSvg(curve, { width: 320, height: 300 });
  const label = /<text class="peak-text" x="([^"]+)"[^>]* text-anchor="middle">([^<]*)</.exec(thin.svg);
  assert.ok(label && label[2] === "largest CL 1.282 at 10 deg");
  const half = 3.1 * label[2].length;
  assert.ok(Number(label[1]) - half >= thin.area.box.left - 0.01, label[1]);
  assert.ok(Number(label[1]) + half <= thin.area.box.right + 0.01, label[1]);
  assert.match(thin.svg, />stall starts at 9\.746 deg</);
  // The label of a stall in the plot's right half is left of its line.
  const late = s.stallSvg({ ...curve, onset: { alpha: 19, at: "" } }, SIZE).svg as string;
  assert.match(late, /<text class="onset-text"[^>]* text-anchor="end">stall starts at 19 deg<\/text>/);
  assert.doesNotMatch(/<text class="onset-text"[^>]*>/.exec(svg)?.[0] ?? "", /anchor/);
});

test("T3009: a state without a solution, and one off the branch", async () => {
  const s = await media("stall.js");
  const r = result();
  Object.assign(r.points[2], { CL: null, CDvis: null, stalled: [], message: "no solution" });
  r.points[3].on_branch = false;
  const curve = s.stallCurve(r);
  const { svg, points } = s.stallSvg(curve, SIZE);
  assert.deepStrictEqual(
    points.map((p: { state: number }) => p.state),
    [0, 1, 3, 4],
  );
  // The line has a gap there; the lattice's goes on.
  assert.deepStrictEqual(
    pieces(svg, "stall").map((p) => p.length),
    [2, 2],
  );
  assert.deepStrictEqual(
    pieces(svg, "lattice").map((p) => p.length),
    [5],
  );
  assert.strictEqual((svg.match(/class="state apart"/g) ?? []).length, 1);
  assert.strictEqual((svg.match(/class="state"/g) ?? []).length, 3);
});

test("T3009: nothing solved, nothing to mark, and answers that are no curve", async () => {
  const s = await media("stall.js");
  const r = result();
  for (const none of [null, undefined, {}, { points: [] }, { points: r.points.map((p) => ({ ...p, CL: null })) }]) {
    assert.strictEqual(s.stallCurve(none), null);
  }
  const curve = s.stallCurve({ ...r, CLmax: null, onset: { alpha: null, at: null } });
  assert.deepStrictEqual([curve.peak, curve.onset], [null, null]);
  const { svg } = s.stallSvg(curve, SIZE);
  assert.doesNotMatch(svg, /peak|onset/);
  // One angle still has axes around it.
  const alone = s.stallAxes(s.stallCurve({ ...r, points: [r.points[1]] }));
  assert.ok(alone.x.min <= 5 && alone.x.max > 5 && alone.y.min === 0 && alone.y.max >= 1.35);
  // "NaN" and its kin are texts in the JSON.
  const odd = s.stallCurve({ ...r, points: [{ ...r.points[0], CL_lattice: "NaN" }, r.points[1]] });
  assert.strictEqual(odd.points[0].lattice, null);
});

test("T3009: limits cut the plot, and the marks outside them go", async () => {
  const s = await media("stall.js");
  const curve = s.stallCurve(result());
  const axes = { x: { min: 12, max: 20, step: 2 }, y: { min: 0.8, max: 1.2, step: 0.1 } };
  const { svg, points } = s.stallSvg(curve, SIZE, axes);
  assert.deepStrictEqual(
    points.map((p: { state: number }) => p.state),
    [3, 4],
  );
  assert.doesNotMatch(svg, /class="(peak|onset)/);
  assert.match(svg, /<g clip-path="url\(#limits\)"><path class="lattice"/);
});

test("T3009: the saved file has the heading, the notes and its own styles", async () => {
  const s = await media("stall.js");
  const curve = s.stallCurve(result());
  const notes = [{ x: 0.5, y: 0.5, text: "flap up" }];
  const file = s.stallFile(
    curve,
    SIZE,
    s.stallAxes(curve),
    { heading: "test.avl, case 1", notes },
    { blue: "#123456" },
  );
  assert.match(file, />test\.avl, case 1<\/text>/);
  assert.match(file, />flap up<\/text><\/svg>\n<\/svg>\n$/);
  assert.ok(file.includes(".stall { fill: none; stroke: #123456;"), file);
  assert.doesNotMatch(file, /undefined|NaN/);
  // The panel's style sheet draws the same classes.
  const page = fs.readFileSync(path.join(ROOT, "src/panels/stall.ts"), "utf8");
  for (const rule of s.stallStyles(() => "") as string[]) {
    for (const cls of rule.split("{")[0].match(/\.[\w-]+/g) ?? []) {
      assert.ok(page.includes(cls), cls);
    }
  }
});
