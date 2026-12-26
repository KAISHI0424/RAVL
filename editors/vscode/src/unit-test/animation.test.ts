// T1640, T2858: a mode's motion in the 3D view (media/animation.js) against
// `volar_dyn::animation`'s poses and the frames AVL drew of it
// (tests/data/plots/*/mode-*, made by tools/run_avl_plots.sh).
import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { pathToFileURL } from "url";
import { test } from "node:test";
import { avlPlot, distanceTo } from "./avl-plot";
import { COLOURS, length, pieces, PLOTS, STROKES, TOL, viewed, type Flat, type Piece, type Point } from "./avl-paper";
import { FRAMES_A_SECOND, animationName, firstFrameName, frameNames, numberedPath } from "../panels/file-names";

type Triple = number[];
type Complex = [number, number];
interface At {
  time: number;
  position: Triple;
  angles: Triple;
}
interface Pose {
  position: Triple;
  angles: Triple;
  speed: number;
  alpha: number;
  beta: number;
}
interface Animation {
  sigma: number;
  omega: number;
  velocity: number;
  unit: number;
  span: number;
  about: Point;
  vector: Record<string, Complex>;
}
interface Readout {
  symbol: string;
  value: number;
  text: string;
}
interface Module {
  STEP: number;
  FACTOR: number;
  animationOf(run: unknown, mode: number): Animation | null;
  atStart(a: Animation): At;
  advanced(a: Animation, at: At, dt: number, follows: boolean): At;
  perturbation(a: Animation, time: number, scale?: number): Record<string, number>;
  posed(a: Animation, at: At, scale?: number): Pose;
  movement(pose: Pose, about: Point): (p: Point) => Point;
  movementMatrix(pose: Pose, about: Point): number[];
  lasting(a: { sigma: number; omega: number }): number;
  firstSpeed(a: { sigma: number; omega: number }): number;
  framesOf(a: { sigma: number; omega: number }, speed: number): { count: number; step: number };
  stepped(factor: number, up: boolean): number;
  readouts(a: Animation, at: At, pose: Pose, units: { length: string; time: string; velocity: string }): Readout[];
  airplaneLines(geometry: unknown, hidden?: Set<string>): { outline: [Point, Point][]; inner: [Point, Point][] };
  endPoints(geometry: unknown, hidden?: Set<string>): Point[];
}
interface Run {
  case: number;
  state: Record<string, number>;
  motion: { attitude: Triple; rates: Triple; xyz_cg: Triple; Cref: number; Bref: number; Lunit: number };
  modes: { re: number; im: number; vector: { state: string; re: number; im: number }[] }[];
}
interface Recorded {
  run: Run;
  step: number;
  scale: number;
  frames: At[];
}

const MEDIA = path.resolve(__dirname, "..", "..", "media", "animation.js");
const load = async (): Promise<Module> => (await import(pathToFileURL(MEDIA).href)) as Module;
const loadItems = async () =>
  (await import(pathToFileURL(path.join(path.dirname(MEDIA), "geometry-items.js")).href)) as {
    hidingTriangles(geometry: unknown, project: (p: Point) => Point): unknown[];
    seen(p: Point, id: number, triangles: unknown[]): boolean;
  };
const read = (sample: string, file: string) => fs.readFileSync(path.join(PLOTS, sample, file), "utf8");
const recorded = (sample: string, plot: string) => JSON.parse(read(sample, `${plot}.json`)) as Recorded;
const geometryOf = (sample: string) => (JSON.parse(read(sample, "case-1.json")) as { geometry: unknown }).geometry;

/** The frames AVL drew, with what its page says of them that the numbers don't. */
const FRAMES = [
  { sample: "bd", plot: "mode-dutch", number: 1, follows: true, units: ["m", "s", "m/s"] },
  { sample: "bd", plot: "mode-turn", number: 2, follows: false, units: ["m", "s", "m/s"] },
  { sample: "plane", plot: "mode-phugoid", number: 1, follows: true, units: ["ft", "s", "ft/s"] },
];

const near = (got: number[], want: number[], tolerance: number, what: string) =>
  want.forEach((w, k) => assert.ok(Math.abs(got[k] - w) <= tolerance, `${what}[${k}]: ${got[k]}, not ${w}`));

test("T2858: the poses in flight are volar_dyn's", async () => {
  const m = await load();
  for (const { sample, plot } of FRAMES) {
    const { run, step, scale, frames } = recorded(sample, plot);
    const animation = m.animationOf(run, 0);
    assert.ok(animation);
    let at = m.atStart(animation);
    frames.forEach((frame, n) => {
      at = n === 0 ? at : m.advanced(animation, at, step, false);
      const pose = m.posed(animation, at, scale);
      const far = Math.max(1, ...frame.position.map(Math.abs));
      near([at.time], [frame.time], 1e-12, `${plot} ${n} time`);
      near(pose.position, frame.position, 1e-12 * far, `${plot} ${n} position`);
      near(pose.angles, frame.angles, 1e-12, `${plot} ${n} angles`);
    });
    assert.ok(frames.length >= 9);
  }
});

test("T1640: the Dutch roll's displacement at 8 phases is the eigenvector's, evaluated directly", async () => {
  const m = await load();
  const { run } = recorded("bd", "mode-dutch");
  const animation = m.animationOf(run, 0);
  assert.ok(animation);
  const { re, im, vector } = run.modes[0];
  const { Bref, Lunit } = run.motion;
  const [b, V] = [Bref * Lunit, run.state.velocity];
  const over: Record<string, number> = { x: b, y: b, z: b, u: V, v: V, w: V, p: V / b, q: V / b, r: V / b };
  const size = Math.max(...vector.map((c) => Math.hypot(c.re, c.im) / (over[c.state] ?? 0.5)));
  for (let phase = 0; phase < 8; phase++) {
    const t = ((phase / 8) * 2 * Math.PI) / im;
    const e = m.perturbation(animation, t);
    const pose = m.posed(animation, m.advanced(animation, m.atStart(animation), t, true));
    for (const { state, re: a, im: c } of vector) {
      const angle = (phase / 8) * 2 * Math.PI;
      const want = (0.5 / size) * Math.exp(re * t) * (a * Math.cos(angle) - c * Math.sin(angle));
      assert.ok(Math.abs(e[state] - want) <= 1e-13 * V, `${state} at phase ${phase}: ${e[state]}, not ${want}`);
    }
    near(pose.angles, [e.phi, e.the, e.psi], 1e-15, "angles");
    near(pose.position, [e.x / Lunit, e.y / Lunit, e.z / Lunit], 1e-12, "position");
  }
  // The largest part is half of its reference at time 0, all of it real.
  const start = m.perturbation(animation, 0);
  const parts = vector.map(({ state }) => Math.abs(start[state]) / (over[state] ?? 0.5));
  assert.ok(Math.abs(Math.max(...parts) - 0.5) <= 1e-12);
});

/** The mode `N` lists, `state: [re, im]`, to its four digits. */
function listed(sample: string, plot: string): Record<string, Complex> {
  const [, ...rows] = read(sample, `${plot}.txt`).split("\n");
  return Object.fromEntries(
    rows.flatMap((row) =>
      [...row.matchAll(/(\w+)\s*:\s*(\S+)\s+(\S+)/g)].map((c) => [c[1], [Number(c[2]), Number(c[3])] as Complex]),
    ),
  );
}

/** `animation` turned to the phase of the eigenvector AVL had, by the mode it listed. */
function inAvlsPhase(animation: Animation, avl: Record<string, Complex>): Animation {
  const sum: Complex = [0, 0];
  for (const [state, [a, b]] of Object.entries(avl)) {
    const [c, d] = animation.vector[state];
    sum[0] += a * c + b * d;
    sum[1] += b * c - a * d;
  }
  const size = Math.hypot(...sum);
  const [c, s] = [sum[0] / size, sum[1] / size];
  const turned = Object.entries(animation.vector).map(([k, [a, b]]) => [k, [a * c - b * s, a * s + b * c]]);
  return { ...animation, vector: Object.fromEntries(turned) as Record<string, Complex> };
}

for (const { sample, plot, number, follows, units } of FRAMES) {
  test(`T2858: ${sample}'s ${plot} is the frame AVL drew`, async () => {
    const m = await load();
    const { run, step, scale, frames } = recorded(sample, plot);
    const own = m.animationOf(run, 0);
    assert.ok(own);
    const avl = listed(sample, plot);
    assert.strictEqual(Object.keys(avl).length, 12);
    const animation = inAvlsPhase(own, avl);
    const geometry = geometryOf(sample);
    const project = viewed(-45, 20);
    const ends = m.endPoints(geometry);

    // The page holds every frame up to this one (GRLIMS, OFFINI).
    const track = [m.atStart(animation)];
    while (track.length < frames.length) {
      track.push(m.advanced(animation, track[track.length - 1], step, follows));
    }
    const last = track[track.length - 1];
    const still = (at: At): Pose => ({ ...at, speed: 1, alpha: 0, beta: 0 });
    // The first one was as large as AVL makes it, before the scale's keys.
    const held = [
      ...track.flatMap((at) => [still(at), m.posed(animation, at, scale)]),
      m.posed(animation, track[0]),
    ].flatMap((pose) => ends.map(m.movement(pose, animation.about)).map(project));
    const range = (k: number) => [Math.min(...held.map((p) => p[k])), Math.max(...held.map((p) => p[k]))];
    const [xs, ys] = [range(0), range(1)];
    const size = 9 * 720;
    const zoom = 0.95 * size * Math.min(1 / (xs[1] - xs[0]), 0.75 / (ys[1] - ys[0]));
    const place = (p: Point): Flat => {
      const [u, v] = project(p);
      return [zoom * (u - (xs[0] + xs[1]) / 2), zoom * (v - (ys[0] + ys[1]) / 2)];
    };
    const { outline, inner } = m.airplaneLines(geometry);
    const drawnAt = (pose: Pose) =>
      [...outline, ...inner].map((s) => s.map(m.movement(pose, animation.about)).map(place) as Piece);
    const pose = m.posed(animation, last, scale);
    const lines = avlPlot(sample, plot);
    const red = pieces(lines.filter((l) => l.colour === COLOURS.red));
    const dashed = pieces(lines.filter((l) => l.colour === COLOURS.text && l.dash !== ""));

    // Where the drawing is on the page: the displaced airplane's lines that AVL draws whole.
    const [displaced, steady] = [drawnAt(pose), drawnAt(still(last))];
    const longest = displaced.reduce((a, b) => (length(b) > length(a) ? b : a));
    const along = ([p, q]: Piece): Flat => [q[0] - p[0], q[1] - p[1]];
    const close = (p: Flat, q: Flat) => Math.hypot(p[0] - q[0], p[1] - q[1]) <= TOL;
    const same = ([p, q]: Piece, [a, b]: Piece) => (close(p, a) && close(q, b)) || (close(p, b) && close(q, a));
    const moved = (s: Piece, [dx, dy]: Flat) => s.map(([x, y]) => [x + dx, y + dy]) as Piece;
    const offset = red
      .filter((l) => close(along(l), along(longest)))
      .map(([p]): Flat => [p[0] - longest[0][0], p[1] - longest[0][1]])
      .find((o) => displaced.filter((s) => red.some((l) => same(l, moved(s, o)))).length > displaced.length / 2);
    assert.ok(offset !== undefined, "the displaced airplane isn't where AVL draws it");

    // AVL leaves out what lies behind the displaced airplane's surfaces.
    const { hidingTriangles, seen } = await loadItems();
    const triangles = hidingTriangles(geometry, (p) => project(m.movement(pose, animation.about)(p)));
    const hidden = ([x, y, z]: Point) =>
      [-1, 0, 1].some((a) =>
        [-1, 0, 1].some((b) => !seen([x + (a * TOL) / zoom, y + (b * TOL) / zoom, z], 0, triangles)),
      );
    for (const [what, at, got] of [
      ["displaced", pose, red],
      ["steady", still(last), dashed],
    ] as const) {
      const segments = [...outline, ...inner].map((s) => s.map(m.movement(at, animation.about)) as [Point, Point]);
      const on: Piece[] = segments.map((s) => moved(s.map(place) as Piece, offset));
      const stray = got.filter((l) => !on.some((s) => l.every((p) => distanceTo(p, s) <= TOL)));
      assert.deepStrictEqual(stray, [], `${what}: AVL also draws these`);
      let whole = 0;
      segments.forEach(([a, b], n) => {
        for (const t of [0.02, 0.25, 0.5, 0.75, 0.98]) {
          const point = a.map((c, k) => c + t * (b[k] - c)) as Point;
          const [x, y] = place(point);
          const drawn = got.some((l) => distanceTo([x + offset[0], y + offset[1]], l) <= TOL);
          const [u, v, depth] = project(point);
          assert.ok(
            drawn || hidden([u, v, depth + 1e-6 * animation.span]),
            `${what}: AVL doesn't draw ${on[n].join(" to ")}`,
          );
        }
        whole += got.some((l) => same(l, on[n])) ? 1 : 0;
      });
      assert.ok(whole > on.length / 2, `${what}: ${whole} of ${on.length} lines whole`);
    }
    // Moved: not the steady airplane drawn twice.
    assert.ok(displaced.some((s, k) => !same(s, steady[k])));

    // The numbers beside it, row by row, CCH = 0.75 CH wide and 2 CCH apart after 4 characters.
    const [lengthUnit, time, velocity] = units;
    const shown = m.readouts(animation, last, pose, { length: lengthUnit, time, velocity });
    const DIGITS = [4, 6, 2, 0, 0, 0, 0, 1, 1, 1, 0, 2, 2];
    const rows = [2, 3, 4, 5, 6.5, 7.5, 8.5, 10, 11, 12, 13.5, 14.5, 15.5];
    const wide = 0.75 * 0.017 * size;
    const strokes = (text: string, column: number, row: number) =>
      [...text].flatMap((c, k) =>
        STROKES[c].map((s) => s.map(([x, y]) => [wide * (column + k + x), wide * (y - 2 * row)]) as Piece),
      );
    const plain = pieces(lines.filter((l) => l.colour === COLOURS.text && l.dash === ""));
    const has = (all: Piece[], o: Flat) => all.every((s) => plain.some((l) => same(l, moved(s, o))));
    const heading = [...strokes("Run", 0, 0), ...strokes(String(number), 5, 0)];
    const corner = plain
      .map(([p]): Flat => [p[0] - heading[0][0][0], p[1] - heading[0][0][1]])
      .find((o) => has(heading, o));
    assert.ok(corner, "AVL's heading");
    shown.forEach(({ symbol, value }, k) => {
      // Which way a tie goes, and the sign of a zero, is round-off's.
      const either = [value - 1e-9, value + 1e-9].map((v) => v.toFixed(DIGITS[k]));
      const zeros = either
        .filter((v) => Number(v) === 0)
        .flatMap((v) => [v.replace("-", ""), `-${v.replace("-", "")}`]);
      assert.ok(
        [...either, ...zeros].some((v) => has(strokes(v, 4, rows[k]), corner)),
        `${symbol} isn't ${either[0]} on AVL's page`,
      );
    });
  });
}

test("T1640: how long and how fast a mode plays", async () => {
  const m = await load();
  const period = (omega: number) => (2 * Math.PI) / omega;
  // Until a fiftieth or four times as large, one to five periods of an oscillation.
  assert.strictEqual(m.lasting({ sigma: -Math.log(50) / 7, omega: Math.PI }), 7);
  assert.strictEqual(m.lasting({ sigma: Math.log(4) / 7, omega: -Math.PI }), 7);
  assert.strictEqual(m.lasting({ sigma: -100, omega: 3 }), period(3));
  assert.strictEqual(m.lasting({ sigma: -1e-3, omega: 3 }), 5 * period(3));
  assert.strictEqual(m.lasting({ sigma: 0, omega: 3 }), 5 * period(3));
  assert.strictEqual(m.lasting({ sigma: -2, omega: 0 }), Math.log(50) / 2);
  assert.strictEqual(m.lasting({ sigma: 0, omega: 0 }), 1);
  // A period takes 2 s; a motion without one takes them for all of it.
  assert.strictEqual(m.firstSpeed({ sigma: -1, omega: -Math.PI }), 1);
  assert.strictEqual(m.firstSpeed({ sigma: 0, omega: 0.1 }), period(0.1) / 2);
  assert.strictEqual(m.firstSpeed({ sigma: -Math.log(50) / 6, omega: 0 }), 3);
  // Steps of 1.25 that stop at 1.
  assert.strictEqual(m.stepped(1, true), 1.25);
  assert.strictEqual(m.stepped(1, false), 0.8);
  assert.strictEqual(m.stepped(0.9, true), 1);
  assert.strictEqual(m.stepped(1.1, false), 1);
  assert.strictEqual(m.stepped(0.8, true), 1);
  assert.strictEqual(m.stepped(2, true), 2.5);
  assert.strictEqual(m.stepped(0.5, false), 0.4);
});

test("T2858: the matrix, the texts, hidden parts and answers that can't be animated", async () => {
  const m = await load();
  const { run } = recorded("bd", "mode-turn");
  const animation = m.animationOf(run, 0);
  assert.ok(animation);
  // The matrix does what `movement` does.
  const pose = m.posed(animation, m.advanced(animation, m.atStart(animation), 0.7, false), 1.3);
  const e = m.movementMatrix(pose, animation.about);
  for (const p of [[0, 0, 0], animation.about, [12, -58, 7]] as Point[]) {
    const by = [0, 1, 2].map((k) => e[k] * p[0] + e[4 + k] * p[1] + e[8 + k] * p[2] + e[12 + k]);
    near(by, m.movement(pose, animation.about)(p), 1e-12, "matrix");
  }
  assert.deepStrictEqual([e[3], e[7], e[11], e[15]], [0, 0, 0, 1]);
  // Forth and back again.
  const there = m.advanced(animation, m.atStart(animation), 0.4, false);
  const back = m.advanced(animation, there, -0.4, false);
  near([back.time, ...back.angles], [0, ...m.atStart(animation).angles], 1e-5, "back");
  near(back.position, [0, 0, 0], 1e-2, "back");

  // At rest the texts are the run case's.
  const none = m.posed(animation, m.atStart(animation), 0);
  const units = { length: "m", time: "s", velocity: "m/s" };
  assert.deepStrictEqual(
    m.readouts(animation, m.atStart(animation), none, units).map(({ symbol, text }) => `${symbol} ${text}`),
    [
      "f 0.1939 cycles/s",
      "ζ 0.1231",
      "t 0.00 s",
      "ωt 0°",
      "x 0.00 m",
      "y 0.00 m",
      "z 0.00 m",
      "φ 10.0°",
      "θ 0.0°",
      "ψ 0.0°",
      "V 5.69 m/s",
      "α 2.77°",
      "β 3.47°",
    ],
  );

  // bd's body and the wing's image left out.
  const geometry = geometryOf("bd") as { surfaces: { strips: Point[][] }[]; bodies: unknown[] };
  const all = m.airplaneLines(geometry);
  const some = m.airplaneLines(geometry, new Set(["surface/1", "body/0"]));
  const strips = geometry.surfaces[1].strips.length;
  assert.strictEqual(geometry.bodies.length, 1);
  assert.ok(all.outline.length - some.outline.length > 2 * strips + 2);
  assert.strictEqual(m.endPoints(geometry).length - m.endPoints(geometry, new Set(["surface/1", "body/0"])).length, 6);
  assert.deepStrictEqual(m.airplaneLines(null), { outline: [], inner: [] });
  assert.deepStrictEqual(m.endPoints(null), []);

  // An older program's answer has no `motion`; numbers that aren't finite are texts.
  const without = { ...run, motion: undefined };
  const bad = [
    null,
    undefined,
    {},
    without,
    { ...run, modes: [] },
    { ...run, motion: { ...run.motion, attitude: [0, 0] } },
    { ...run, motion: { ...run.motion, Bref: "inf" } },
    { ...run, motion: { ...run.motion, Bref: 0 } },
    { ...run, state: { ...run.state, velocity: 0 } },
    { ...run, state: { ...run.state, alpha: "nan" } },
    { ...run, modes: [{ ...run.modes[0], vector: run.modes[0].vector.slice(1) }] },
    { ...run, modes: [{ ...run.modes[0], im: "nan" }] },
  ];
  bad.forEach((r, k) => assert.strictEqual(m.animationOf(r, 0), null, `answer ${k}`));
  assert.strictEqual(m.animationOf(run, 1), null);
});

// T2866: AVL's output-frame step of 0.05 s and its longest movie of 10 s.
test("the frames of a period", async () => {
  const m = await load();
  // A period takes 2 s at the first speed: 40 frames, whatever the mode.
  for (const omega of [0.3, -5.1, 60]) {
    const a = { sigma: -0.1, omega };
    const { count, step } = m.framesOf(a, m.firstSpeed(a));
    assert.strictEqual(count, 40);
    assert.ok(Math.abs(count * step - (2 * Math.PI) / Math.abs(omega)) < 1e-12 * count, "the period's end is frame 41");
  }
  const a = { sigma: 0, omega: 2 * Math.PI };
  assert.deepStrictEqual(m.framesOf(a, 1), { count: 20, step: 0.05 });
  // T2871: the animated file plays them at that rate.
  assert.strictEqual(FRAMES_A_SECOND, 20);
  assert.deepStrictEqual(m.framesOf(a, 0.1), { count: 200, step: 0.005 });
  assert.deepStrictEqual(m.framesOf(a, 0.01), { count: 200, step: 0.005 }, "at most 200");
  assert.deepStrictEqual(m.framesOf(a, 1000), { count: 2, step: 0.5 });
  // Not an oscillation: all of it.
  const { count, step } = m.framesOf({ sigma: -2, omega: 0 }, 1);
  assert.deepStrictEqual([count, count * step], [Math.round(Math.log(50) / 2 / 0.05), Math.log(50) / 2]);
});

test("the frames' file names", () => {
  assert.strictEqual(firstFrameName("bd.avl", 2, 3), "bd-case-2-mode-4-001.png");
  assert.deepStrictEqual(frameNames("bd-case-2-mode-4-001.png", 3), [
    "bd-case-2-mode-4-001.png",
    "bd-case-2-mode-4-002.png",
    "bd-case-2-mode-4-003.png",
  ]);
  assert.deepStrictEqual(frameNames("roll-1.PNG", 1), ["roll-1-001.png"]);
  assert.strictEqual(frameNames("roll", 200)[199], "roll-200.png");
  assert.deepStrictEqual(frameNames("roll.png", 0), []);
  assert.strictEqual(animationName("bd-case-2-mode-4-001.png"), "bd-case-2-mode-4-animated.png");
  assert.deepStrictEqual(["roll.PNG", "roll"].map(animationName), ["roll-animated.png", "roll-animated.png"]);
});

// T1820: the next free name for Open JSON's editor.
test("a file's numbered names", () => {
  assert.strictEqual(numberedPath("/x/bd-case-1.volar-solve.json", 2), "/x/bd-case-1-2.volar-solve.json");
  assert.strictEqual(numberedPath("/x.y/bd.v2-case-1.volar-solve.json", 13), "/x.y/bd.v2-case-1-13.volar-solve.json");
  assert.strictEqual(numberedPath("/x/mine.v2.json", 2), "/x/mine.v2-2.json");
  assert.strictEqual(numberedPath("/x.y/run", 3), "/x.y/run-3");
});
