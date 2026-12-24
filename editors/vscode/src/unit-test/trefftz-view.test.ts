// T2842, T2843: the Trefftz plane plot's drawing (media/trefftz-view.js,
// media/plot-frame.js): where its points, ticks and labels are in pixels.

import * as assert from "node:assert";
import * as fs from "node:fs";
import * as path from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const ROOT = path.resolve(__dirname, "../..");
const PLOTS = path.resolve(ROOT, "../../tests/data/plots");
const media = async (name: string) => import(pathToFileURL(path.join(ROOT, "media", name)).href);

interface Placed {
  readonly x: number;
  readonly y: number;
  readonly surface: number;
  readonly strip: number;
}
interface Strip {
  readonly y: number;
  readonly z: number;
  readonly cl: number;
  readonly ai: number;
}
interface Data {
  readonly surfaces: { name: string; strips: Strip[] }[];
}

const SIZE = { width: 800, height: 600 };
const ALL = ["cl", "cl_norm", "cnc", "ai"];

async function drawing(sample: string) {
  const [view, plot] = [await media("trefftz-view.js"), await media("trefftz.js")];
  const f = JSON.parse(fs.readFileSync(path.join(PLOTS, sample, "case-1.json"), "utf8"));
  const data = plot.trefftzData(f.geometry, f.case) as Data;
  const draw = (v: string, shown = ALL, size = SIZE) =>
    view.trefftzSvg(data, v, shown, size) as { svg: string; points: Placed[] };
  return { view, plot, data, draw };
}

/** The pixels of the tick labels with their values: `[value, x, y]`, by anchor. */
const ticks = (svg: string, anchor: string) =>
  [...svg.matchAll(/<text class="tick" x="([^"]+)" y="([^"]+)"([^>]*)>([^<]+)<\/text>/g)]
    .filter((m) => (anchor === "" ? !m[3].includes("anchor") : m[3].includes(`"${anchor}"`)))
    .map((m) => [Number(m[4]), Number(m[1]), Number(m[2])]);

test("T2842: tick labels, markup, paths and the nearest point", async () => {
  const f = await media("plot-frame.js");
  assert.strictEqual(f.tickLabel(0.5, 0.25), "0.50");
  assert.strictEqual(f.tickLabel(-1e-17, 0.2), "0.0");
  assert.strictEqual(f.tickLabel(-6, 2), "-6");
  assert.strictEqual(f.tickLabel(0.002, 0.001), "0.002");
  assert.strictEqual(f.tickLabel(20000, 20000), "20000");
  assert.strictEqual(f.escape('<a & "b">'), "&lt;a &amp; &quot;b&quot;&gt;");
  assert.strictEqual(
    f.pathOf([
      [1, 2.345],
      [3.006, 4],
    ]),
    "M 1 2.35 L 3.01 4",
  );
  assert.strictEqual(f.pathOf([]), "");
  const points = [
    { x: 0, y: 0 },
    { x: 100, y: 0 },
  ];
  assert.strictEqual(f.nearest(points, 30, 20), 0);
  assert.strictEqual(f.nearest(points, 70, 20), 1);
  assert.strictEqual(f.nearest(points, 50, 0), -1);
  assert.strictEqual(f.nearest([], 0, 0), -1);
});

for (const sample of ["vanilla", "plane", "bd"]) {
  test(`T2842: ${sample}'s curves are where the axes' labels put them`, async () => {
    const { data, draw } = await drawing(sample);
    const total = data.surfaces.reduce((n, s) => n + s.strips.length, 0);
    for (const across of ["y", "z"] as const) {
      const { svg, points } = draw(across);
      assert.strictEqual(points.length, 4 * total);
      const [xs, ys, right] = [ticks(svg, "middle"), ticks(svg, "end"), ticks(svg, "")];
      // A value's pixel from the first and last labels of its axis.
      const on = (t: number[][], k: number, v: number) =>
        t[0][k] + ((v - t[0][0]) / (t[t.length - 1][0] - t[0][0])) * (t[t.length - 1][k] - t[0][k]);
      let k = 0;
      for (const [n, s] of data.surfaces.entries()) {
        for (const key of ALL) {
          for (const [j, t] of s.strips.entries()) {
            const p = points[k++];
            assert.deepStrictEqual([p.surface, p.strip], [n, j]);
            assert.ok(Math.abs(p.x - on(xs, 1, t[across])) < 0.05, `${across} ${key} x ${p.x}`);
            const y = on(key === "ai" ? right : ys, 2, t[key as "cl"]) - 4;
            assert.ok(Math.abs(p.y - y) < 0.05, `${across} ${key} y ${p.y} for ${y}`);
          }
        }
      }
      // Zero is at one height on both axes, and the loads are inside the axes.
      // A spike of ai can pass its axis, as in AVL's plot: its limits are of a
      // mean (PLOTTP's eighth-power norm).
      assert.ok(Math.abs(on(ys, 2, 0) - on(right, 2, 0)) < 0.02);
      for (const p of draw(across, ["cl", "cl_norm", "cnc"]).points) {
        assert.ok(p.x >= 60 && p.x <= 782 && p.y >= 12 && p.y <= 556, `${p.x} ${p.y}`);
      }
    }
  });

  test(`T2843: ${sample}'s rear view has one scale for y and z`, async () => {
    const { data, draw } = await drawing(sample);
    for (const size of [SIZE, { width: 300, height: 700 }]) {
      const { svg, points } = draw("trace", ALL, size);
      const [xs, ys] = [ticks(svg, "middle"), ticks(svg, "end")];
      const along = (xs[1][1] - xs[0][1]) / (xs[1][0] - xs[0][0]);
      const up = (ys[0][2] - ys[1][2]) / (ys[1][0] - ys[0][0]);
      assert.ok(Math.abs(along / up - 1) < 1e-3, `${along} ${up}`);
      const strips = data.surfaces.flatMap((s) => s.strips);
      assert.strictEqual(points.length, strips.length);
      points.forEach((p, k) => {
        assert.ok(Math.abs(p.x - (xs[0][1] + along * (strips[k].y - xs[0][0]))) < 0.1);
        assert.ok(Math.abs(p.y - (ys[0][2] - 4 - up * (strips[k].z - ys[0][0]))) < 0.1);
      });
      assert.strictEqual((svg.match(/class="curve arrow green"/g) ?? []).length, strips.length);
      assert.strictEqual((svg.match(/class="curve orange"/g) ?? []).length, data.surfaces.length);
    }
  });
}

test("T2842: hidden curves, the angle's axis and the hover text", async () => {
  const { view, data, draw } = await drawing("plane");
  const loads = draw("y", ["cl", "cnc"]);
  assert.ok(!loads.svg.includes("ai (rad)") && ticks(loads.svg, "").length === 0);
  assert.deepStrictEqual(
    [...loads.svg.matchAll(/class="curve (\w+)"/g)].map((m) => m[1]),
    data.surfaces.flatMap(() => ["orange", "green"]),
  );
  assert.ok(draw("y").svg.includes("ai (rad)"));
  // Nothing shown: the axes alone.
  const none = draw("y", []);
  assert.strictEqual(none.points.length, 0);
  assert.ok(ticks(none.svg, "end").length >= 3);

  const t = data.surfaces[1].strips[2];
  const lines = view.stripLines(data, 1, 2) as string[];
  assert.strictEqual(lines[0], `${data.surfaces[1].name}, strip 3`);
  assert.strictEqual(lines[2], `cl ${Number(t.cl.toPrecision(5))}`);
  assert.strictEqual(lines[5], `ai ${Number(t.ai.toPrecision(5))} rad`);
  assert.strictEqual(view.stripLines(data, 99, 0), null);
  assert.strictEqual(view.stripLines(data, 0, 999), null);
});
