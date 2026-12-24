// T2842, T2843: the Trefftz plane plot (media/trefftz.js) as SVG markup in
// the editor's colours, for the size of the panel, with the places of its
// points for the mouse. Free of the DOM, for the unit tests.

import { axesSvg, escape, pathOf, tickLabel } from "./plot-frame.js";
import {
  CURVES,
  angleRatio,
  loadingPlot,
  numberPlaces,
  placed,
  ticksOf,
  tracePlot,
  trefftzLimits,
  typedAxis,
} from "./trefftz.js";

/** AVL's three views of the Trefftz plane (its keys Y, Z and T). */
export const VIEWS = [
  { key: "y", label: "Over y" },
  { key: "z", label: "Over z" },
  { key: "trace", label: "Rear view" },
];

const MARGIN = { left: 60, right: 18, rightAxis: 64, top: 12, bottom: 44 };

/** The plot's box in `size` ({width, height}), with room for a second axis at the right or not. */
const boxOf = (size, second) => ({
  left: MARGIN.left,
  right: Math.max(MARGIN.left + 40, size.width - (second ? MARGIN.rightAxis : MARGIN.right)),
  top: MARGIN.top,
  bottom: Math.max(MARGIN.top + 40, size.height - MARGIN.bottom),
});

/** T2844: surface numbers as AVL's `N` draws them, a little above and right of their points ([x, y], surface). */
const numberSvg = ([x, y], surface) =>
  `<text class="number" x="${(x + 5).toFixed(2)}" y="${(y - 5).toFixed(2)}">${surface + 1}</text>`;

function loadingSvg(data, across, shown, size, { numbers = false, limits = {} }) {
  const own = trefftzLimits(data);
  const typed = {
    ...own,
    ratio: angleRatio(own),
    [across]: typedAxis(own[across], limits[across]).axis,
    load: typedAxis(own.load, limits.load).axis,
  };
  const cut = typed[across] !== own[across] || typed.load !== own.load;
  const p = loadingPlot(data, across, shown, typed);
  const box = boxOf(size, p.withAngle);
  // The plot's lowest and highest places, as PLOTTP's height takes them.
  const ends = [[p.load, "load"], ...(p.withAngle ? [[p.angle, "angle"]] : [])].flatMap(([axis, scale]) => [
    axis.min * p.scale[scale],
    axis.max * p.scale[scale],
  ]);
  const [low, high] = [Math.min(...ends), Math.max(...ends)];
  const x = (u) => box.left + u * (box.right - box.left);
  const y = (v) => box.top + ((high - v) / (high - low)) * (box.bottom - box.top);
  const along = (s) => x(p.scale.s * (s - p.s.min));
  const points = [];
  const labels = [];
  const lines = p.curves.map((c) => {
    const colour = CURVES.find((k) => k.key === c.key);
    const at = c.points.map((q) => {
      const [u, v] = placed(p, c.key, q);
      return [x(u), y(v)];
    });
    // Typed limits cut the curves off; AVL's own let a spike of ai pass its axis.
    const inside = ([px, py]) => px >= box.left - 1 && px <= box.right + 1 && py >= box.top - 1 && py <= box.bottom + 1;
    at.forEach(([px, py], strip) => {
      if (!cut || inside([px, py])) {
        points.push({ x: px, y: py, surface: c.surface, strip });
      }
    });
    if (numbers) {
      const n = numberPlaces(data, c.key).find((q) => q.surface === c.surface);
      if (n !== undefined && (!cut || inside(at[n.strip]))) {
        labels.push(numberSvg(at[n.strip], n.surface));
      }
    }
    return `<path class="curve ${colour.colour}" stroke-dasharray="${colour.dash}" d="${pathOf(at)}"/>`;
  });
  const markup = [
    ...axesSvg(box, {
      xs: ticksOf(p.s).map((t) => ({ at: along(t), label: tickLabel(t, p.s.step) })),
      ys: ticksOf(p.load).map((t) => ({ at: y(p.scale.load * t), label: tickLabel(t, p.load.step) })),
      right: p.withAngle
        ? ticksOf(p.angle).map((t) => ({ at: y(p.scale.angle * t), label: tickLabel(t, p.angle.step) }))
        : [],
      xName: across,
      yName: "cl, c cl / Cref",
      rightName: p.withAngle ? "ai (rad)" : "",
    }),
    ...(p.load.min <= 0 && p.load.max >= 0
      ? [`<path class="axis" d="M ${box.left} ${y(0).toFixed(2)} H ${box.right}"/>`]
      : []),
    ...(cut
      ? [
          `<clipPath id="limits"><rect x="${box.left}" y="${box.top}" width="${box.right - box.left}" height="${box.bottom - box.top}"/></clipPath>`,
          `<g clip-path="url(#limits)">${lines.join("")}</g>`,
        ]
      : lines),
    ...labels,
  ];
  return { markup, points };
}

function traceSvg(data, size, { numbers = false }) {
  const t = tracePlot(data);
  const box = boxOf(size, false);
  const [w, h] = [t.y.max - t.y.min, t.z.max - t.z.min];
  // One scale for y and z, the plot at the top of its box.
  const scale = Math.min((box.right - box.left) / w, (box.bottom - box.top) / h);
  const left = (box.left + box.right - scale * w) / 2;
  const bottom = box.top + scale * h;
  const at = ([y, z]) => [left + scale * (y - t.y.min), bottom - scale * (z - t.z.min)];
  const inner = { left, right: left + scale * w, top: bottom - scale * h, bottom };
  const points = [];
  const lines = t.surfaces.flatMap((s, surface) => [
    ...s.arrows.map((a, strip) => {
      const [x, y] = at(a.from);
      points.push({ x, y, surface, strip });
      return `<path class="curve arrow green" d="${pathOf([a.from, a.to, ...a.barbs, a.to].map(at))}"/>`;
    }),
    `<path class="curve orange" d="${pathOf(s.line.map(at))}"/>`,
  ]);
  const markup = [
    ...axesSvg(inner, {
      xs: ticksOf(t.y).map((v) => ({ at: at([v, 0])[0], label: tickLabel(v, t.y.step) })),
      ys: ticksOf(t.z).map((v) => ({ at: at([0, v])[1], label: tickLabel(v, t.z.step) })),
      xName: "y (seen from behind)",
      yName: "z",
    }),
    ...lines,
    ...(numbers
      ? numberPlaces(data, "trace").map((n) => {
          const s = data.surfaces[n.surface].strips[n.strip];
          return numberSvg(at([s.y, s.z]), n.surface);
        })
      : []),
  ];
  return { markup, points };
}

/**
 * The plot of `data` (trefftzData) in `view` ("y", "z" or "trace") with the
 * curves `shown`, `size` pixels large: its SVG `markup` and `points`, where
 * each strip is on each curve: `{x, y, surface, strip}`. T2844: `options`:
 * `numbers` for the surface numbers, `limits` the axes typed ({y, z, load}).
 */
export function trefftzSvg(data, view, shown, size, options = {}) {
  const { markup, points } =
    view === "trace" ? traceSvg(data, size, options) : loadingSvg(data, view, shown, size, options);
  const label = `Trefftz plane plot, ${VIEWS.find((v) => v.key === view)?.label.toLowerCase()}`;
  return {
    svg: `<svg xmlns="http://www.w3.org/2000/svg" width="${size.width}" height="${size.height}" viewBox="0 0 ${size.width} ${size.height}" role="img" aria-label="${escape(label)}">${markup.join("")}</svg>`,
    points,
  };
}

const short = (v) => String(Number(v.toPrecision(5)) + 0);

/** The hover text of a strip: its surface and number (from 1, over the surface), its place and its values. */
export function stripLines(data, surface, strip) {
  const s = data.surfaces[surface];
  const t = s?.strips[strip];
  if (t === undefined) {
    return null;
  }
  return [
    `${s.name}, strip ${strip + 1}`,
    `y ${short(t.y)}, z ${short(t.z)}`,
    ...CURVES.map((c) => `${c.name} ${short(t[c.key])}${c.key === "ai" ? " rad" : ""}`),
  ];
}

/** T2844: the colours of a plot saved without a theme's (a light page's). */
const FILE_COLOURS = {
  background: "#ffffff",
  text: "#333333",
  orange: "#d18616",
  red: "#c72e2e",
  green: "#388a34",
  blue: "#1a85ff",
};

/**
 * T2844: the plot as an SVG file that needs no style sheet: `heading` and
 * the numbers of `numbers` (headingNumbers) above what trefftzSvg draws, in
 * `colours` (as FILE_COLOURS; one that isn't a plain CSS colour takes its
 * value there).
 */
export function trefftzFile(data, view, shown, size, options, heading, numbers, colours = {}) {
  const colour = Object.fromEntries(
    Object.entries(FILE_COLOURS).map(([k, or]) => {
      const c = colours[k];
      return [k, typeof c === "string" && /^[#\w\s.,%()/-]+$/.test(c.trim()) ? c.trim() : or];
    }),
  );
  const lines = Math.max(numbers.rows.length, numbers.controls.length);
  const top = 34 + 16 * lines;
  const cell = ([name, value], x, k) => `<text x="${x}" y="${44 + 16 * k}">${escape(name)} = ${escape(value)}</text>`;
  const head = [
    `<text x="12" y="22" font-size="14" font-weight="bold">${escape(heading)}</text>`,
    ...numbers.rows.flatMap((row, k) => row.map((c, j) => cell(c, 12 + 140 * j, k))),
    ...numbers.controls.map((c, k) => cell(c, 12 + 140 * 3, k)),
  ];
  const { svg } = trefftzSvg(data, view, shown, size, options);
  const style = [
    `svg { font: 11px sans-serif; fill: ${colour.text}; color: ${colour.text}; }`,
    `.grid { stroke: ${colour.text}; stroke-opacity: 0.14; fill: none; }`,
    `.axis { stroke: ${colour.text}; stroke-opacity: 0.6; fill: none; }`,
    ".curve { fill: none; stroke-width: 2; stroke-linejoin: round; }",
    ".arrow { stroke-width: 1.25; }",
    ...["orange", "red", "green", "blue"].map((c) => `.${c} { stroke: ${colour[c]}; }`),
  ].join("\n");
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<svg xmlns="http://www.w3.org/2000/svg" width="${size.width}" height="${size.height + top}" viewBox="0 0 ${size.width} ${size.height + top}">`,
    `<style>\n${style}\n</style>`,
    `<rect width="100%" height="100%" fill="${colour.background}"/>`,
    ...head,
    svg.replace("<svg ", `<svg y="${top}" `),
    "</svg>",
    "",
  ].join("\n");
}
