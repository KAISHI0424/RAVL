// T2847 to T2854: what AVL's geometry plot draws besides the panels
// (aplotvl.f PLOTGEOM's switches), for the 3D view's Show menu: which lines
// each item is, in the file's axes and length unit. Free of three.js and the
// DOM, so the unit tests compare the lines with AVL's own hardcopies
// (tests/data/plots).

import { fixed } from "./numbers.js";
import { axisAdjust } from "./trefftz.js";

/**
 * The Show menu's items in its order: `{label, run, bodies}`, `run` true for
 * one that needs a run's results, `bodies` for one of a model with bodies,
 * (T1640) `still` for one that a mode's animation doesn't move, (T2694)
 * `solve` for one that needs a solve of its own, and (T2886) `scale` for one
 * of arrows: its box's label and the length at 1, AVL's. The vortex forces
 * are VOLAR's own: AVL prints them (FE) and draws their part along the normal.
 */
export const ITEMS = {
  chords: { label: "Chord lines" },
  bound: { label: "Bound vortex legs" },
  trailing: { label: "Trailing vortex legs" },
  camber: { label: "Camber lines" },
  points: { label: "Control points" },
  normals: {
    label: "Normal vectors",
    scale: { label: "Normal vector scale", length: "the smaller of 0.3 Cref and 0.06 Bref" },
  },
  loading: {
    label: "Loading",
    run: true,
    scale: { label: "Loading arrow scale", length: "the smaller of 0.4 Cref and 0.1 Bref for a Delta Cp of 1" },
  },
  forces: {
    label: "Vortex forces",
    run: true,
    solve: true,
    scale: {
      label: "Vortex force scale",
      length: "the loading arrow's for the freestream's dynamic pressure on a panel of the mean size",
    },
  },
  source: { label: "Body source lines", bodies: true },
  axes: { label: "Axes and reference point", still: true },
  surfaceNumbers: { label: "Surface numbers" },
  stripNumbers: { label: "Strip numbers" },
  vortexNumbers: { label: "Vortex numbers" },
  bodyNumbers: { label: "Body numbers", bodies: true },
  flow: {
    label: "Off-body flow",
    run: true,
    survey: true,
    still: true,
    scale: { label: "Off-body arrow scale", length: "the smaller of 0.3 Cref and 0.06 Bref for the freestream" },
  },
  flowNumbers: { label: "Off-body point numbers", run: true, survey: true, still: true },
};

/** T2886: the items with a scale box, and each one's scale in AVL's plot. */
export const AVL_SCALES = Object.fromEntries(
  Object.entries(ITEMS)
    .filter(([, { scale }]) => scale !== undefined)
    .map(([id]) => [id, 1]),
);

/** T2855: whether one of the Show menu's `ids` needs the flow at points off the model (`volar survey`). */
export const needsSurvey = (ids) => ids.some((id) => ITEMS[id]?.survey === true);

/**
 * T2855: the points a survey starts with, as the points box takes them: 9 by
 * 5 on a plane across the wake a chord behind the model, as wide as it and
 * a quarter as high, of `items`' limits (to four digits).
 */
export function defaultSurvey({ limits: { min, max }, reference: { Cref } }) {
  const x = max[0] + Cref;
  const half = 0.125 * Math.max(max[1] - min[1], Cref);
  const middle = 0.5 * (min[2] + max[2]);
  const corner = (y, z) => [x, y, z].map((v) => String(Number(v.toPrecision(4)))).join(",");
  const [low, high] = [middle - half, middle + half];
  return `${[corner(min[1], low), corner(max[1], low), corner(max[1], high), corner(min[1], high)].join(":")}:9:5`;
}

/** T2855: what the hovered point `n` (from 0) of a survey shows. */
export function surveyLabel(survey, n) {
  const p = survey?.points?.[n];
  if (p === undefined) {
    return null;
  }
  const [speed, alpha, beta, cp] = [p.speed, p.alpha, p.beta, p.cp0].map(Number);
  return `Point ${n + 1}: V/Vinf ${fixed(speed, 4)}, alpha ${fixed(alpha, 2)}°, beta ${fixed(beta, 2)}°, Cp ${fixed(cp, 4)}`;
}

/** T2853: a surface's or body's key in `hidden`: its kind and place in the geometry (images included). */
export const partKey = (kind, n) => `${kind}/${n}`;

/** T2853: the drawing's surfaces and bodies as AVL's `S` lists them: `[{key, kind, source, label}]`. */
export function parts(geometry) {
  const list = (kind, all, what) =>
    (all ?? []).map((p, n) => ({ key: partKey(kind, n), kind, source: p.source, label: `${what}${n + 1} ${p.name}` }));
  return [...list("surface", geometry?.surfaces, ""), ...list("body", geometry?.bodies, "Body ")];
}

/** GLIMS (limits.f): `{min, max}` of the surfaces and bodies not in `hidden` and (T2855) `points`; null of nothing. */
export function plottedLimits(geometry, hidden, points = []) {
  const ends = [
    ...geometry.surfaces
      .filter((_, n) => !hidden.has(partKey("surface", n)))
      .flatMap((s) => s.strips.map((q) => [q[0], q[3]])),
    ...geometry.bodies
      .filter((_, n) => !hidden.has(partKey("body", n)))
      .map((b) => [b.nodes[0], b.nodes[b.nodes.length - 1]]),
    points,
  ].flat();
  const of = (f) => [0, 1, 2].map((k) => ends.reduce((m, p) => f(m, p[k]), ends[0][k]));
  return ends.length === 0 ? null : { min: of(Math.min), max: of(Math.max) };
}

/** avl.f's CPFAC and ENFAC times CREF: the length of a loading arrow of DCP 1 and of a normal vector (OBFAC's: the freestream's). */
export function scales({ Cref, Bref }) {
  return { loading: Math.min(0.4 * Cref, 0.1 * Bref), normal: Math.min(0.3 * Cref, 0.06 * Bref) };
}

const add = (a, b, f = 1) => [a[0] + f * b[0], a[1] + f * b[1], a[2] + f * b[2]];

/** The run's case when its surfaces, strips and controls are `geometry`'s and `items`'; else undefined. */
function matching(geometry, items, result) {
  const c = result?.cases?.[0];
  const same =
    Array.isArray(c?.surfaces) &&
    c.surfaces.length === geometry.surfaces.length &&
    c.surfaces.every((s, n) => s.strips?.length === geometry.surfaces[n].spanwise) &&
    Array.isArray(c.controls) &&
    c.controls.length === items.controls.length;
  return same ? c : undefined;
}

/** `values` (numbers or points, one per element) with the run's control deflections: PLOTGEOM's ENC + ENC_D DELCON. */
function deflect(values, surface, key, run) {
  const controls = surface.deflected.map((d) => [d[key], Number(run.controls[d.control].deflection)]);
  return values.map((v, k) =>
    controls.reduce((sum, [per, by]) => (Array.isArray(v) ? add(sum, per[k], by) : sum + per[k] * by), v),
  );
}

/** Whether a control of the run turns a normal of `surface`. */
const turned = (surface, run) => surface.deflected.some((d) => Number(run.controls[d.control].deflection) !== 0);

/** The chord line at each strip edge of surface `s`: `[leading, trailing]`; an image's strips run the other way. */
export function chordLines(s) {
  const strips = s.image ? [...s.strips].reverse() : s.strips;
  const last = strips[strips.length - 1];
  return last === undefined ? [] : [...strips.map((q) => [q[0], q[3]]), [last[1], last[2]]];
}

/** An "x" in the strip's plane at `at`, as PLOTGEOM marks a point. */
function mark(at, [ny, nz], size) {
  const [a, b] = [
    [size, -nz * size, ny * size],
    [-size, -nz * size, ny * size],
  ];
  return [
    [add(at, a, -1), add(at, a)],
    [add(at, b, -1), add(at, b)],
  ];
}

/** A mark at `at`: a line `half` to each side along each axis. */
const plusSign = (at, half) =>
  [0, 1, 2].map((k) => {
    const arm = [0, 1, 2].map((c) => (c === k ? half : 0));
    return [add(at, arm, -1), add(at, arm)];
  });

/** The segments of body `b`'s source line, front to back. */
const sourceLine = (b) => b.nodes.slice(1).map((n, l) => [b.nodes[l].slice(0, 3), n.slice(0, 3)]);

/** The bodies' loading arrows of the run: `DCPB` from each source segment's middle; none from a run without it. */
function bodyLoading(geometry, run, length, hidden) {
  if (run.bodies?.length !== geometry.bodies.length) {
    return [];
  }
  return geometry.bodies.flatMap((b, n) =>
    hidden.has(partKey("body", n))
      ? []
      : sourceLine(b).flatMap(([p, q], l) => {
          const at = add(p, add(q, p, -1), 0.5);
          const dcp = run.bodies[n].dcp[l];
          return dcp === undefined ? [] : [[at, add(at, dcp.map(Number), length)]];
        }),
  );
}

/** The mean area of the panels of `surfaces`, from their strips' corners. */
function meanPanel(surfaces) {
  const area = ([a, b, c, d]) => {
    const [p, q] = [add(c, a, -1), add(d, b, -1)];
    return 0.5 * Math.hypot(p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]);
  };
  const total = surfaces.reduce((sum, s) => sum + s.strips.reduce((of, q) => of + area(q), 0), 0);
  return total / surfaces.reduce((n, s) => n + s.legCentres.length, 0);
}

/** T2694: the vector `v` drawn from `at`, with a head of two strokes in its plane with the x axis. */
function forceArrow(at, v) {
  const size = Math.hypot(...v);
  const across = Math.hypot(v[1], v[2]);
  // Across the vector, towards x (towards y for one along x).
  const side = across > 1e-6 * size ? [across, (-v[0] * v[1]) / across, (-v[0] * v[2]) / across] : [0, size, 0];
  const [end, neck] = [add(at, v), add(at, v, 0.85)];
  return [
    [at, end],
    [end, add(neck, side, 0.05)],
    [end, add(neck, side, -0.05)],
  ];
}

/** PLOTGEOM's place of a body's number: the middle of the segment before its middle node. */
function bodyMiddle({ nodes }) {
  const l = Math.max(Math.floor((nodes.length - 1) / 2) - 1, 0);
  const [p, q] = [nodes[l], nodes[l + 1] ?? nodes[l]].map((n) => n.slice(0, 3));
  return add(p, add(q, p, -1), 0.5);
}

/** A normal vector from `at`, with PLOTGEOM's arrow head. */
function arrow(at, n, length) {
  const [end, neck] = [add(at, n, length), add(at, n, 0.8 * length)];
  const half = [0.05 * length, 0, 0];
  return [
    [at, end],
    [end, add(neck, half)],
    [end, add(neck, half, -1)],
  ];
}

/** The strips' numbers: the first strip's of each surface, from 1. */
function firstStrips(surfaces) {
  let next = 1;
  return surfaces.map((s) => (next += s.strips.length) - s.strips.length);
}

/**
 * T2852: HIDINIT's triangles (limits.f): two of each strip, as `project`
 * (a point to `[x, y, z]`, z growing towards the viewer) sees them, with the
 * strip's number; none of a surface in `hidden`.
 */
export function hidingTriangles(geometry, project, hidden = new Set()) {
  const first = firstStrips(geometry.surfaces);
  return geometry.surfaces.flatMap((s, n) =>
    (hidden.has(partKey("surface", n)) ? [] : s.strips).flatMap((q, j) => {
      const [le1, le2, te2, te1] = q.map(project);
      return [
        [le1, te1, le2],
        [le2, te1, te2],
      ].map((corners) => ({ id: first[n] + j, corners }));
    }),
  );
}

/**
 * HIDPNT (hidden.f): whether the projected point `[x, y, z]` is seen: no
 * triangle covers it but those of strip `id` (0 for a point of none).
 */
export function seen([x, y, z], id, triangles) {
  return !triangles.some(({ id: own, corners: [a, b, c] }) => {
    if (own === id || Math.max(a[2], b[2], c[2]) <= z) {
      return false;
    }
    const det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if (det === 0) {
      return false;
    }
    const xi = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / det;
    const eta = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / det;
    return xi > 0 && eta > 0 && xi + eta <= 1 && z - a[2] - xi * (b[2] - a[2]) - eta * (c[2] - a[2]) <= 0;
  });
}

/** AXLIMS (limits.f): each axis' `{min, max, step}` for the geometry limits `{min, max}`. */
export function axisLimits({ min, max }) {
  const low = min.map((v) => Math.min(v, 0));
  const high = max.map((v) => Math.max(v, 0));
  const span = Math.max(...low.map((v, k) => high[k] - v));
  return low.map((v, k) =>
    high[k] - v < 0.25 * span
      ? axisAdjust(Math.min(v, -0.125 * span), Math.max(high[k], 0.125 * span))
      : axisAdjust(v, high[k]),
  );
}

/**
 * The axes' lines and their numbers (`{text, at}`, not at 0), and the cross
 * at the reference point `xyz`: PLOTGEOM's LAXESPLT.
 */
export function axesLines(limits, xyz) {
  const axes = axisLimits(limits);
  const tick = 0.08 * Math.min(...axes.map((a) => a.step));
  const on = (axis, v) => [0, 1, 2].map((k) => (k === axis ? v : 0));
  const lines = [];
  const numbers = [];
  axes.forEach((a, axis) => {
    const count = Math.round((a.max - a.min) / a.step);
    for (let k = 0; k <= count; k++) {
      const v = a.min + a.step * k;
      if (k > 0) {
        lines.push([on(axis, a.min + a.step * (k - 1)), on(axis, v)]);
      }
      for (const other of [0, 1, 2].filter((o) => o !== axis)) {
        lines.push([add(on(axis, v), on(other, -0.5 * tick)), add(on(axis, v), on(other, 0.5 * tick))]);
      }
      if (Math.abs(v) > 1e-9 * a.step) {
        numbers.push({
          text: String(Number(v.toPrecision(6))),
          at: axis === 2 ? on(axis, v) : add(on(axis, v), [0, 0, -1.8 * tick]),
          colour: "darkgreen",
          size: 1,
          strip: 0,
        });
      }
    }
  });
  const cross = [0, 1, 2].map((k) => [add(xyz, on(k, -0.7 * tick)), add(xyz, on(k, 0.7 * tick))]);
  return { lines, numbers, cross };
}

/**
 * Item `id`'s lines for the `volar/geometry` answer `geometry`, the
 * `volar/geometryItems` answer `items` and the file's last run `result`
 * (`volar solve --json`, or null): `{groups: [{colour, segments: [[from,
 * to], ...]}], numbers: [{text, at, colour, size, strip}]}`, colours by AVL's
 * names, the group AVL draws last being last, a number's size by AVL's
 * (1 for a strip's) and `strip` the one it lies on, for `seen`. No groups when the answers don't match, or
 * without the run an item needs. `scale` stretches the item's arrows, if it has any;
 * the surfaces and bodies in `hidden` (`partKey`s) are left out, the others
 * keeping their numbers (T2853). `survey` is the `volar survey --json` whose
 * points are drawn too, or null (T2855).
 */
export function itemLines(id, geometry, items, result, scale = 1, hidden = new Set(), survey = null) {
  const none = { groups: [], numbers: [] };
  if (
    geometry?.status !== "loaded" ||
    items?.status !== "loaded" ||
    items.surfaces.length !== geometry.surfaces.length ||
    items.surfaces.some((s, n) => s.normals.length !== geometry.surfaces[n].panels.length)
  ) {
    return none;
  }
  const run = matching(geometry, items, result);
  const { Cref, Bref } = items.reference;
  const lengths = scales(items.reference);
  const normal = lengths.normal * scale;
  const surfaces = geometry.surfaces.map((s, n) => ({ ...items.surfaces[n], ...s }));
  const each = (f) => surfaces.flatMap((s, n) => (hidden.has(partKey("surface", n)) ? [] : f(s, n)));
  const bodies = geometry.bodies.filter((_, n) => !hidden.has(partKey("body", n)));
  const one = (colour, segments) => ({ groups: [{ colour, segments }], numbers: [] });
  const both = (first, second) => ({ groups: [first, second], numbers: [] });
  switch (id) {
    case "chords":
      return one("text", each(chordLines));
    case "bound":
      return one(
        "magenta",
        each((s) => s.boundLegs),
      );
    case "trailing":
      return one(
        "text",
        each((s) => (s.wake ? chordLines(s).map(([, te]) => [te, add(te, [2 * Bref, 0, 0])]) : [])),
      );
    case "points": {
      const size = 0.01 * Math.min(Cref, 0.5 * Bref);
      const marks = (key) =>
        each((s) => s[key].flatMap((at, k) => mark(at, s.stripNormals[Math.floor(k / s.chordwise)], size)));
      return both(
        { colour: "yellow", segments: marks("controlPoints") },
        { colour: "orange", segments: marks("legCentres") },
      );
    }
    case "normals": {
      const arrows = (s, normals) => normals.flatMap((n, k) => arrow(s.controlPoints[k], n, normal));
      return both(
        {
          colour: "orange",
          segments: each((s) =>
            run !== undefined && turned(s, run) ? arrows(s, deflect(s.normals, s, "normals", run)) : [],
          ),
        },
        { colour: "blue", segments: each((s) => arrows(s, s.normals)) },
      );
    }
    case "camber": {
      const lines = (s, slopes) =>
        s.leadingEdges.flatMap((le, j) => {
          const [ny, nz] = s.stripNormals[j];
          let at = le;
          return Array.from({ length: s.chordwise }, (_, i) => {
            const k = j * s.chordwise + i;
            const from = at;
            const rise = -s.lengths[k] * slopes[k];
            at = add(from, [s.lengths[k], rise * ny, rise * nz]);
            return [from, at];
          });
        });
      return both(
        {
          colour: "orange",
          segments: each((s) =>
            run !== undefined && turned(s, run) ? lines(s, deflect(s.slopes, s, "slopes", run)) : [],
          ),
        },
        { colour: "cyan", segments: each((s) => lines(s, s.slopes)) },
      );
    }
    case "loading": {
      if (run === undefined || !run.surfaces.every((s) => s.strips.every((t) => Array.isArray(t.dcp)))) {
        return none;
      }
      const ends = surfaces.map((s, n) =>
        s.legCentres.map((at, k) => {
          const j = Math.floor(k / s.chordwise);
          const [ny, nz] = s.stripNormals[j];
          const length = Number(run.surfaces[n].strips[j].dcp[k % s.chordwise]) * lengths.loading * scale;
          return [at, add(at, [0, ny, nz], length)];
        }),
      );
      return both(
        {
          colour: "green",
          segments: [...each((_, n) => ends[n]), ...bodyLoading(geometry, run, lengths.loading * scale, hidden)],
        },
        {
          colour: "red",
          segments: each((s, n) =>
            ends[n].flatMap(([, end], k) => (k % s.chordwise === 0 ? [] : [[ends[n][k - 1][1], end]])),
          ),
        },
      );
    }
    case "forces": {
      if (run === undefined || !run.surfaces.every((s) => s.strips.every((t) => Array.isArray(t.force)))) {
        return none;
      }
      const length = (lengths.loading * scale) / meanPanel(surfaces);
      const arrows = (s, n) =>
        s.legCentres.flatMap((at, k) => {
          const force = run.surfaces[n].strips[Math.floor(k / s.chordwise)].force[k % s.chordwise].map(Number);
          return force.every((f) => f === 0)
            ? []
            : forceArrow(
                at,
                force.map((f) => f * length),
              );
        });
      return one("purple", each(arrows));
    }
    case "source": {
      // AVL's plus sign on each node has a fixed size on the paper; here it is the points' in the model.
      const half = 0.02 * Math.min(Cref, 0.5 * Bref);
      const nodes = bodies.flatMap((b) => b.nodes.slice(0, -1).map((n) => n.slice(0, 3)));
      return both(
        { colour: "magenta", segments: bodies.flatMap(sourceLine) },
        {
          colour: "magenta",
          segments: nodes.flatMap((n) => plusSign(n, half)),
        },
      );
    }
    case "axes": {
      const at = (survey?.points ?? []).map((p) => p.point.map(Number));
      const limits = (hidden.size + at.length > 0 ? plottedLimits(geometry, hidden, at) : null) ?? items.limits;
      const { lines, numbers, cross } = axesLines(limits, run?.reference?.xyz ?? items.reference.xyz);
      return {
        groups: [
          { colour: "darkgreen", segments: lines },
          { colour: "red", segments: cross },
        ],
        numbers,
      };
    }
    case "surfaceNumbers": {
      const first = firstStrips(surfaces);
      return {
        groups: [],
        numbers: each((s, n) => {
          // PLOTGEOM's JMID; of a surface of one strip AVL takes the strip before it.
          const j = Math.max(Math.floor(s.strips.length / 2) - 1, 0);
          return s.strips.length === 0
            ? []
            : {
                text: String(n + 1),
                at: add(s.leadingEdges[j], [0.6 * s.chords[j], 0, 0]),
                colour: "text",
                size: 1.5,
                strip: first[n] + j,
              };
        }),
      };
    }
    case "stripNumbers": {
      const first = firstStrips(surfaces);
      return {
        groups: [],
        numbers: each((s, n) =>
          s.leadingEdges.map((le, j) => ({
            text: String(first[n] + j),
            at: add(le, [0.4 * s.chords[j], 0, 0]),
            colour: "cyan",
            size: 1,
            strip: first[n] + j,
          })),
        ),
      };
    }
    case "vortexNumbers": {
      const first = firstStrips(surfaces);
      const before = surfaces.map((_, n) => surfaces.slice(0, n).reduce((sum, s) => sum + s.legCentres.length, 0));
      return {
        groups: [],
        numbers: each((s, n) =>
          s.legCentres.map((at, k) => ({
            text: String(before[n] + k + 1),
            at: add(at, add(s.controlPoints[k], at, -1), 0.5),
            colour: "red",
            size: 0.7,
            strip: first[n] + Math.floor(k / s.chordwise),
          })),
        ),
      };
    }
    case "bodyNumbers":
      return {
        groups: [],
        numbers: geometry.bodies.flatMap((b, n) =>
          hidden.has(partKey("body", n))
            ? []
            : // AVL draws a body's number whatever is in front of it.
              { text: String(n + 1), at: bodyMiddle(b), colour: "text", size: 1.5, strip: null },
        ),
      };
    case "flow": {
      const half = 0.02 * Math.min(Cref, 0.5 * Bref);
      const size = normal;
      const points = (survey?.points ?? []).map((p) => [p.point.map(Number), p.velocity.map(Number)]);
      return points.length === 0
        ? none
        : both(
            {
              colour: "cyan",
              segments: points.flatMap(([at, v]) => {
                const [end, neck] = [add(at, v, size), add(at, v, 0.8 * size)];
                const heads = [
                  [0, 0.05 * size, 0],
                  [0, 0, 0.05 * size],
                ].flatMap((side) => [
                  [end, add(neck, side)],
                  [end, add(neck, side, -1)],
                ]);
                return [[at, end], ...heads];
              }),
            },
            { colour: "cyan", segments: points.flatMap(([at]) => plusSign(at, half)) },
          );
    }
    case "flowNumbers":
      return {
        groups: [],
        numbers: (survey?.points ?? []).map((p, n) => ({
          text: String(n + 1),
          at: p.point.map(Number),
          colour: "text",
          size: 1,
          // AVL draws these whatever is in front of them.
          strip: null,
        })),
      };
    default:
      return none;
  }
}
