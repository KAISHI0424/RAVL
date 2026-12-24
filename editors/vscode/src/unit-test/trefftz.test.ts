// T2842, T2843: the Trefftz plane plot (media/trefftz.js) against the
// hardcopies AVL itself made of it (tests/data/plots, T2841).
import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { pathToFileURL } from "url";
import { test } from "node:test";
import { avlPlot, distanceTo, type AvlLine } from "./avl-plot";

type Point = [number, number];
interface Axis {
  min: number;
  max: number;
  step: number;
}
interface Plot {
  s: Axis;
  load: Axis;
  angle: Axis;
  withAngle: boolean;
  curves: { key: string; surface: number; points: Point[] }[];
}
interface Trace {
  y: Axis;
  z: Axis;
  scale: number;
  surfaces: { name: string; line: Point[]; arrows: { from: Point; to: Point; barbs: Point[] }[] }[];
}
interface Data {
  cref: number;
  surfaces: { name: string; image: boolean; strips: Record<string, number>[] }[];
}
interface Module {
  axisAdjust(min: number, max: number): Axis;
  ticksOf(a: Axis): number[];
  trefftzData(geometry: unknown, run: unknown): Data | null;
  trefftzLimits(d: Data): { y: Axis; z: Axis; load: Axis; angle: Axis };
  loadingPlot(d: Data, across: string, shown?: string[], limits?: ReturnType<Module["trefftzLimits"]>): Plot;
  placed(p: Plot, key: string, point: Point): Point;
  tracePlot(d: Data): Trace;
}

const ROOT = path.resolve(__dirname, "..", "..");
const PLOTS = path.resolve(ROOT, "..", "..", "tests", "data", "plots");

async function trefftz(): Promise<Module> {
  return (await import(pathToFileURL(path.join(ROOT, "media", "trefftz.js")).href)) as Module;
}

function inputs(sample: string): { geometry: { surfaces: { chordwise: number }[] }; case: { surfaces: unknown[] } } {
  return JSON.parse(fs.readFileSync(path.join(PLOTS, sample, "case-1.json"), "utf8"));
}

// The plot's width of 1 in hardcopy units: 9 in times PLFAC 0.85.
const WIDTH = 9 * 0.85 * 720;
// AVL writes whole units, after adding up origins it rounds too.
const TOL = 1.5;
const COLOURS: Record<string, string> = { cl: "235 130 0", cl_norm: "235 0 0", cnc: "0 170 0", ai: "0 55 235" };

/** The plot's origin: where the axis PLOTTP draws first starts. */
function origin(lines: AvlLine[]): Point {
  const [x, y] = lines[0].points[0];
  return [x, y];
}

for (const [sample, across] of [
  ["vanilla", "y"],
  ["vanilla", "z"],
  ["plane", "y"],
  ["bd", "y"],
  ["bd", "z"],
]) {
  test(`T2842: ${sample}'s Trefftz plane plot over ${across} is AVL's`, async () => {
    const m = await trefftz();
    const i = inputs(sample);
    const data = m.trefftzData(i.geometry, i.case);
    assert.ok(data);
    // For the fin's cl and ai of 1e-17 in plane and bd AVL opens one step past zero; this plot doesn't.
    const limits = m.trefftzLimits(data);
    assert.strictEqual(limits.load.min, sample === "vanilla" ? -0.5 : 0);
    assert.strictEqual(limits.angle.max, 0);
    if (sample !== "vanilla") {
      limits.angle.max = limits.angle.step;
      limits.load.min = -limits.load.step;
    }
    const p = m.loadingPlot(data, across, undefined, limits);
    const drawn = avlPlot(sample, `trefftz-${across}`);
    const [x0, y0] = origin(drawn);
    const at = (key: string, q: Point): Point => {
      const [x, y] = m.placed(p, key, q);
      return [x0 + WIDTH * x, y0 + WIDTH * y];
    };
    // The axis's far end, and the grid of dotted lines at both axes' ticks.
    assert.ok(Math.abs(drawn[0].points[1][0] - x0 - WIDTH) <= TOL);
    const grid = drawn.filter((l) => l.dash !== "").map((l) => l.points);
    const ends = grid.filter((g) => g.length === 2);
    const upright = ends.filter(([a, b]) => a[0] === b[0]).map(([a]) => a[0]);
    const flat = ends.filter(([a, b]) => a[1] === b[1]).map(([a]) => a[1]);
    const near = (a: number[], b: number[], what: string) => {
      assert.strictEqual(a.length, b.length, `${what}: ${a} for ${b}`);
      a.sort((u, v) => u - v).forEach((v, k) => assert.ok(Math.abs(v - b[k]) <= TOL, `${what}: ${a} for ${b}`));
    };
    near(
      upright,
      m.ticksOf(p.s).map((s) => at("cl", [s, 0])[0]),
      "the grid across",
    );
    near(
      flat,
      m.ticksOf(p.load).map((c) => at("cl", [p.s.min, c])[1]),
      "the grid up",
    );
    // The curves: green is solid, one line with a point for each strip; the
    // others are dashes along the curve, from its first point.
    let points = 0;
    for (const [n] of data.surfaces.entries()) {
      for (const key of Object.keys(COLOURS)) {
        const curve = p.curves.find((c) => c.surface === n && c.key === key)?.points.map((q) => at(key, q));
        assert.ok(curve);
        const pen = drawn.filter((l) => l.colour === COLOURS[key] && l.width === 1);
        if (key === "cnc") {
          const line = pen[n].points;
          assert.strictEqual(line.length, curve.length, `${key} ${n}`);
          curve.forEach((q, k) =>
            assert.ok(Math.hypot(q[0] - line[k][0], q[1] - line[k][1]) <= 2 * TOL, `${key} ${n} ${k}`),
          );
        } else {
          const start = pen.some(
            (l) => Math.hypot(l.points[0][0] - curve[0][0], l.points[0][1] - curve[0][1]) <= 2 * TOL,
          );
          assert.ok(start, `${key} ${n} starts where AVL's does`);
        }
        points += curve.length;
      }
    }
    assert.strictEqual(
      points,
      4 * i.geometry.surfaces.reduce((k, s) => k + (s as unknown as { spanwise: number }).spanwise, 0),
    );
    // Each dash lies on one of this plot's curves of its colour (the legend and the labels are off the axes).
    // The curves end before the induced angle's axis at the right edge.
    const [left, right] = [x0 - TOL, x0 + WIDTH - 2 * TOL];
    const top = at("cl", [p.s.min, p.load.max])[1] + TOL;
    let dashes = 0;
    for (const key of ["cl", "cl_norm", "ai"]) {
      const curves = p.curves.filter((c) => c.key === key).map((c) => c.points.map((q) => at(key, q)));
      const inside = drawn
        .filter((l) => l.colour === COLOURS[key] && l.width === 1)
        .filter((l) => l.points.every(([x, y]) => x >= left && x <= right && y <= top));
      for (const l of inside) {
        for (const q of l.points) {
          assert.ok(Math.min(...curves.map((c) => distanceTo(q, c))) <= 2 * TOL, `${key}: ${q}`);
        }
      }
      dashes += inside.length;
    }
    assert.ok(dashes > 100, String(dashes));
  });
}

for (const sample of ["vanilla", "plane", "bd"]) {
  test(`T2843: ${sample}'s wake trace from behind is AVL's`, async () => {
    const m = await trefftz();
    const i = inputs(sample);
    const data = m.trefftzData(i.geometry, i.case);
    assert.ok(data);
    const t = m.tracePlot(data);
    const drawn = avlPlot(sample, "trefftz-trace");
    const [x0, y0] = origin(drawn);
    const at = ([y, z]: Point): Point => [x0 + WIDTH * t.scale * (y - t.y.min), y0 + WIDTH * t.scale * (z - t.z.min)];
    const near = (a: Point, b: Point, what: string) =>
      assert.ok(Math.hypot(a[0] - b[0], a[1] - b[1]) <= 2 * TOL, `${what}: ${a} for ${b}`);
    const [traces, arrows] = ["235 130 0", "0 170 0"].map((c) => drawn.filter((l) => l.colour === c && l.width === 1));
    assert.strictEqual(traces.length, t.surfaces.length);
    assert.strictEqual(arrows.length, t.surfaces.flatMap((s) => s.arrows).length);
    let k = 0;
    for (const [n, s] of t.surfaces.entries()) {
      assert.strictEqual(traces[n].points.length, s.line.length);
      s.line.forEach((q, j) => near(at(q), [...traces[n].points[j]], `${s.name} trace ${j}`));
      for (const a of s.arrows) {
        // From the strip to the arrow's end, along both barbs and back.
        const path = [a.from, a.to, a.barbs[0], a.barbs[1], a.to].map(at);
        assert.strictEqual(arrows[k].points.length, path.length);
        path.forEach((q, j) => near(q, [...arrows[k].points[j]], `${s.name} arrow ${k} ${j}`));
        k++;
      }
    }
    // The grid at both axes' ticks.
    const grid = drawn.filter((l) => l.dash !== "").map((l) => l.points);
    for (const y of m.ticksOf(t.y)) {
      assert.ok(
        grid.some(([a, b]) => a[0] === b[0] && Math.abs(a[0] - at([y, 0])[0]) <= TOL),
        `y ${y}`,
      );
    }
    for (const z of m.ticksOf(t.z)) {
      assert.ok(
        grid.some(([a, b]) => a[1] === b[1] && Math.abs(a[1] - at([0, z])[1]) <= TOL),
        `z ${z}`,
      );
    }
    assert.strictEqual(grid.length, m.ticksOf(t.y).length + m.ticksOf(t.z).length);
  });
}

test("T2842: AVL's round axis limits", async () => {
  const m = await trefftz();
  const near = (a: Axis, b: number[]) =>
    [a.min, a.max, a.step].forEach((v, k) => assert.ok(Math.abs(v - b[k]) < 1e-12, `${JSON.stringify(a)} for ${b}`));
  near(m.axisAdjust(-5, 5), [-6, 6, 2]);
  near(m.axisAdjust(0, 1), [0, 1, 0.2]);
  near(m.axisAdjust(-0.1, 1.47), [-0.5, 1.5, 0.5]);
  near(m.axisAdjust(0, 0.68), [0, 0.8, 0.2]);
  // Equal ends: a span of 1.
  near(m.axisAdjust(3, 3), [3, 3, 0.2]);
  assert.deepStrictEqual(m.ticksOf({ min: -0.2, max: 0.4, step: 0.2 }), [-0.2, 0, 0.2, 0.4]);
});

test("T2842: no plot when the run and the geometry don't match", async () => {
  const m = await trefftz();
  const { geometry, case: run } = inputs("plane");
  const strips = (run.surfaces[0] as { strips: Record<string, unknown>[] }).strips;
  assert.ok(m.trefftzData(geometry, run));
  assert.strictEqual(m.trefftzData(null, run), null);
  assert.strictEqual(m.trefftzData(geometry, null), null);
  assert.strictEqual(m.trefftzData({ ...geometry, surfaces: geometry.surfaces.slice(1) }, run), null);
  assert.strictEqual(m.trefftzData(geometry, { ...run, reference: { Cref: 0 } }), null);
  const without = (k: number, cl: unknown) => ({
    ...run,
    surfaces: [{ strips: strips.map((s, j) => (j === k ? { ...s, cl } : s)) }, ...run.surfaces.slice(1)],
  });
  assert.strictEqual(m.trefftzData(geometry, without(2, "NaN")), null);
  assert.ok(m.trefftzData(geometry, without(2, 0.5)));
  // A strip fewer than the geometry has.
  const fewer = { ...run, surfaces: [{ strips: strips.slice(1) }, ...run.surfaces.slice(1)] };
  assert.strictEqual(m.trefftzData(geometry, fewer), null);
});
