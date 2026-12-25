// T3009: the stall curve plot: the lift curve past stall of `volar stall
// --json` (docs/decambering.md) with the lattice's own lift beside it, the
// largest lift and where stall starts, as SVG markup for the size of the
// panel. Free of the DOM, for the unit tests.

import { axesSvg, escape, pictureFile, tickLabel } from "./plot-frame.js";
import { axisAdjust, ticksOf } from "./trefftz.js";

const MARGIN = { left: 60, right: 18, top: 34, bottom: 44 };
/** A plot narrower than this has the two lines of its key under each other. */
const KEY_WIDTH = 470;
/** The width of a letter of the marks' 12 pixel text, on average. */
const LETTER = 6.2;

const number = (v) => (typeof v === "number" && Number.isFinite(v) ? v : null);
const short = (v, digits = 5) => String(Number(v.toPrecision(digits)) + 0);

/**
 * The curve in `result` (`volar stall --json`): `points`, a state per angle
 * in the order solved, `{alpha, CL, lattice, CDvis, stalled, onBranch,
 * message}` (null for a missing number, `stalled` the count of strips),
 * `peak`, the largest lift `{alpha, CL}`, and `onset`, where stall starts
 * `{alpha, at}` (`at` its strip in words), each null without one. Null when
 * there are no states.
 */
export function stallCurve(result) {
  const states = Array.isArray(result?.points) ? result.points : [];
  const points = states.flatMap((p) =>
    number(p?.alpha) === null
      ? []
      : [
          {
            alpha: p.alpha,
            CL: number(p.CL),
            lattice: number(p.CL_lattice),
            CDvis: number(p.CDvis),
            stalled: Array.isArray(p.stalled) ? p.stalled.length : 0,
            onBranch: p.on_branch !== false,
            message: typeof p.message === "string" ? p.message : "",
          },
        ],
  );
  if (!points.some((p) => p.CL !== null)) {
    return null;
  }
  const [peak, onset] = [result.CLmax, result.onset];
  const strip = onset?.at;
  return {
    points,
    peak: number(peak?.CL) === null || number(peak?.alpha) === null ? null : { alpha: peak.alpha, CL: peak.CL },
    onset:
      number(onset?.alpha) === null
        ? null
        : {
            alpha: onset.alpha,
            at:
              strip === null || typeof strip !== "object"
                ? ""
                : `strip ${strip.strip} (${strip.surface}, y ${short(strip.y, 4)})`,
          },
  };
}

/** The plot's axes, round limits around every angle and lift: `x` (alpha) and `y` (CL, with 0), `{min, max, step}` each. */
export function stallAxes({ points }) {
  const alphas = points.map((p) => p.alpha);
  let [first, last] = [Math.min(...alphas), Math.max(...alphas)];
  if (first === last) {
    [first, last] = [first - 1, last + 1];
  }
  const lifts = points.flatMap((p) => [p.CL, p.lattice]).filter((v) => v !== null);
  return {
    x: axisAdjust(first, last),
    y: axisAdjust(Math.min(0, ...lifts), Math.max(0, ...lifts)),
  };
}

/** The label of the largest lift, and of the start of stall. */
export const peakText = (peak) => `largest CL ${short(peak.CL, 4)} at ${short(peak.alpha, 4)} deg`;
export const onsetText = (onset) =>
  `stall starts at ${short(onset.alpha, 4)} deg${onset.at === "" ? "" : `, ${onset.at}`}`;

/**
 * The plot of `curve` (stallCurve), `size` pixels large: its SVG, `points`,
 * where each solved state is (`{x, y, state}`, `state` its index), and
 * `area`, the plot's box with the values at its edges. A state that doesn't
 * continue the one before it is a hollow circle, and one without a solution
 * leaves a gap in the line.
 */
export function stallSvg(curve, size, axes = stallAxes(curve)) {
  const { x, y } = axes;
  const narrow = size.width < KEY_WIDTH;
  const above = MARGIN.top + (narrow ? 16 : 0);
  const box = {
    left: MARGIN.left,
    right: Math.max(MARGIN.left + 40, size.width - MARGIN.right),
    top: above,
    bottom: Math.max(above + 40, size.height - MARGIN.bottom),
  };
  const across = (a) => box.left + ((a - x.min) / (x.max - x.min)) * (box.right - box.left);
  const up = (v) => box.bottom - ((v - y.min) / (y.max - y.min)) * (box.bottom - box.top);
  const px = (v) => v.toFixed(2);
  /** The line through `key` of every state, lifted off the paper where one has none. */
  const line = (key) => {
    let down = false;
    const steps = curve.points.flatMap((p) => {
      if (p[key] === null) {
        down = false;
        return [];
      }
      const step = `${down ? "L" : "M"} ${px(across(p.alpha))} ${px(up(p[key]))}`;
      down = true;
      return [step];
    });
    return steps.join(" ");
  };
  const inside = (a, v) => a >= x.min && a <= x.max && v >= y.min && v <= y.max;
  const points = curve.points.flatMap((p, state) =>
    p.CL !== null && inside(p.alpha, p.CL) ? [{ x: across(p.alpha), y: up(p.CL), state }] : [],
  );
  const { peak, onset } = curve;
  const top = peak !== null && inside(peak.alpha, peak.CL) ? { x: across(peak.alpha), y: up(peak.CL) } : null;
  const start = onset !== null && onset.alpha >= x.min && onset.alpha <= x.max ? across(onset.alpha) : null;
  const text = (cls, tx, ty, s, end = false) =>
    `<text class="${cls}" x="${px(tx)}" y="${px(ty)}"${end ? ' text-anchor="end"' : ""}>${escape(s)}</text>`;
  /** The largest lift's label: under its ring, inside the plot and, with room there, right of the start of stall. */
  const label = () => {
    const half = (LETTER * peakText(peak).length) / 2;
    const least = start !== null && start <= top.x ? start + 6 + half : 0;
    return Math.max(box.left + half, Math.min(Math.max(top.x, least), box.right - half));
  };
  // The key above the plot.
  const key = [
    `<path class="stall" d="M ${box.left} 14 h 24"/>`,
    text("name", box.left + 30, 18, "with the airfoils' polars"),
    `<path class="lattice" d="M ${box.left + (narrow ? 0 : 190)} ${narrow ? 30 : 14} h 24"/>`,
    text("name", box.left + (narrow ? 30 : 220), narrow ? 34 : 18, "the lattice's, without stall"),
  ];
  const right = start !== null && start > (box.left + box.right) / 2;
  // Without room for it the strip is left to the program's words above the plot.
  const room = (right ? start - box.left : box.right - start) - 12;
  const stalls = onset !== null && LETTER * onsetText(onset).length > room ? { ...onset, at: "" } : onset;
  const markup = [
    ...key,
    ...axesSvg(box, {
      xs: ticksOf(x).map((v) => ({ at: across(v), label: tickLabel(v, x.step) })),
      ys: ticksOf(y).map((v) => ({ at: up(v), label: tickLabel(v, y.step) })),
      xName: "alpha (deg)",
      yName: "CL",
    }),
    ...(y.min <= 0 && y.max >= 0 ? [`<path class="axis" d="M ${box.left} ${px(up(0))} H ${box.right}"/>`] : []),
    ...(start === null
      ? []
      : [
          `<path class="onset" d="M ${px(start)} ${box.top} V ${box.bottom}"/>`,
          text("onset-text", start + (right ? -6 : 6), box.bottom - 8, onsetText(stalls), right),
        ]),
    `<clipPath id="limits"><rect x="${box.left}" y="${box.top}" width="${box.right - box.left}" height="${box.bottom - box.top}"/></clipPath>`,
    `<g clip-path="url(#limits)"><path class="lattice" d="${line("lattice")}"/><path class="stall" d="${line("CL")}"/></g>`,
    ...points.map(
      (p) =>
        `<circle class="state${curve.points[p.state].onBranch ? "" : " apart"}" cx="${px(p.x)}" cy="${px(p.y)}" r="2.5"/>`,
    ),
    ...(top === null
      ? []
      : [
          `<circle class="peak" cx="${px(top.x)}" cy="${px(top.y)}" r="6"/>`,
          `<text class="peak-text" x="${px(label())}" y="${px(top.y + 24)}" text-anchor="middle">${escape(peakText(peak))}</text>`,
        ]),
  ];
  return {
    svg: `<svg xmlns="http://www.w3.org/2000/svg" width="${size.width}" height="${size.height}" viewBox="0 0 ${size.width} ${size.height}" role="img" aria-label="Stall curve plot">${markup.join("")}</svg>`,
    points,
    area: { box, x: { min: x.min, max: x.max }, y: { min: y.min, max: y.max } },
  };
}

/** The hover text of state `p` of the curve. */
export function stallLines(p) {
  const of = (label, v) => (v === null ? [] : [`${label} ${short(v)}`]);
  return [
    `alpha ${short(p.alpha)} deg`,
    ...of("CL", p.CL),
    ...of("the lattice's CL", p.lattice),
    ...of("CDvis", p.CDvis),
    p.stalled === 0 ? "no strip stalled" : `${p.stalled} strip${p.stalled === 1 ? "" : "s"} stalled`,
    ...(p.onBranch ? [] : ["does not continue the state before it"]),
  ];
}

/** The rules of the plot's own classes, with `colour` for each name (a style sheet's or a file's). */
export const stallStyles = (colour) => [
  `.stall { fill: none; stroke: ${colour("blue")}; stroke-width: 2; stroke-linejoin: round; }`,
  `.lattice { fill: none; stroke: ${colour("text")}; stroke-opacity: 0.6; stroke-width: 1.5; stroke-dasharray: 6 4; }`,
  `.state { fill: ${colour("blue")}; stroke: ${colour("blue")}; stroke-width: 1.5; }`,
  `.apart { fill: ${colour("background")}; }`,
  `.peak { fill: none; stroke: ${colour("text")}; stroke-width: 1.5; }`,
  `.onset { fill: none; stroke: ${colour("red")}; stroke-width: 1.5; stroke-dasharray: 2 3; }`,
  ".peak-text, .onset-text { font-size: 12px; }",
];

/** The plot as an SVG file under its heading (see pictureFile). */
export function stallFile(curve, size, axes, { heading, notes }, colours = {}) {
  return pictureFile({
    svg: stallSvg(curve, size, axes).svg,
    size,
    heading,
    texts: [],
    styles: (colour) => stallStyles((name) => colour[name]),
    colours,
    notes,
  });
}
