// T2847 to T2854: the 3D view's Show menu items (media/geometry-items.js)
// against the hardcopies AVL itself made of them (tests/data/plots): every
// line AVL draws, projected as AVL projects it, and none besides.
import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { pathToFileURL } from "url";
import { test } from "node:test";
import { avlPlot, distanceTo, type AvlLine } from "./avl-plot";

type Point = [number, number, number];
type Segment = [Point, Point];
type Flat = [number, number];
type Piece = [Flat, Flat];
interface Lines {
  groups: { colour: string; segments: Segment[] }[];
  numbers: Label[];
}
interface Label {
  text: string;
  at: Point;
  colour: string;
  size: number;
  strip: number | null;
}
type Triangle = { id: number; corners: Point[] };
interface Answers {
  geometry: { surfaces: { name: string; strips: Point[][]; image: boolean }[]; bodies: { nodes: number[][] }[] };
  items: { reference: { Bref: number; Cref: number; xyz: Point }; limits: { min: Point; max: Point } };
  case: {
    controls: { deflection: number }[];
    surfaces: { strips: { dcp?: number[] }[] }[];
    bodies?: { name: string; dcp: Point[] }[];
    reference: { xyz: Point };
  };
}
interface Module {
  ITEMS: Record<string, { label: string; run?: boolean; survey?: boolean }>;
  scales(reference: { Cref: number; Bref: number }): { loading: number; normal: number };
  axisLimits(limits: { min: number[]; max: number[] }): { min: number; max: number; step: number }[];
  hidingTriangles(geometry: unknown, project: (p: Point) => Point, hidden?: Set<string>): Triangle[];
  parts(geometry: unknown): { key: string; kind: string; source: number; label: string }[];
  plottedLimits(geometry: unknown, hidden: Set<string>, points?: Point[]): { min: Point; max: Point } | null;
  seen(p: Point, id: number, triangles: Triangle[]): boolean;
  itemLines(
    id: string,
    geometry: unknown,
    items: unknown,
    result: unknown,
    scale?: number,
    hidden?: Set<string>,
    survey?: unknown,
  ): Lines;
  needsSurvey(ids: string[]): boolean;
  defaultSurvey(items: unknown): string;
  surveyLabel(survey: unknown, n: number): string | null;
}

const ROOT = path.resolve(__dirname, "..", "..");
const PLOTS = path.resolve(ROOT, "..", "..", "tests", "data", "plots");
const load = async (): Promise<Module> =>
  (await import(pathToFileURL(path.join(ROOT, "media", "geometry-items.js")).href)) as Module;
const answers = (sample: string): Answers =>
  JSON.parse(fs.readFileSync(path.join(PLOTS, sample, "case-1.json"), "utf8")) as Answers;

/** AVL's colours in the hardcopies (black stands for the text colour). */
const COLOURS: Record<string, string> = {
  text: "0 0 0",
  red: "235 0 0",
  orange: "235 130 0",
  yellow: "235 200 0",
  green: "0 170 0",
  cyan: "0 195 205",
  blue: "0 55 235",
  magenta: "235 0 235",
  darkgreen: "0 115 0",
};

/** VIEWINIT and VIEWPROJ (plutil.f) without tilt and perspective. */
function viewed(azimuth: number, elevation: number, rad = 0.01745329): (p: Point) => Point {
  const [ca, sa] = [Math.cos(rad * azimuth), Math.sin(rad * azimuth)];
  const [ce, se] = [Math.cos(rad * elevation), Math.sin(rad * elevation)];
  const k = [-ca * ce, sa * ce, se];
  const long = Math.hypot(k[1], k[0]);
  const i = [-k[1] / long, k[0] / long, 0];
  const j = [k[1] * i[2] - k[2] * i[1], k[2] * i[0] - k[0] * i[2], k[0] * i[1] - k[1] * i[0]];
  const dot = (a: number[], p: Point) => a[0] * p[0] + a[1] * p[1] + a[2] * p[2];
  return (p) => [dot(i, p), dot(j, p), dot(k, p)];
}

/** The outline AVL always draws: the strips' leading and trailing edges and the surfaces' ends. */
function outline(a: Answers): Segment[] {
  return a.geometry.surfaces.flatMap((s) => {
    const [first, last] = s.image
      ? [s.strips[s.strips.length - 1], s.strips[0]]
      : [s.strips[0], s.strips[s.strips.length - 1]];
    return [
      ...s.strips.flatMap((q): Segment[] => [
        [q[0], q[1]],
        [q[3], q[2]],
      ]),
      [first[0], first[3]],
      [last[1], last[2]],
    ] as Segment[];
  });
}

/** Two hardcopy units: each end of a line is rounded to one, and AVL's own coordinates are single precision. */
const TOL = 2;

/**
 * Checks that the lines of `plot` in `colour` that start past the heading's
 * block are `segments` (and `others`, drawn in the same colour), and all of
 * them; a segment shorter than the plot's unit may be missing.
 */
class Paper {
  private readonly to: (p: Point) => Flat;
  readonly lines: AvlLine[];

  constructor(
    a: Answers,
    readonly sample: string,
    plot: string,
    azimuth = -45,
    elevation = 20,
    others: Point[] = [],
  ) {
    this.lines = avlPlot(sample, plot);
    // OFFINI's scale: the limits' projection in a 1 by 0.75 box, 9 in wide.
    const project = viewed(azimuth, elevation);
    const ends = [
      ...a.geometry.surfaces.flatMap((s) => s.strips.flatMap((q) => [q[0], q[3]])),
      ...a.geometry.bodies.flatMap((b) => [b.nodes[0], b.nodes[b.nodes.length - 1]].map((n) => n.slice(0, 3) as Point)),
      ...others,
    ].map(project);
    const [xs, ys] = [ends.map((p) => p[0]), ends.map((p) => p[1])];
    const [low, high] = [
      [Math.min(...xs), Math.min(...ys)],
      [Math.max(...xs), Math.max(...ys)],
    ];
    const size = 9 * 720;
    const scale = 0.95 * Math.min(1 / (high[0] - low[0]), 0.75 / (high[1] - low[1])) * size;
    // PVLINI's origin: CH = 0.017, SCH = 0.7 SIZE CH, DLEN = 0.045 SIZE, past the page's margin.
    const place = (p: Point): Flat => {
      const [u, v] = project(p);
      return [
        size / 2 + scale * (u - (low[0] + high[0]) / 2),
        (0.75 * size) / 2 + scale * (v - (low[1] + high[1]) / 2),
      ];
    };
    // The page's corner, from the outline's own drawing (the titles are solid black lines too).
    const drawn = pieces(this.lines.filter((l) => l.colour === COLOURS.text && l.dash === ""));
    const want = outline(a).map((s) => s.map(place) as Piece);
    const longest = want.reduce((m, s) => (length(s) > length(m) ? s : m));
    const vector = ([p, q]: Piece) => [q[0] - p[0], q[1] - p[1]];
    const [dx, dy] = vector(longest);
    const fits = drawn
      .filter((l) => {
        const [u, v] = vector(l);
        return Math.abs(u - dx) <= TOL && Math.abs(v - dy) <= TOL;
      })
      .map(([p]) => [p[0] - longest[0][0], p[1] - longest[0][1]])
      // Of lines as long, the one that puts the whole outline in place.
      .find(([ox, oy]) =>
        want.every((s) => s.every(([x, y]) => drawn.some((l) => distanceTo([x + ox, y + oy], l) <= TOL))),
      );
    assert.ok(fits, `${sample} ${plot}: the outline`);
    this.to = (p) => {
      const [x, y] = place(p);
      return [x + fits[0], y + fits[1]];
    };
  }

  /** The strokes of `label`: PLTINT centres it on its point, in digits of 0.01 (PLOTGEOM's CHSIZE) of the page's width. */
  strokes({ text, at, size }: Label): Piece[] {
    const width = 0.01 * size * 9 * 720;
    const [x, y] = this.to(at);
    // Its count of the digits is one too many for 98, 99 and 978 to 999.
    const digits = 1 + Math.trunc(Math.log10(Number(text)) + 0.01);
    return [...text].flatMap((c, k) =>
      DIGITS[Number(c)].map(
        (stroke) => stroke.map(([u, v]) => [x + width * (k - digits / 2 + u), y + width * (v - 0.5)]) as Piece,
      ),
    );
  }

  /** Whether AVL draws `label` in `colour`, wherever in the hardcopy. */
  labelled(colour: string, label: Label): boolean {
    const drawn = pieces(this.lines.filter((l) => l.colour === COLOURS[colour] && l.dash === ""));
    const near = (p: Flat, q: Flat) => Math.hypot(p[0] - q[0], p[1] - q[1]) <= TOL;
    return this.strokes(label).every(([a, b]) => drawn.some(([p, q]) => near(p, a) && near(q, b)));
  }

  /** Checks that AVL's strokes in `colour` are the digits of `labels`, in their order. */
  numbered(colour: string, labels: Label[]): void {
    const drawn = pieces(this.lines.filter((l) => l.colour === COLOURS[colour]));
    const want = labels.flatMap((l) => this.strokes(l));
    assert.strictEqual(drawn.length, want.length, `${this.sample} ${colour}: strokes`);
    want.forEach((w, k) =>
      w.forEach((p, e) =>
        assert.ok(
          Math.hypot(p[0] - drawn[k][e][0], p[1] - drawn[k][e][1]) <= TOL,
          `${this.sample} ${colour}: stroke ${k} at ${drawn[k][e]}, not ${p}`,
        ),
      ),
    );
  }

  /** Another plot of the sample from the same view, whose outline may be partly hidden. */
  sheet(plot: string): Paper {
    return Object.assign(Object.create(Paper.prototype) as Paper, this, { lines: avlPlot(this.sample, plot) });
  }

  /** Where `p` is on the page. */
  at(p: Point): Flat {
    return this.to(p);
  }

  /** The number of AVL's lines in `colour` (with `dash`), each of which is one of `segments`, all drawn. */
  same(colour: string, segments: Segment[], pick: (l: AvlLine) => boolean = () => true): number {
    const own = segments.map((s) => clipped(s.map(this.to) as Piece)).filter((s) => s !== null);
    const drawn = pieces(this.lines.filter((l) => l.colour === COLOURS[colour] && pick(l)));
    const near = (p: Flat, q: Flat) => Math.hypot(p[0] - q[0], p[1] - q[1]) <= TOL;
    const what = `${this.sample} ${colour}`;
    for (const [p, q] of drawn) {
      assert.ok(
        own.some(([a, b]) => (near(p, a) && near(q, b)) || (near(p, b) && near(q, a))),
        `${what}: AVL draws ${p} to ${q}`,
      );
    }
    for (const [a, b] of own) {
      assert.ok(
        length([a, b]) <= 2 * TOL || drawn.some(([p, q]) => (near(p, a) && near(q, b)) || (near(p, b) && near(q, a))),
        `${what}: AVL doesn't draw ${a} to ${b}`,
      );
    }
    return drawn.length;
  }

  /** The number of AVL's plus signs in magenta, which are at `nodes`, one at each on the page. */
  pluses(nodes: Point[]): number {
    const strokes = this.lines
      .filter((l) => l.colour === COLOURS.magenta && plus(l))
      .map((l): Flat => [(l.points[0][0] + l.points[1][0]) / 2, (l.points[0][1] + l.points[1][1]) / 2]);
    const at = nodes.map(this.to);
    const near = (p: Flat, q: Flat) => Math.hypot(p[0] - q[0], p[1] - q[1]) <= TOL;
    strokes.forEach((p) =>
      assert.ok(
        at.some((q) => near(p, q)),
        `${this.sample}: AVL's plus sign at ${p}`,
      ),
    );
    at.forEach((q) => assert.ok(strokes.filter((p) => near(p, q)).length >= 2, `${this.sample}: no plus sign at ${q}`));
    return strokes.length / 2;
  }

  /** Each of `segments` is a line AVL draws in `colour` (which draws more, such as numbers). */
  contains(colour: string, segments: Segment[]): void {
    const drawn = pieces(this.lines.filter((l) => l.colour === COLOURS[colour]));
    const own = segments.map((s) => clipped(s.map(this.to) as Piece)).filter((s) => s !== null);
    assert.ok(own.length > 0, `${this.sample} ${colour}: none on the page`);
    for (const [a, b] of own) {
      assert.ok(
        drawn.some((l) => distanceTo(a, l) <= TOL && distanceTo(b, l) <= TOL),
        `${this.sample} ${colour}: AVL doesn't draw ${a} to ${b}`,
      );
    }
  }
}

/** The strokes of the digits 0 to 9 in AVL's plot font, in digit widths from the lower left (PLCHARABS: `sxxyy`, 2 starts one). */
const DIGITS: Piece[][] = (() => {
  const font = fs.readFileSync(
    path.join(PLOTS, "..", "..", "..", "reference", "avl-3.52", "plotlib", "CHAR.INC"),
    "utf8",
  );
  const nodes = [...font.matchAll(/DATA NODE\d \/([^/]*)\//g)].flatMap((m) =>
    m[1]
      .replace(/^ {5}&/gm, "")
      .split(",")
      .map(Number),
  );
  // The digits follow the 52 letters, 20 nodes each.
  return Array.from({ length: 10 }, (_, d) => {
    const own = nodes.slice(20 * (52 + d), 20 * (53 + d)).filter((n) => n > 0);
    const at = (n: number): Flat => [(Math.floor((n % 10000) / 100) - 16) / 64, ((n % 100) - 16) / 64];
    return own.flatMap((n, k): Piece[] => (n < 20000 ? [[at(own[k - 1]), at(n)]] : []));
  });
})();

/** Whether `l` is a stroke of the plus sign AVL puts on each body node. */
function plus(l: AvlLine): boolean {
  const [[ax, ay], [bx, by]] = [l.points[0], l.points[1]];
  return l.points.length === 2 && (ax === bx || ay === by) && [37, 38].includes(Math.abs(bx - ax + by - ay));
}

/** AVL's lines taken apart: it joins those that follow on. */
const pieces = (lines: AvlLine[]): Piece[] =>
  lines.flatMap((l) => l.points.slice(1).map((p, k): Piece => [[...l.points[k]], [...p]]));

/** The part of a line on AVL's page, whose left edge and top it reaches in these plots; null for one off it. */
function clipped([a, b]: Piece): Piece | null {
  const inside = (p: Flat) => [p[0] - 100, 6220 - p[1]];
  let [from, to] = [0, 1];
  inside(a).forEach((u, k) => {
    const v = inside(b)[k];
    if (u < 0 || v < 0) {
      const at = u / (u - v);
      from = u < 0 ? Math.max(from, v < 0 ? 2 : at) : from;
      to = v < 0 ? Math.min(to, u < 0 ? -1 : at) : to;
    }
  });
  const at = (t: number): Flat => [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
  return from < to ? [at(from), at(to)] : null;
}

function length([a, b]: readonly (readonly [number, number])[]): number {
  return Math.hypot(b[0] - a[0], b[1] - a[1]);
}

for (const sample of ["vanilla", "bd"]) {
  test(`T2847: ${sample}'s chord lines and vortex legs are AVL's`, async () => {
    const m = await load();
    const a = answers(sample);
    const lines = (id: string) => m.itemLines(id, a.geometry, a.items, null);
    const paper = new Paper(a, sample, "whole-legs", 30, 40);
    const [chords, trailing, bound] = [lines("chords"), lines("trailing"), lines("bound")].map((l) => l.groups[0]);
    const count = paper.same("text", [...chords.segments, ...trailing.segments], (l) => l.dash !== "");
    assert.ok(count >= 2 * a.geometry.surfaces.length, String(count));
    assert.ok(trailing.segments.every(([p, q]) => Math.abs(q[0] - p[0] - 2 * a.items.reference.Bref) < 1e-9));
    // The bodies' source lines are magenta too.
    const [source, marks] = lines("source").groups;
    assert.deepStrictEqual([source.colour, marks.colour], ["magenta", "magenta"]);
    assert.ok(paper.same("magenta", [...bound.segments, ...source.segments], (l) => !plus(l)) > 100);
    // T2854: AVL's plus signs are on the nodes with a mark (three strokes each here).
    const nodes = marks.segments
      .filter((_, k) => k % 3 === 0)
      .map(([p, q]) => p.map((v, k) => (v + q[k]) / 2) as Point);
    assert.strictEqual(nodes.length, source.segments.length);
    assert.strictEqual(paper.pluses(nodes), nodes.length);
    assert.strictEqual(nodes.length > 0, a.geometry.bodies.length > 0);
  });
}

for (const sample of ["vanilla", "bd"]) {
  test(`T2848 to T2850: ${sample}'s points, normals, camber lines and loading are AVL's`, async () => {
    const m = await load();
    const a = answers(sample);
    const result = { cases: [a.case] };
    const item = (id: string) => m.itemLines(id, a.geometry, a.items, result).groups;
    const vortices = a.case.surfaces.reduce((n, s) => n + s.strips.reduce((k, t) => k + (t.dcp?.length ?? 0), 0), 0);
    assert.ok(vortices > 200);

    const [controlPoints, legCentres] = item("points");
    const points = new Paper(a, sample, "whole-points");
    assert.strictEqual(points.same("yellow", controlPoints.segments), 2 * vortices);
    assert.strictEqual(points.same("orange", legCentres.segments), 2 * vortices);

    // AVL draws the deflected ones of every surface; here only where a control turns them.
    const plain = { cases: [{ ...a.case, controls: a.case.controls.map((c) => ({ ...c, deflection: 0 })) }] };
    const undeflected = (id: string) => m.itemLines(id, a.geometry, a.items, plain).groups;
    for (const [id, second, plot] of [
      ["normals", "blue", "whole-normals"],
      ["camber", "cyan", "whole-camber"],
    ]) {
      const [turned, still] = item(id);
      assert.deepStrictEqual([turned.colour, still.colour], ["orange", second]);
      assert.deepStrictEqual(undeflected(id), [{ colour: "orange", segments: [] }, still]);
      assert.deepStrictEqual(m.itemLines(id, a.geometry, a.items, null).groups[0].segments, [], "without a run");
      const paper = new Paper(a, sample, plot);
      assert.ok(paper.same(second, still.segments) > 100);
      const key = (s: Segment) => JSON.stringify(s[0]);
      assert.ok(turned.segments.length > 0 && turned.segments.length < still.segments.length, id);
      if (id === "normals") {
        // An arrow's head starts elsewhere: take whole arrows, three lines each.
        const arrows = (all: Segment[]) =>
          Array.from({ length: all.length / 3 }, (_, k) => all.slice(3 * k, 3 * k + 3));
        paper.same(
          "orange",
          arrows(still.segments).flatMap((lines) => {
            const at = turned.segments.findIndex((s, k) => k % 3 === 0 && key(s) === key(lines[0]));
            return at < 0 ? lines : turned.segments.slice(at, at + 3);
          }),
        );
      } else {
        const first = a.case.surfaces.map((s) => s.strips.length * (s.strips[0].dcp?.length ?? 0));
        let from = 0;
        const orange = first.flatMap((n) => {
          const own = still.segments.slice(from, from + n);
          from += n;
          const at = turned.segments.findIndex((s) => key(s) === key(own[0]));
          return at < 0 ? own : turned.segments.slice(at, at + n);
        });
        paper.same("orange", orange);
      }
    }

    const loading = new Paper(a, sample, "whole-loading");
    const [arrows, envelope] = item("loading");
    // T2854: with the bodies' arrows, one per segment of their source lines.
    const segments = a.geometry.bodies.reduce((n, b) => n + b.nodes.length - 1, 0);
    assert.strictEqual(arrows.segments.length, vortices + segments);
    assert.strictEqual(segments > 0, sample === "bd");
    // Thin green lines are the heading's numbers; a dot is PLOTGEOM's loop to
    // LN, one past the last segment, which has no loading.
    const from = arrows.segments.map(([p]) => loading.at(p));
    const stray = (l: AvlLine) =>
      l.points.every(([x, y]) => x === l.points[0][0] && y === l.points[0][1]) &&
      !from.some(([x, y]) => Math.hypot(x - l.points[0][0], y - l.points[0][1]) <= TOL);
    const loads = loading.lines.filter((l) => l.colour === COLOURS.green && l.width > 1);
    assert.strictEqual(loads.filter(stray).length, a.geometry.bodies.length);
    const drawn = loading.same("green", arrows.segments, (l) => l.width > 1 && !stray(l));
    assert.strictEqual(drawn, vortices + segments);
    const older = { cases: [{ ...a.case, bodies: undefined }] };
    assert.deepStrictEqual(
      m.itemLines("loading", a.geometry, a.items, older).groups[0].segments,
      arrows.segments.slice(0, vortices),
      "a run without the bodies' loading",
    );
    loading.same("red", envelope.segments);
    assert.deepStrictEqual(m.itemLines("loading", a.geometry, a.items, null).groups, []);
    const twice = m.itemLines("loading", a.geometry, a.items, result, 2).groups[0].segments;
    twice.forEach(([p, q], k) => {
      const [, end] = arrows.segments[k];
      q.forEach((v, c) => assert.ok(Math.abs(v - p[c] - 2 * (end[c] - p[c])) < 1e-12));
    });
  });

  test(`T2851: ${sample}'s axes and reference point are AVL's`, async () => {
    const m = await load();
    const a = answers(sample);
    const { groups, numbers } = m.itemLines("axes", a.geometry, a.items, { cases: [a.case] });
    const paper = new Paper(a, sample, "whole-axes");
    assert.deepStrictEqual(
      groups.map((g) => g.colour),
      ["darkgreen", "red"],
    );
    assert.strictEqual(paper.same("red", groups[1].segments), 3);
    paper.contains("darkgreen", groups[0].segments);
    assert.ok(numbers.length > 5 && numbers.every((n) => n.text !== "0"));
    // Before a run the cross is at the file's reference point.
    const moved = structuredClone(a.items);
    moved.reference.xyz = [9, 8, 7];
    const [, cross] = m.itemLines("axes", a.geometry, moved, null).groups;
    cross.segments.forEach(([p, q]) => {
      const middle = p.map((v, k) => (v + q[k]) / 2);
      middle.forEach((v, k) => assert.ok(Math.abs(v - moved.reference.xyz[k]) < 1e-12));
    });
  });
}

for (const sample of ["vanilla", "bd"]) {
  test(`T2852: ${sample}'s numbers are AVL's, and those behind a surface are hidden as AVL hides them`, async () => {
    const m = await load();
    const a = answers(sample);
    const numbers = (id: string) => {
      const { groups, numbers: labels } = m.itemLines(id, a.geometry, a.items, null);
      assert.deepStrictEqual(groups, []);
      return labels;
    };
    const [surfaces, strips, vortices, bodies] = ["surface", "strip", "vortex", "body"].map((s) =>
      numbers(`${s}Numbers`),
    );
    assert.strictEqual(surfaces.length, a.geometry.surfaces.length);
    assert.strictEqual(bodies.length, a.geometry.bodies.length);
    for (const all of [surfaces, strips, vortices, bodies]) {
      all.forEach((l, k) => assert.strictEqual(l.text, String(k + 1)));
    }

    // PLOTGEOM takes the strips of an image last first.
    let first = 1;
    const order = a.geometry.surfaces.flatMap((s) => {
      const own = s.strips.map((_, j) => first + j);
      first += own.length;
      return s.image ? own.reverse() : own;
    });
    const drawn = (all: Label[]) => order.flatMap((j) => all.filter((l) => l.strip === j));
    const whole = new Paper(a, sample, "whole-numbers");
    whole.numbered("cyan", drawn(strips));
    whole.numbered("red", drawn(vortices));
    [...surfaces, ...bodies].forEach((l) => assert.ok(whole.labelled("text", l), l.text));

    const project = viewed(-45, 20);
    const triangles = m.hidingTriangles(a.geometry, project);
    assert.strictEqual(triangles.length, 2 * strips.length);
    const seen = (l: Label) => l.strip === null || m.seen(project(l.at), l.strip, triangles);
    const hidden = whole.sheet("geometry-numbers");
    hidden.numbered("cyan", drawn(strips).filter(seen));
    hidden.numbered("red", drawn(vortices).filter(seen));
    [...surfaces, ...bodies].forEach((l) => assert.strictEqual(hidden.labelled("text", l), seen(l), l.text));
    const kept = [strips, vortices].map((all) => [all.length, all.filter(seen).length]);
    assert.deepStrictEqual(
      kept,
      {
        vanilla: [
          [41, 39],
          [294, 282],
        ],
        bd: [
          [83, 81],
          [484, 473],
        ],
      }[sample],
    );
  });
}

test("T2852: a number behind the wing is hidden from above, not from below", async () => {
  const m = await load();
  const strip = {
    strips: [
      [
        [0, 0, 0],
        [0, 1, 0],
        [1, 1, 0],
        [1, 0, 0],
      ],
    ],
  };
  const geometry = { surfaces: [strip] };
  const above = m.hidingTriangles(geometry, (p) => p);
  const below = m.hidingTriangles(geometry, ([x, y, z]) => [x, -y, -z]);
  const under: Point = [0.4, 0.3, -1];
  assert.strictEqual(m.seen(under, 0, above), false);
  assert.strictEqual(m.seen([0.4, -0.3, 1], 0, below), true);
  assert.strictEqual(m.seen(under, 1, above), true, "its own strip hides nothing");
  assert.strictEqual(m.seen([0.4, 0.3, 1], 0, above), true, "in front");
  assert.strictEqual(m.seen([1.4, 0.3, -1], 0, above), true, "beside");
  assert.strictEqual(m.seen([0.9, 0.9, -1], 0, above), false, "the second triangle");
  // Edge on, a triangle hides nothing.
  assert.strictEqual(
    m.seen(
      [0.4, 0, -1],
      0,
      m.hidingTriangles(geometry, ([x, , z]) => [x, z, 0]),
    ),
    true,
  );
});

test("T2853: with surfaces and the body hidden, bd's plot is AVL's", async () => {
  const m = await load();
  const a = answers("bd");
  const result = { cases: [a.case] };
  const hidden = new Set(["surface/0", "surface/4", "body/0"]);
  const item = (id: string) => m.itemLines(id, a.geometry, a.items, result, 1, hidden);
  const plotted = {
    ...a,
    geometry: { surfaces: a.geometry.surfaces.filter((_, n) => !hidden.has(`surface/${n}`)), bodies: [] },
  };
  const paper = new Paper(plotted, "bd", "whole-some");
  const [arrows, envelope] = item("loading").groups;
  const from = arrows.segments.map(([p]) => paper.at(p));
  assert.ok(from.length > 200);
  assert.strictEqual(
    paper.same("green", arrows.segments, (l) => l.width > 1),
    arrows.segments.length,
  );
  paper.contains("red", [...envelope.segments, ...item("axes").groups[1].segments]);
  paper.contains("darkgreen", item("axes").groups[0].segments);
  paper.same("magenta", item("bound").groups[0].segments);
  const numbers = ["surface", "strip", "vortex", "body"].map((s) => item(`${s}Numbers`).numbers);
  const [surfaces, strips, vortices, bodies] = numbers;
  assert.deepStrictEqual(
    surfaces.map((l) => l.text),
    ["2", "3", "4"],
  );
  assert.deepStrictEqual(bodies, []);
  const order = a.geometry.surfaces.flatMap((s, n) => {
    const own = strips.filter((l) => on(a, l.strip ?? 0) === n);
    return s.image ? own.reverse() : own;
  });
  assert.strictEqual(order.length, strips.length);
  paper.numbered("cyan", order);
  const triangles = m.hidingTriangles(a.geometry, viewed(-45, 20), hidden);
  assert.strictEqual(triangles.length, 2 * strips.length);
  const seen = (l: Label) => m.seen(viewed(-45, 20)(l.at), l.strip ?? 0, triangles);
  const sheet = paper.sheet("geometry-some");
  sheet.numbered("cyan", order.filter(seen));
  vortices.forEach((l) => assert.ok(!seen(l) || sheet.labelled("red", l), l.text));
  surfaces.forEach((l) => assert.strictEqual(sheet.labelled("text", l), seen(l), l.text));

  // GLIMS of every part is the server's; of none, the server's stands in.
  const all = m.parts(a.geometry);
  assert.deepStrictEqual(
    all.map((p) => p.key),
    [...a.geometry.surfaces.map((_, n) => `surface/${n}`), "body/0"],
  );
  assert.strictEqual(all[1].label, `2 ${a.geometry.surfaces[1].name}`);
  const whole = m.plottedLimits(a.geometry, new Set());
  assert.deepStrictEqual(whole, a.items.limits);
  const none = new Set(all.map((p) => p.key));
  assert.strictEqual(m.plottedLimits(a.geometry, none), null);
  for (const id of Object.keys(m.ITEMS).filter((k) => k !== "axes")) {
    const { groups, numbers: left } = m.itemLines(id, a.geometry, a.items, result, 1, none);
    assert.ok(left.length === 0 && groups.every((g) => g.segments.length === 0), id);
  }
});

test("T2855: bd's off-body flow is AVL's", async () => {
  const m = await load();
  const a = answers("bd");
  const survey = JSON.parse(fs.readFileSync(path.join(PLOTS, "bd", "survey.json"), "utf8")) as {
    points: { point: Point; velocity: Point }[];
  };
  const at = survey.points.map((p) => p.point);
  assert.strictEqual(at.length, 20);
  const item = (id: string) => m.itemLines(id, a.geometry, a.items, { cases: [a.case] }, 1, new Set(), survey);
  const [arrows, marks] = item("flow").groups;
  assert.deepStrictEqual([arrows.colour, marks.colour], ["cyan", "cyan"]);
  assert.strictEqual(arrows.segments.length, 5 * 20);
  const { numbers } = item("flowNumbers");
  assert.deepStrictEqual(
    numbers.map((l) => l.text),
    at.map((_, k) => String(k + 1)),
  );
  const paper = new Paper(a, "bd", "whole-flow", -45, 20, at);
  // AVL's cross on each point has a fixed size on the paper, 0.3 of a digit.
  const cross = (l: AvlLine) => {
    const [[ax, ay], [bx, by]] = l.points;
    return l.points.length === 2 && (ax === bx || ay === by) && [22, 23].includes(Math.abs(bx - ax + by - ay));
  };
  const crosses = paper.lines.filter((l) => l.colour === COLOURS.cyan && cross(l));
  assert.strictEqual(crosses.length, 2 * 20);
  crosses.forEach(({ points: [p, q] }, k) => {
    const [x, y] = paper.at(at[Math.floor(k / 2)]);
    assert.ok(Math.hypot((p[0] + q[0]) / 2 - x, (p[1] + q[1]) / 2 - y) <= TOL, `cross ${k}`);
  });
  // PLOTGEOM draws the arrows up to each point again with it.
  assert.strictEqual(
    paper.same("cyan", arrows.segments, (l) => !cross(l)),
    (5 * 20 * 21) / 2,
  );
  numbers.forEach((l) => assert.ok(paper.labelled("text", l), l.text));
  // The numbers of the points behind the fin are drawn too.
  const sheet = paper.sheet("geometry-flow");
  numbers.forEach((l) => assert.ok(sheet.labelled("text", l), l.text));
  // The axes reach the points (GLIMS).
  paper.contains("darkgreen", item("axes").groups[0].segments);
  const reach = (points?: Point[]) => m.plottedLimits(a.geometry, new Set(), points)?.max[0] ?? NaN;
  assert.deepStrictEqual([reach(at), reach([])], [60, a.items.limits.max[0]]);
  assert.ok(reach([]) < 60);
  const far = { points: [{ point: [200, 0, 0], velocity: [1, 0, 0] }] };
  const [long] = m.itemLines("axes", a.geometry, a.items, null, 1, new Set(), far).groups;
  assert.ok(Math.max(...long.segments.flat().map((q) => q[0])) >= 200);

  for (const id of ["flow", "flowNumbers"]) {
    const { groups, numbers: labels } = m.itemLines(id, a.geometry, a.items, { cases: [a.case] });
    assert.deepStrictEqual([groups, labels], [[], []], "no survey yet");
    assert.ok(m.needsSurvey(["chords", id]));
  }
  assert.ok(!m.needsSurvey(Object.keys(m.ITEMS).filter((id) => !id.startsWith("flow"))));
  assert.match(
    m.surveyLabel(survey, 2) ?? "",
    /^Point 3: V\/Vinf [01]\.\d{4}, alpha -?\d+\.\d\d°, beta -?\d+\.\d\d°, Cp -?\d\.\d{4}$/,
  );
  assert.strictEqual(m.surveyLabel(survey, 20), null);
  assert.strictEqual(m.surveyLabel(null, 0), null);
  // The points it starts with: across the wake, a chord behind bd's tail.
  assert.strictEqual(
    m.defaultSurvey({ limits: { min: [-5, -10, 0], max: [20.12345, 10, 2] }, reference: { Cref: 2 } }),
    "22.12,-10,-1.5:22.12,10,-1.5:22.12,10,3.5:22.12,-10,3.5:9:5",
  );
});

test("T2853: hidden parts keep to their names, and toggle together", async () => {
  const m = (await import(pathToFileURL(path.join(ROOT, "media", "geometry-scene.js")).href)) as {
    hiddenParts(geometry: unknown, hidden: unknown[]): Set<string>;
    toggledParts(geometry: unknown, hidden: unknown[], keys: string[], on?: boolean): unknown[];
  };
  const geometry = {
    surfaces: [{ name: "Wing" }, { name: "Wing (YDUP)" }, { name: "Fin" }],
    bodies: [{ name: "Pod" }],
  };
  const [wing, image, fin, pod] = [
    { key: "surface/0", label: "1 Wing" },
    { key: "surface/1", label: "2 Wing (YDUP)" },
    { key: "surface/2", label: "3 Fin" },
    { key: "body/0", label: "Body 1 Pod" },
  ];
  const pair = [wing.key, image.key];
  assert.deepStrictEqual(m.toggledParts(geometry, [], pair), [wing, image]);
  assert.deepStrictEqual(m.toggledParts(geometry, [pod, image], pair), [wing, image, pod], "one was shown: hide both");
  assert.deepStrictEqual(m.toggledParts(geometry, [wing, image, pod], pair), [pod]);
  assert.deepStrictEqual(m.toggledParts(geometry, [fin], [fin.key], false), [fin]);
  assert.deepStrictEqual(m.toggledParts(geometry, [fin], [fin.key], true), []);
  assert.deepStrictEqual([...m.hiddenParts(geometry, [fin, pod])], [fin.key, pod.key]);
  // An edit that puts another surface there shows it.
  const edited = { surfaces: [{ name: "Wing" }, { name: "Tail" }, { name: "Fin" }], bodies: [] };
  assert.deepStrictEqual([...m.hiddenParts(edited, [wing, image, fin, pod])], [wing.key, fin.key]);
  assert.deepStrictEqual([...m.hiddenParts(null, [wing])], []);
});

test("T2856: without perspective the camera shows points where VIEWPROJ puts them", async () => {
  interface View {
    target: Point;
    distance: number;
    azimuth: number;
    elevation: number;
  }
  interface Camera {
    right: number;
    top: number;
    near: number;
    far: number;
  }
  const s = (await import(pathToFileURL(path.join(ROOT, "media", "geometry-scene.js")).href)) as {
    VIEWS: Record<string, { azimuth: number; elevation: number }>;
    anglesText(view: { azimuth: number; elevation: number }): string;
    parsedAngles(text: string): { azimuth: number; elevation: number } | null;
    pointCamera(camera: Camera, view: View, fov: number, aspect: number, reach: number): void;
    inView(p: Point, view: View, fov: number, aspect: number, perspective: boolean): boolean;
  };
  const three = (await import(
    pathToFileURL(path.join(ROOT, "node_modules", "three", "build", "three.module.js")).href
  )) as {
    OrthographicCamera: new () => Camera;
    PerspectiveCamera: new () => Camera;
    Vector3: new (...p: Point) => { project(c: Camera): { x: number; y: number; z: number } };
  };
  const a = answers("bd");
  const corners = a.geometry.surfaces.flatMap((q) => q.strips.flat());
  const target: Point = [12, -3, 4];
  const view = { target, distance: 90 };
  for (const [azimuth, elevation] of [
    [-45, 20],
    [30, 40],
    [160, -65],
  ]) {
    const angles = s.parsedAngles(`${azimuth} ${elevation}`);
    assert.ok(angles);
    assert.strictEqual(s.anglesText(angles), `${azimuth} ${elevation}`);
    const camera = new three.OrthographicCamera();
    s.pointCamera(camera, { ...view, ...angles }, 40, 1.6, 500);
    // VIEWINIT's degree is Fortran's 0.01745329: here the exact one.
    const project = viewed(azimuth, elevation, Math.PI / 180);
    const middle = project(target);
    for (const p of corners) {
      const [x, y, z] = project(p).map((v, k) => v - middle[k]);
      const seen = new three.Vector3(...p).project(camera);
      assert.ok(Math.abs(seen.x * camera.right - x) < 1e-12 * 90, `${p}: ${seen.x * camera.right} for ${x}`);
      assert.ok(Math.abs(seen.y * camera.top - y) < 1e-12 * 90, `${p}: ${seen.y * camera.top} for ${y}`);
      // Nearer points before farther ones, over the reach either way.
      assert.ok(Math.abs(-seen.z * 500 - z) < 1e-12 * 500, `${p}: ${-seen.z * 500} for ${z}`);
      assert.strictEqual(
        s.inView(p, { ...view, ...angles }, 40, 1.6, false),
        Math.abs(seen.x) <= 1 && Math.abs(seen.y) <= 1,
      );
    }
    // With perspective the target's plane is as large.
    const deep = new three.PerspectiveCamera();
    s.pointCamera(deep, { ...view, ...angles }, 40, 1.6, 500);
    const up = [0, 0, 1].map((v, k) => target[k] + v) as Point;
    const [near, flat] = [deep, camera].map((c) => new three.Vector3(...up).project(c).y);
    assert.ok(Math.abs(near - flat) < 0.02 * Math.abs(flat), `${near} and ${flat}`);
  }

  assert.strictEqual(s.anglesText(s.VIEWS.iso), "-45 20");
  assert.strictEqual(s.anglesText(s.VIEWS.front), "0 0");
  assert.strictEqual(s.anglesText(s.VIEWS.top), "180 90");
  assert.strictEqual(s.anglesText(s.VIEWS.side), "-90 0");
  assert.strictEqual(s.anglesText({ azimuth: 7, elevation: -0.0001 }), "-41.1 0");
  assert.deepStrictEqual(s.parsedAngles(" 0 , -90 "), { azimuth: -0, elevation: -s.VIEWS.top.elevation });
  for (const bad of ["", "10", "10 x", "10 20 30", "0 91", "NaN 0", "Infinity 0", ","]) {
    assert.strictEqual(s.parsedAngles(bad), null, bad);
  }
});

test("T2859: a drawing fits the panel at the camera's angles", async () => {
  interface View {
    target: Point;
    distance: number;
  }
  const s = (await import(pathToFileURL(path.join(ROOT, "media", "geometry-scene.js")).href)) as {
    VIEWS: Record<string, { azimuth: number; elevation: number }>;
    FIT: number;
    fittedView(
      g: unknown,
      hidden: Set<string>,
      angles: object,
      fov: number,
      aspect: number,
      deep: boolean,
    ): View | null;
    pointCamera(camera: object, view: object, fov: number, aspect: number, reach: number): void;
  };
  const three = (await import(
    pathToFileURL(path.join(ROOT, "node_modules", "three", "build", "three.module.js")).href
  )) as {
    OrthographicCamera: new () => object;
    PerspectiveCamera: new () => object;
    Vector3: new (...p: Point) => { project(c: object): { x: number; y: number } };
  };
  const { geometry } = answers("bd");
  const nodes = geometry.bodies.flatMap((b) => b.nodes.map((n) => n.slice(0, 3) as Point));
  const tail = new Set(["surface/0", "surface/1", "body/0"]);
  for (const hidden of [new Set<string>(), tail]) {
    const points = [
      ...geometry.surfaces.flatMap((q, n) => (hidden.has(`surface/${n}`) ? [] : q.strips.flat())),
      ...(hidden.has("body/0") ? [] : nodes),
    ];
    for (const angles of [...Object.values(s.VIEWS), { azimuth: 2, elevation: -1 }]) {
      for (const aspect of [0.4, 1, 1.8]) {
        for (const deep of [false, true]) {
          const view = s.fittedView(geometry, hidden, angles, 40, aspect, deep);
          assert.ok(view);
          const camera = deep ? new three.PerspectiveCamera() : new three.OrthographicCamera();
          s.pointCamera(camera, { ...angles, ...view }, 40, aspect, 1e4);
          const seen = points.map((p) => new three.Vector3(...p).project(camera));
          const outermost = Math.max(...seen.map((p) => Math.max(Math.abs(p.x), Math.abs(p.y))));
          const what = JSON.stringify([[...hidden], angles, aspect, deep, outermost]);
          assert.ok(Math.abs(outermost - s.FIT) < 1e-9, what);
          if (!deep) {
            // Centred, both ways.
            for (const v of [seen.map((p) => p.x), seen.map((p) => p.y)]) {
              assert.ok(Math.abs(Math.max(...v) + Math.min(...v)) < 1e-9, what);
            }
          }
        }
      }
    }
  }
  const all = new Set([0, 1, 2, 3, 4].map((n) => `surface/${n}`).concat("body/0"));
  assert.strictEqual(s.fittedView(geometry, all, s.VIEWS.iso, 40, 1, false), null);
  assert.strictEqual(s.fittedView(null, new Set(), s.VIEWS.iso, 40, 1, false), null);
  const point = { surfaces: [{ strips: [[[1, 2, 3]]] }], bodies: [] };
  assert.ok((s.fittedView(point, new Set(), s.VIEWS.iso, 40, 1, false)?.distance ?? 0) > 0);
});

/** The surface (from 0) strip `strip` (from 1) lies on. */
function on(a: Answers, strip: number): number {
  let last = 0;
  return a.geometry.surfaces.findIndex((s) => strip <= (last += s.strips.length));
}
