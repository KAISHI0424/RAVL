// The 3D panel's colour legend (T137): the colour maps for contour plots
// (rainbow and blue-white-red), "nice" tick values and their labels, and
// the legend as SVG: a vertical scale bar with the min and max and tick
// labels, its text in the theme's foreground colour (`currentColor`, with
// the panel's `color: var(--vscode-foreground)`), so it reads in light
// and dark themes. Pure functions, tested in src/unit-test/legend.test.ts.

/** The colour maps: stops from t = 0 to t = 1, equally spaced, as [r, g, b]. */
export const MAPS = {
  rainbow: [
    [0, 0, 255],
    [0, 255, 255],
    [0, 255, 0],
    [255, 255, 0],
    [255, 0, 0],
  ],
  "blue-white-red": [
    [0, 0, 255],
    [255, 255, 255],
    [255, 0, 0],
  ],
};

/** The colour of `t` (0 at the minimum, 1 at the maximum; clamped) on `map`, as integer [r, g, b]. */
export function colourAt(map, t) {
  const stops = MAPS[map];
  if (stops === undefined) {
    throw new Error(`unknown colour map ${map}`);
  }
  const u = Number.isFinite(t) ? Math.min(1, Math.max(0, t)) : 0;
  const x = u * (stops.length - 1);
  const i = Math.min(stops.length - 2, Math.floor(x));
  const f = x - i;
  return stops[i].map((c, k) => Math.round(c + (stops[i + 1][k] - c) * f));
}

/** `colourAt` as a CSS colour `#rrggbb`. */
export function cssColour(map, t) {
  return `#${colourAt(map, t)
    .map((c) => c.toString(16).padStart(2, "0"))
    .join("")}`;
}

/** The value's position on the bar: 0 at `min`, 1 at `max` (0.5 for an empty range). */
export function fraction(v, min, max) {
  return max > min ? (v - min) / (max - min) : 0.5;
}

/** 1, 2 or 5 times a power of ten: the "nice" step nearest `raw` (Heckbert's rounding). */
function niceStep(raw) {
  const p = 10 ** Math.floor(Math.log10(raw));
  const m = raw / p;
  return (m < 1.5 ? 1 : m < 3 ? 2 : m < 7 ? 5 : 10) * p;
}

/**
 * Tick values inside [min, max] at a nice step, about `count` of them, and
 * their labels with as many decimals as the step needs. An empty range
 * gives its one value.
 */
export function ticks(min, max, count = 5) {
  if (!(Number.isFinite(min) && Number.isFinite(max)) || max < min) {
    return [];
  }
  if (max === min) {
    return [{ value: min, label: label(min, 0) }];
  }
  const step = niceStep((max - min) / Math.max(1, count - 1));
  const decimals = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
  const first = Math.ceil(min / step - 1e-9);
  const last = Math.floor(max / step + 1e-9);
  const out = [];
  for (let k = first; k <= last; k++) {
    out.push({ value: k * step, label: label(k * step, decimals) });
  }
  return out;
}

function label(v, decimals) {
  const s = v.toFixed(decimals);
  return /^-0(\.0*)?$/.test(s) ? s.slice(1) : s;
}

/** A number for the min and max labels: 4 significant digits. */
export function endLabel(v) {
  return Number.isFinite(v) ? String(Number(v.toPrecision(4))) : String(v);
}

/**
 * The legend as an SVG string: `title` on top, a `height`-pixel bar (the
 * maximum at the top), the tick labels beside it, and the min and max.
 */
export function legendSvg({ title, min, max, map = "rainbow", height = 200 }) {
  const top = 24;
  const bar = { x: 4, w: 16 };
  const steps = 32;
  const rects = [];
  for (let i = 0; i < steps; i++) {
    const t = 1 - (i + 0.5) / steps;
    rects.push(
      `<rect x="${bar.x}" y="${(top + (i * height) / steps).toFixed(2)}" width="${bar.w}" height="${(height / steps + 0.5).toFixed(2)}" fill="${cssColour(map, t)}"/>`,
    );
  }
  const y = (v) => (top + (1 - fraction(v, min, max)) * height).toFixed(2);
  const tx = bar.x + bar.w + 6;
  const tickMarks = ticks(min, max).map(
    (k) =>
      `<line x1="${bar.x + bar.w}" x2="${bar.x + bar.w + 4}" y1="${y(k.value)}" y2="${y(k.value)}" stroke="currentColor"/>` +
      `<text x="${tx}" y="${y(k.value)}" dominant-baseline="middle" fill="currentColor">${k.label}</text>`,
  );
  const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" class="ravl-legend" width="110" height="${top + height + 22}" font-size="11">` +
    `<text x="${bar.x}" y="14" fill="currentColor" font-weight="600">${esc(title)}</text>` +
    rects.join("") +
    `<rect x="${bar.x}" y="${top}" width="${bar.w}" height="${height}" fill="none" stroke="currentColor" stroke-opacity="0.5"/>` +
    tickMarks.join("") +
    `<text x="${bar.x}" y="${top + height + 16}" fill="currentColor">min ${esc(endLabel(min))}  max ${esc(endLabel(max))}</text>` +
    `</svg>`
  );
}
