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
  trefftzLimits(d: Data): { y: Axis; z: Axis; load: Axis; angle: Axis; ratio?: number };
  loadingPlot(d: Data, across: string, shown?: string[], limits?: ReturnType<Module["trefftzLimits"]>): Plot;
  placed(p: Plot, key: string, point: Point): Point;
  tracePlot(d: Data): Trace;
  angleRatio(l: { load: Axis; angle: Axis }): number;
  typedAxis(axis: Axis, text: unknown): { axis: Axis; error: string | null };
  numberPlaces(d: Data, key: string): { surface: number; strip: number }[];
  headingNumbers(run: unknown): { rows: [string, string][][]; controls: [string, string][] };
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

for (const [plot, shown] of [
  ["trefftz-limits", ["cl", "cnc"]],
  ["trefftz-limits-ai", ["cl", "cl_norm", "cnc", "ai"]],
] as const) {
  test(`T2844: plane's plot with typed limits is AVL's (${plot})`, async () => {
    const m = await trefftz();
    const i = inputs("plane");
    const data = m.trefftzData(i.geometry, i.case);
    assert.ok(data);
    const own = m.trefftzLimits(data);
    // As in the plot above: AVL's own axes open a step for round-off.
    own.angle.max = own.angle.step;
    own.load.min = -own.load.step;
    const typed = (a: Axis, text: string) => {
      const t = m.typedAxis(a, text);
      assert.strictEqual(t.error, null);
      return t.axis;
    };
    const limits = {
      ...own,
      ratio: m.angleRatio(own),
      y: typed(own.y, "-4 6 2.5"),
      load: typed(own.load, "-0.2, 0.6, 0.4"),
    };
    const p = m.loadingPlot(data, "y", [...shown], limits);
    const drawn = avlPlot("plane", plot);
    const [x0, y0] = origin(drawn);
    const at = (key: string, q: Point): Point => {
      const [x, y] = m.placed(p, key, q);
      return [x0 + WIDTH * x, y0 + WIDTH * y];
    };
    const grid = drawn.filter((l) => l.dash !== "").map((l) => l.points);
    for (const y of m.ticksOf(p.s)) {
      assert.ok(
        grid.some(([a, b]) => a[0] === b[0] && Math.abs(a[0] - at("cl", [y, 0])[0]) <= TOL),
        `y ${y}`,
      );
    }
    for (const c of m.ticksOf(p.load)) {
      assert.ok(
        grid.some(([a, b]) => a[1] === b[1] && Math.abs(a[1] - at("cl", [0, c])[1]) <= TOL),
        `cl ${c}`,
      );
    }
    assert.strictEqual(grid.length, m.ticksOf(p.s).length + m.ticksOf(p.load).length);
    for (const [n] of data.surfaces.entries()) {
      for (const key of Object.keys(COLOURS)) {
        const pen = drawn.filter((l) => l.colour === COLOURS[key] && l.width === 1);
        const c = p.curves.find((q) => q.surface === n && q.key === key);
        if (c === undefined) {
          // Switched off by P and D: AVL draws nothing in its colour.
          assert.ok(!shown.includes(key as "cl"));
          assert.strictEqual(pen.length, 0, key);
          continue;
        }
        const curve = c.points.map((q) => at(key, q));
        // AVL cuts the lines at its window's edge, well outside the limits.
        const seen = curve.filter(([x]) => x >= x0 && x <= x0 + WIDTH);
        assert.ok(seen.length < 56 && (seen.length > 0 || n === 0), `${n}: ${seen.length}`);
        if (key === "cnc") {
          for (const q of seen) {
            assert.ok(
              pen.some((l) => l.points.some((a) => Math.hypot(q[0] - a[0], q[1] - a[1]) <= 2 * TOL)),
              `${n} at ${q}`,
            );
          }
        }
        // Everything AVL drew in this colour inside the limits lies on a curve.
        const all = p.curves.filter((q) => q.key === key).map((q) => q.points.map((r) => at(key, r)));
        for (const l of pen) {
          if (l.points.every(([x]) => x >= x0 && x < x0 + WIDTH - 2 * TOL) && l.points[0][1] <= at("cl", [0, 0.6])[1]) {
            for (const q of l.points) {
              assert.ok(Math.min(...all.map((c) => distanceTo(q, c))) <= 2 * TOL, `${key} ${q}`);
            }
          }
        }
      }
    }
  });
}

test("T2844: the surface numbers stand where AVL's N puts them", async () => {
  const m = await trefftz();
  const i = inputs("plane");
  const data = m.trefftzData(i.geometry, i.case);
  assert.ok(data);
  // The strokes the numbers add: the plot's lines that the plot without them hasn't.
  const added = (plain: string, numbered: string) => {
    const has = new Set(avlPlot("plane", plain).map((l) => JSON.stringify([l.colour, l.points])));
    return avlPlot("plane", numbered).filter((l) => !has.has(JSON.stringify([l.colour, l.points])));
  };
  const CH = 0.012 * WIDTH;
  const check = (strokes: AvlLine[], colour: string, places: Point[], what: string) => {
    const own = strokes.filter((l) => l.colour === colour);
    assert.ok(own.length >= places.length, `${what}: ${own.length} strokes`);
    // A number starts half a character up and right of its point and is 0.8 of a character high.
    const inside = ([x, y]: readonly [number, number], [px, py]: Point) =>
      x >= px + 0.3 * CH && x <= px + 1.5 * CH && y >= py + 0.3 * CH && y <= py + 1.5 * CH;
    for (const p of places) {
      assert.ok(
        own.some((l) => l.points.every((q) => inside(q, p))),
        `${what} at ${p}`,
      );
    }
    for (const l of own) {
      assert.ok(
        places.some((p) => l.points.every((q) => inside(q, p))),
        `${what}: a stroke at ${l.points[0]}`,
      );
    }
  };
  const limits = m.trefftzLimits(data);
  limits.angle.max = limits.angle.step;
  limits.load.min = -limits.load.step;
  const p = m.loadingPlot(data, "y", undefined, limits);
  const drawn = avlPlot("plane", "trefftz-numbers");
  const [x0, y0] = origin(drawn);
  const strokes = added("trefftz-y", "trefftz-numbers");
  for (const key of Object.keys(COLOURS)) {
    const places: Point[] = m.numberPlaces(data, key).map(({ surface, strip }): Point => {
      const c = p.curves.find((q) => q.key === key && q.surface === surface);
      assert.ok(c);
      const [x, y] = m.placed(p, key, c.points[strip]);
      return [x0 + WIDTH * x, y0 + WIDTH * y];
    });
    assert.strictEqual(places.length, data.surfaces.length);
    check(strokes, COLOURS[key], places, key);
  }
  const t = m.tracePlot(data);
  const [u0, v0] = origin(avlPlot("plane", "trefftz-trace-numbers"));
  const places = m.numberPlaces(data, "trace").map(({ surface, strip }): Point => {
    const s = data.surfaces[surface].strips[strip];
    return [u0 + WIDTH * t.scale * (s.y - t.y.min), v0 + WIDTH * t.scale * (s.z - t.z.min)];
  });
  check(added("trefftz-trace", "trefftz-trace-numbers"), COLOURS.cnc, places, "trace");
  // A surface without strips has no number, and doesn't move the others'.
  const [first, ...rest] = data.surfaces;
  const gap = { ...data, surfaces: [first, { ...first, strips: [] }, ...rest] };
  assert.deepStrictEqual(
    m.numberPlaces(gap, "cl").map((n) => n.surface),
    [0, 2, 3, 4, 5],
  );
});

test("T2844: typed limits: auto, a step of its own, and what is refused", async () => {
  const m = await trefftz();
  const own = { min: 0, max: 1, step: 0.2 };
  for (const text of ["auto", " AUTO ", "", "  ", undefined]) {
    assert.deepStrictEqual(m.typedAxis(own, text), { axis: own, error: null });
  }
  assert.deepStrictEqual(m.typedAxis(own, "-4 6 2.5"), { axis: { min: -4, max: 6, step: 2.5 }, error: null });
  const free = m.typedAxis(own, "-1; 3");
  assert.deepStrictEqual([free.axis.min, free.axis.max, free.axis.step], [-1, 3, 1]);
  for (const [text, why] of [
    ["1", /^Type auto/],
    ["1 2 3 4", /^Type auto/],
    ["a b", /^Type auto/],
    ["1 inf", /^Type auto/],
    ["2 1", /^The maximum/],
    ["1 1", /^The maximum/],
    ["0 1 0", /^The maximum/],
    ["0 1 -0.1", /^The maximum/],
    ["0 1 0.001", /^The step is too small/],
  ] as const) {
    const t = m.typedAxis(own, text);
    assert.deepStrictEqual(t.axis, own, text);
    assert.match(String(t.error), why, text);
  }
});

test("T2844: the heading's numbers are AVL's FT listing's, with PLOTTP's decimals", async () => {
  const m = await trefftz();
  for (const sample of ["vanilla", "plane", "bd"]) {
    const ft = fs.readFileSync(path.join(ROOT, "..", "..", "reference", "outputs", sample, "ft-1.txt"), "utf8");
    // "v1 v2 | name1, name2", and a line per control.
    const listed = new Map<string, number>();
    for (const line of ft.split(/\r?\n/)) {
      const [values, names] = line.split("|");
      if (names !== undefined) {
        const v = values.trim().split(/\s+/).map(Number);
        names
          .replace("Trefftz Plane:", "")
          .split(",")
          .forEach((n, k) => listed.set(n.trim(), v[k]));
      }
    }
    const { rows, controls } = m.headingNumbers(inputs(sample).case);
    assert.deepStrictEqual(
      rows.map((r) => r.map(([name]) => name)),
      [
        ["alpha", "CL", "Cl'"],
        ["beta", "CY", "Cm"],
        ["M", "CD", "Cn'"],
        ["pb/2V", "CDi", "e"],
        ["qc/2V", "CDp"],
        ["rb/2V"],
      ],
    );
    const AS: Record<string, string> = {
      alpha: "Alpha",
      beta: "Beta",
      M: "Mach",
      CL: "CLtot",
      CY: "CYtot",
      CD: "CDtot",
      "Cl'": "Cl'tot",
      Cm: "Cmtot",
      "Cn'": "Cn'tot",
      CDi: "CDff",
      CDp: "CDvis",
    };
    for (const [name, text] of rows.flat()) {
      const v = listed.get(AS[name] ?? name);
      assert.ok(v !== undefined, name);
      const decimals = name === "M" ? 3 : name.startsWith("CD") ? 5 : 4;
      assert.match(text, new RegExp(`^-?\\d+\\.\\d{${decimals}}$`));
      assert.ok(Math.abs(Number(text) - v) <= 0.5000001 * 10 ** -decimals, `${sample} ${name} ${text} for ${v}`);
      assert.ok(!/^-0\.0*$/.test(text), `${name} ${text}`);
    }
    const lines = ft.split(/\r?\n/);
    const at = lines.indexOf("CONTROL");
    const count = Number(lines[at + 1]);
    assert.strictEqual(controls.length, count);
    controls.forEach(([name, text], k) => {
      const [value, listedName] = lines[at + 2 + k].trim().split(/\s+/);
      assert.strictEqual(name, listedName);
      assert.ok(Math.abs(Number(text) - Number(value)) <= 0.5000001e-4, `${name} ${text}`);
    });
  }
  assert.strictEqual(m.headingNumbers({}).rows[0][0][1], "?");
  assert.deepStrictEqual(m.headingNumbers(null).controls, []);
});
