// T1699: a small line chart of one strip's chordwise Delta Cp for the
// results panel: x/c across (the leading edge at the left), Delta Cp up
// (AVL's sign: positive where the strip lifts), the zero line drawn. Free of
// the DOM, so the unit tests check its numbers.

/** The chart's size in pixels and the margin around the plot. */
export const CHART = { width: 360, height: 160, pad: 30 };

/**
 * The axes' ranges for `points` ([x/c, Delta Cp] pairs): x over [0, 1] and
 * any point outside it, y over the data and zero (one unit either side of
 * zero when every value is zero). `null` when no point is finite.
 */
export function chartRange(points) {
  const ok = (Array.isArray(points) ? points : []).filter(
    (p) => Array.isArray(p) && Number.isFinite(p[0]) && Number.isFinite(p[1]),
  );
  if (ok.length === 0) {
    return null;
  }
  const xs = ok.map((p) => p[0]);
  const ys = ok.map((p) => p[1]);
  let ymin = Math.min(0, ...ys);
  let ymax = Math.max(0, ...ys);
  if (ymin === ymax) {
    ymin = -1;
    ymax = 1;
  }
  return { xmin: Math.min(0, ...xs), xmax: Math.max(1, ...xs), ymin, ymax };
}

/** Point `[x, y]` in the chart's pixels for range `r`, to 2 decimals. */
function pixel([x, y], r, size) {
  const w = size.width - 2 * size.pad;
  const h = size.height - 2 * size.pad;
  const px = size.pad + ((x - r.xmin) / (r.xmax - r.xmin)) * w;
  const py = size.height - size.pad - ((y - r.ymin) / (r.ymax - r.ymin)) * h;
  return [Number(px.toFixed(2)), Number(py.toFixed(2))];
}

/**
 * The SVG path through `points` (the finite ones, in order), as
 * "M x y L x y ...", or "" when none is finite.
 */
export function chartPath(points, size = CHART) {
  const r = chartRange(points);
  if (r === null) {
    return "";
  }
  return points
    .filter((p) => Number.isFinite(p[0]) && Number.isFinite(p[1]))
    .map((p, i) => {
      const [x, y] = pixel(p, r, size);
      return `${i === 0 ? "M" : "L"} ${x} ${y}`;
    })
    .join(" ");
}

const escape = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/**
 * The chart of `points` as SVG markup, labelled `title`, or "" when no
 * point is finite: a frame, the zero line, the path with a dot per point,
 * and the ends of both axes.
 */
export function chartSvg(points, title, size = CHART) {
  const r = chartRange(points);
  if (r === null) {
    return "";
  }
  const { width, height, pad } = size;
  const [, zero] = pixel([0, 0], r, size);
  const dots = points
    .filter((p) => Number.isFinite(p[0]) && Number.isFinite(p[1]))
    .map((p) => {
      const [x, y] = pixel(p, r, size);
      return `<circle cx="${x}" cy="${y}" r="2"/>`;
    })
    .join("");
  const label = (v) => String(Number(v.toPrecision(3)));
  const t = escape(title);
  return (
    `<svg class="chart" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" role="img" aria-label="${t}">` +
    `<title>${t}</title>` +
    `<rect class="frame" x="${pad}" y="${pad}" width="${width - 2 * pad}" height="${height - 2 * pad}"/>` +
    `<line class="zero" x1="${pad}" y1="${zero}" x2="${width - pad}" y2="${zero}"/>` +
    `<path class="line" d="${chartPath(points, size)}"/>` +
    `<g class="dots">${dots}</g>` +
    `<text x="${pad}" y="${height - pad + 14}">${label(r.xmin)}</text>` +
    `<text x="${width - pad}" y="${height - pad + 14}" text-anchor="end">${label(r.xmax)}</text>` +
    `<text x="${width / 2}" y="${height - 4}" text-anchor="middle">x/c</text>` +
    `<text x="${pad - 4}" y="${pad + 4}" text-anchor="end">${label(r.ymax)}</text>` +
    `<text x="${pad - 4}" y="${height - pad}" text-anchor="end">${label(r.ymin)}</text>` +
    `<text x="${pad}" y="${pad - 8}">${t}</text>` +
    `</svg>`
  );
}
