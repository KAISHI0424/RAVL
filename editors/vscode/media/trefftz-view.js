// T2842, T2843: the Trefftz plane plot (media/trefftz.js) as SVG markup in
// the editor's colours, for the size of the panel, with the places of its
// points for the mouse. Free of the DOM, for the unit tests.

import { axesSvg, escape, pathOf, tickLabel } from "./plot-frame.js";
import { CURVES, loadingPlot, placed, ticksOf, tracePlot, trefftzLimits } from "./trefftz.js";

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

function loadingSvg(data, across, shown, size) {
  const p = loadingPlot(data, across, shown, trefftzLimits(data));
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
  const lines = p.curves.map((c) => {
    const colour = CURVES.find((k) => k.key === c.key);
    const at = c.points.map((q) => {
      const [u, v] = placed(p, c.key, q);
      return [x(u), y(v)];
    });
    at.forEach(([px, py], strip) => points.push({ x: px, y: py, surface: c.surface, strip }));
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
    `<path class="axis" d="M ${box.left} ${y(0).toFixed(2)} H ${box.right}"/>`,
    ...lines,
  ];
  return { markup, points };
}

function traceSvg(data, size) {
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
  ];
  return { markup, points };
}

/**
 * The plot of `data` (trefftzData) in `view` ("y", "z" or "trace") with the
 * curves `shown`, `size` pixels large: its SVG `markup` and `points`, where
 * each strip is on each curve: `{x, y, surface, strip}`.
 */
export function trefftzSvg(data, view, shown, size) {
  const { markup, points } = view === "trace" ? traceSvg(data, size) : loadingSvg(data, view, shown, size);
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
