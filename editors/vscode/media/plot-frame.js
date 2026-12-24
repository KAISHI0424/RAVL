// The parts the plot panels share (the Trefftz plane plot, T2842): tick
// labels, text safe in markup, the plot's box with its axes, and the point
// nearest the mouse. Free of the DOM, for the unit tests.

/** `s` safe inside SVG markup. */
export const escape = (s) =>
  String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/** A tick's label, with the decimals the step needs: 0.50 beside 0.25, no -0. */
export function tickLabel(value, step) {
  let decimals = 0;
  while (decimals < 9 && Math.abs(step * 10 ** decimals - Math.round(step * 10 ** decimals)) > 1e-6) {
    decimals++;
  }
  const text = value.toFixed(decimals);
  return Number(text) === 0 ? (0).toFixed(decimals) : text;
}

const at = (v) => String(Number(v.toFixed(2)));

/** The SVG path through `points` ([x, y] pixels). */
export const pathOf = (points) => points.map(([x, y], k) => `${k === 0 ? "M" : "L"} ${at(x)} ${at(y)}`).join(" ");

/**
 * The grid and the labels of a plot in `box` ({left, right, top, bottom} in
 * pixels): `xs`, `ys` and optional `right` ticks as `{at, label}` (`at` in
 * pixels), and the axes' names.
 */
export function axesSvg(box, { xs, ys, right = [], xName, yName, rightName = "" }) {
  const { left, top } = box;
  const middle = (top + box.bottom) / 2;
  return [
    ...xs.map((t) => `<path class="grid" d="M ${at(t.at)} ${at(top)} V ${at(box.bottom)}"/>`),
    ...ys.map((t) => `<path class="grid" d="M ${at(left)} ${at(t.at)} H ${at(box.right)}"/>`),
    ...xs.map(
      (t) => `<text class="tick" x="${at(t.at)}" y="${at(box.bottom + 16)}" text-anchor="middle">${t.label}</text>`,
    ),
    ...ys.map((t) => `<text class="tick" x="${at(left - 6)}" y="${at(t.at + 4)}" text-anchor="end">${t.label}</text>`),
    ...right.map((t) => `<path class="axis" d="M ${at(box.right)} ${at(t.at)} h 5"/>`),
    ...right.map((t) => `<text class="tick" x="${at(box.right + 8)}" y="${at(t.at + 4)}">${t.label}</text>`),
    `<text class="name" x="${at((left + box.right) / 2)}" y="${at(box.bottom + 34)}" text-anchor="middle">${escape(xName)}</text>`,
    `<text class="name" transform="translate(14 ${at(middle)}) rotate(-90)" text-anchor="middle">${escape(yName)}</text>`,
    ...(rightName === ""
      ? []
      : [
          `<path class="axis" d="M ${at(box.right)} ${at(top)} V ${at(box.bottom)}"/>`,
          `<text class="name" transform="translate(${at(box.right + 50)} ${at(middle)}) rotate(90)" text-anchor="middle">${escape(rightName)}</text>`,
        ]),
  ];
}

/** The index in `points` ({x, y} pixels) nearest `x`, `y` and within `reach` pixels, or -1. */
export function nearest(points, x, y, reach = 40) {
  let [best, index] = [reach * reach, -1];
  points.forEach((p, k) => {
    const d = (p.x - x) ** 2 + (p.y - y) ** 2;
    if (d <= best) {
      [best, index] = [d, k];
    }
  });
  return index;
}
