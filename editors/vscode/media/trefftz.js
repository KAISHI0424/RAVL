// T2842, T2843: AVL's Trefftz plane plot (aplottp.f PLOTTP) of a solved run
// case: the span loading c cl / Cref, cl, cl normal to the strip and the
// induced angle over y or z, and the wake's trace seen from behind with each
// strip's loading as an arrow. The axis limits, the scales and the layout are
// AVL's; free of the DOM, so the unit tests compare them with AVL's own
// hardcopies (tests/data/plots).

import { fixed } from "./numbers.js";

/** PLOTTP's scales: the plot's height over its width, the part of the height left for the heading, and the induced angle's scale over the loads'. */
export const PLOTAR = 0.75;
const VTITLEFRAC = 0.15;
const WFAC = 0.5;
/** AVL's SAXFR: how far back on the chord a strip's normal is taken. */
const SAXFR = 0.25;

/** The curves in the order PLOTTP draws them: the strip value, AVL's colour name and its names. */
export const CURVES = [
  { key: "cl", name: "cl", label: "strip lift coefficient", colour: "orange", dash: "10 4" },
  {
    key: "cl_norm",
    name: "cl normal",
    label: "strip lift coefficient normal to the strip",
    colour: "red",
    dash: "5 3",
  },
  { key: "cnc", name: "c cl / Cref", label: "span loading", colour: "green", dash: "" },
  { key: "ai", name: "ai", label: "induced angle", colour: "blue", dash: "2 3" },
];

/**
 * `AXISADJ` (plotlib/plt_util.f): round limits for the range `min` to `max`
 * with at most six ticks: `{min, max, step}`.
 */
export function axisAdjust(min, max) {
  const span = max - min === 0 ? 1 : max - min;
  const power = 10 ** Math.trunc(Math.log10(span));
  const steps = [0.1, 0.2, 0.25, 0.5, 1];
  const step = (steps.find((s) => 1 + Math.trunc(span / power / s + 0.1) <= 6) ?? 1) * power;
  return { min: step * Math.floor(min / step), max: step * Math.ceil(max / step), step };
}

/** The tick values of an axis `{min, max, step}`, both ends included (AVL's PLGRID count). */
export function ticksOf(axis) {
  const n = Math.trunc(0.1 + (axis.max - axis.min) / axis.step);
  return Array.from({ length: n + 1 }, (_, k) => Number((axis.min + k * axis.step).toPrecision(12)));
}

const num = (v) => (typeof v === "number" ? v : Number.NaN);

/**
 * The strips of case `run` (one case of `volar solve --json`) with their
 * places from `geometry` (the `volar/geometry` answer): per surface its name,
 * whether it is an image, and per strip its leading edge `y` and `z`, its
 * first bound leg's ends `from` and `to` ([y, z]), the normal `ny`, `nz`
 * (amake.f) and the plotted values; null when the two don't match (the file
 * was edited since the run) or a value is missing.
 */
export function trefftzData(geometry, run) {
  const shapes = geometry?.surfaces;
  const results = run?.surfaces;
  const cref = num(run?.reference?.Cref);
  if (!Array.isArray(shapes) || !Array.isArray(results) || shapes.length !== results.length || !(cref > 0)) {
    return null;
  }
  const surfaces = [];
  for (const [i, shape] of shapes.entries()) {
    const strips = results[i].strips;
    const legs = shape.boundLegs;
    const nv = shape.chordwise;
    if (!Array.isArray(strips) || !Array.isArray(legs) || legs.length !== strips.length * nv) {
      return null;
    }
    surfaces.push({
      name: String(shape.name),
      image: shape.image === true,
      strips: strips.map((s, j) => {
        const [first, last] = [legs[j * nv], legs[j * nv + nv - 1]];
        const across = (k) => (1 - SAXFR) * (first[1][k] - first[0][k]) + SAXFR * (last[1][k] - last[0][k]);
        const [dy, dz] = [across(1), across(2)];
        const length = Math.sqrt(dy * dy + dz * dz);
        return {
          y: num(s.Yle),
          z: num(s.Zle),
          from: [first[0][1], first[0][2]],
          to: [first[1][1], first[1][2]],
          ny: -dz / length,
          nz: dy / length,
          cl: num(s.cl),
          cl_norm: num(s.cl_norm),
          // CNC / CREF, the span loading as the plot's axis has it.
          cnc: num(s.c_cl) / cref,
          // The plot's sign of the induced angle (-DWWAKE): the FS listing's `ai` has the other.
          ai: -num(s.ai),
        };
      }),
    });
  }
  const finite = surfaces.every((s) => s.strips.every((t) => CURVES.every((c) => Number.isFinite(t[c.key]))));
  return finite && surfaces.some((s) => s.strips.length > 0) ? { cref, surfaces } : null;
}

/**
 * T2903: the strips of a run compared with the one drawn, as trefftzData
 * has them but for what only its own geometry gives (which may have changed
 * since): enough for the plots over y and z. Null when a value is missing.
 */
export function comparedData(run) {
  const cref = num(run?.reference?.Cref);
  const surfaces = (Array.isArray(run?.surfaces) ? run.surfaces : []).map((f) => ({
    name: String(f.name),
    strips: (Array.isArray(f.strips) ? f.strips : []).map((s) => {
      const at = [num(s.Yle), num(s.Zle)];
      const values = { cl: num(s.cl), cl_norm: num(s.cl_norm), cnc: num(s.c_cl) / cref, ai: -num(s.ai) };
      return { y: at[0], z: at[1], from: at, to: at, ...values };
    }),
  }));
  const strips = surfaces.flatMap((s) => s.strips);
  const finite = strips.every((t) => ["y", "z", ...CURVES.map((c) => c.key)].every((k) => Number.isFinite(t[k])));
  return cref > 0 && strips.length > 0 && finite ? { cref, surfaces } : null;
}

/**
 * The axis limits of the y and z coordinates, the loads and the induced
 * angle, as PLOTTP finds them. A value that is zero but for round-off (an
 * unloaded fin's cl of -1e-17) doesn't open one more step below zero, as it
 * does in AVL's plot.
 */
export function trefftzLimits(data) {
  const strips = data.surfaces.flatMap((s) => s.strips);
  const range = (values) => {
    const [lo, hi] = values.reduce((m, v) => [Math.min(m[0], v), Math.max(m[1], v)], [0, 0]);
    const noise = 1e-9 * Math.max(-lo, hi);
    return [lo < -noise ? lo : 0, hi > noise ? hi : 0];
  };
  const along = (k) => axisAdjust(...range(strips.flatMap((s) => [s.from[k], s.to[k]])));
  // An eighth-power mean, so that a spike at one strip doesn't set the induced angle's axis.
  const norm8 = (part) => (strips.reduce((sum, s) => sum + part(s.ai) ** 8, 0) / strips.length) ** 0.125;
  let w = range([-norm8((v) => Math.min(v, 0)), norm8((v) => Math.max(v, 0))]);
  let c = range(strips.flatMap((s) => [s.cl_norm, s.cnc]));
  if (c[1] - c[0] < 1e-5) {
    c = [0, 0.1];
  }
  if (w[1] - w[0] < 1e-5) {
    w = [0, 0.1];
  }
  return { y: along(0), z: along(1), load: axisAdjust(...c), angle: axisAdjust(...w) };
}

/** PLOTTP's WOC: the induced angle's scale over the loads', from the plot's own axes (typed limits keep it). */
export const angleRatio = ({ load, angle }) => (WFAC * (load.max - load.min)) / (angle.max - angle.min);

/**
 * The plot of the strips' values over `across` ("y" or "z") with the curves
 * `shown` (keys of CURVES): its axes and its curves `{key, surface, points}`,
 * a point `[across, value]` per strip in the strips' order. `scale` holds
 * PLOTTP's scale factors, the plot's width being 1: `s` along, `load` and
 * `angle` up, the angle's zero on the loads' zero.
 */
export function loadingPlot(data, across, shown = CURVES.map((c) => c.key), limits = trefftzLimits(data)) {
  const s = limits[across];
  const { load, angle } = limits;
  const ratio = limits.ratio ?? angleRatio(limits);
  const withAngle = shown.includes("ai");
  const height = withAngle
    ? Math.max(load.max, ratio * angle.max) - Math.min(load.min, ratio * angle.min)
    : load.max - load.min;
  const up = ((1 - VTITLEFRAC) * PLOTAR) / height;
  const curves = data.surfaces.flatMap((surface, n) =>
    CURVES.filter((c) => shown.includes(c.key)).map((c) => ({
      key: c.key,
      surface: n,
      points: surface.strips.map((t) => [t[across], t[c.key]]),
    })),
  );
  return { across, s, load, angle, withAngle, curves, scale: { s: 1 / (s.max - s.min), load: up, angle: ratio * up } };
}

/** Where `value` of curve `key` at `s` is in the plot `p`: `[x, y]` with the plot's width 1 and y up from the loads' zero. */
export function placed(p, key, [s, value]) {
  return [p.scale.s * (s - p.s.min), (key === "ai" ? p.scale.angle : p.scale.load) * value];
}

/**
 * The wake's trace seen from behind (PLOTTP's "T"): the y and z axes, one
 * scale for both, per surface its trace `line` and an arrow per strip
 * `{from, to, barbs}` as long as its loading, the longest three tenths of the
 * model's larger side.
 */
export function tracePlot(data, limits = trefftzLimits(data)) {
  const strips = data.surfaces.flatMap((s) => s.strips);
  // The first scale, from the strips' own limits: PLOTAR over its reciprocal.
  const first = PLOTAR / Math.min(1 / (limits.y.max - limits.y.min), PLOTAR / (limits.z.max - limits.z.min));
  const [y0, z0] = strips[0].from;
  const box = (points, start) =>
    points.reduce((m, [y, z]) => [Math.min(m[0], y), Math.max(m[1], y), Math.min(m[2], z), Math.max(m[3], z)], start);
  const start = [y0, y0, z0, z0];
  const tip = (s, k) => [s.y + k * s.cnc * data.cref * s.ny, s.z + k * s.cnc * data.cref * s.nz];
  const own = box(
    strips.map((s) => [s.y, s.z]),
    start,
  );
  const tips = box(
    strips.map((s) => tip(s, first)),
    start,
  );
  const longest = strips.reduce((m, s) => Math.max(m, first * Math.abs(s.cnc) * data.cref), 0);
  const shrink = longest === 0 ? 0 : (0.3 * Math.max(own[1] - own[0], own[3] - own[2])) / longest;
  const y = axisAdjust(
    own[0] - Math.max(0, shrink * (tips[0] - own[0])),
    own[1] + Math.max(0, shrink * (tips[1] - own[1])),
  );
  const z = axisAdjust(
    own[2] - Math.max(0, shrink * (tips[2] - own[2])),
    own[3] + Math.max(0, shrink * (tips[3] - own[3])),
  );
  const scale = Math.min(1 / (y.max - y.min), PLOTAR / (z.max - z.min));
  const surfaces = data.surfaces.map((s) => {
    const ends = s.strips.map((t) => (s.image ? [t.to, t.from] : [t.from, t.to]));
    return {
      name: s.name,
      line: ends.map(([p, q], j) => (j === 0 ? p : q)),
      arrows: s.strips.map((t) => {
        const from = [t.y, t.z];
        const to = tip(t, shrink * first);
        const [dy, dz] = [to[0] - from[0], to[1] - from[1]];
        return {
          from,
          to,
          barbs: [
            [from[0] + 0.8 * dy + 0.02 * dz, from[1] + 0.8 * dz - 0.02 * dy],
            [from[0] + 0.8 * dy - 0.02 * dz, from[1] + 0.8 * dz + 0.02 * dy],
          ],
        };
      }),
    };
  });
  return { y, z, scale, surfaces };
}

/**
 * T2844: an axis typed as "min max" or "min max step" (PLOTTP's `L`), or the
 * plot's own `axis` for "auto" or nothing: `{axis, error}`, the error null
 * or why the text is refused (then the axis is the plot's own).
 */
export function typedAxis(axis, text) {
  const words = String(text ?? "")
    .trim()
    .split(/[\s,;]+/)
    .filter((w) => w !== "");
  if (words.length === 0 || (words.length === 1 && words[0].toLowerCase() === "auto")) {
    return { axis, error: null };
  }
  const refused = (error) => ({ axis, error });
  const v = words.map(Number);
  if (v.length < 2 || v.length > 3 || !v.every(Number.isFinite)) {
    return refused("Type auto, or a minimum and a maximum (and a step), such as -4 6 2.");
  }
  const [min, max] = v;
  const step = v[2] ?? axisAdjust(min, max).step;
  if (!(max > min) || !(step > 0)) {
    return refused("The maximum must be larger than the minimum, and the step above zero.");
  }
  return (max - min) / step > 100
    ? refused("The step is too small for these limits.")
    : { axis: { min, max, step }, error: null };
}

/** The strip each curve's surface number stands at (PLOTTP's `N`), as the part of the surface's strips before it; "trace" is the rear view's. */
const NUMBER_AT = { cnc: 0.33, ai: 0.5, cl: 0.66, cl_norm: 0.66, trace: 0.5 };

/** T2844: where the surface numbers go on curve `key` (or "trace"): `{surface, strip}`, a surface without strips left out. */
export function numberPlaces(data, key) {
  let first = 1;
  return data.surfaces.flatMap((s, surface) => {
    const strip = Math.trunc(first + NUMBER_AT[key] * s.strips.length) - first;
    first += s.strips.length;
    return s.strips.length === 0 ? [] : [{ surface, strip }];
  });
}

/**
 * T2844: the numbers above PLOTTP's plot for `run` (one case of `volar solve
 * --json`), with AVL's decimals: `rows`, three `[name, text]` pairs or fewer
 * each, as AVL lines them up, and `controls`, the deflections.
 */
export function headingNumbers(run) {
  const text = (v, decimals) => (typeof v === "number" ? fixed(v, decimals) : "?");
  const [state, totals] = [run?.state ?? {}, run?.totals ?? {}];
  const item = (name, from, key, decimals) => [name, text(from[key], decimals)];
  return {
    rows: [
      [item("alpha", state, "alpha", 4), item("CL", totals, "CL", 4), item("Cl'", totals, "Cl'", 4)],
      [item("beta", state, "beta", 4), item("CY", totals, "CY", 4), item("Cm", totals, "Cm", 4)],
      [item("M", state, "Mach", 3), item("CD", totals, "CD", 5), item("Cn'", totals, "Cn'", 4)],
      [item("pb/2V", state, "pb/2V", 4), item("CDi", totals, "CDff", 5), item("e", totals, "e", 4)],
      [item("qc/2V", state, "qc/2V", 4), item("CDp", totals, "CDvis", 5)],
      [item("rb/2V", state, "rb/2V", 4)],
    ],
    controls: (Array.isArray(run?.controls) ? run.controls : []).map((c) => [String(c.name), text(c.deflection, 4)]),
  };
}
