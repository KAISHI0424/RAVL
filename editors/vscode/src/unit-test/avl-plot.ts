// T2841: reads the polylines of a hardcopy AVL drew (tests/data/plots,
// written by tools/run_avl_plots.sh), so that the tests of the extension's
// plots can compare them with AVL's own.
import * as fs from "fs";
import * as path from "path";

/** One pen-down line of the plot, in AVL's hardcopy units (a tenth of a point, 1/720 in). */
export interface AvlLine {
  /** The pen's colour, "r g b" from 0 to 255 (AVL's "0 0 0" is black). */
  readonly colour: string;
  /** The pen's width in points. */
  readonly width: number;
  /** The dash pattern, "" for a solid line. */
  readonly dash: string;
  readonly points: readonly (readonly [number, number])[];
}

/** One hardcopy unit. */
export const UNIT = 1 / 720;

/** The lines of the hardcopy `text`, in drawing order; throws on an operator the Xplot11 driver doesn't write. */
export function readAvlPlot(text: string): AvlLine[] {
  const body = text.slice(text.indexOf("rotate\n") + "rotate\n".length, text.indexOf("stroke showpage"));
  const lines: { colour: string; width: number; dash: string; points: [number, number][] }[] = [];
  let [colour, width, dash] = ["0 0 0", 0.25, ""];
  const number = "(-?[\\d.]+)";
  const token = new RegExp(
    [
      `${number}\\s+${number}\\s+(M|L)\\b`,
      `(\\d+)\\s+(\\d+)\\s+(\\d+)\\s+CO\\b`,
      `${number}\\s+SL\\b`,
      `\\[([\\d.\\s]*)\\]\\s*0\\s+setdash`,
      `CPSM\\b|NP\\b|[\\d.]+\\s+SG\\b`,
      `CFS\\b`,
    ].join("|"),
    "gy",
  );
  let at = 0;
  // The pen after a change of colour, width or dash goes on from where it is.
  let pen: [number, number] | undefined;
  let fresh = true;
  while (/\S/.test(body.slice(at))) {
    at += /^\s*/.exec(body.slice(at))?.[0].length ?? 0;
    token.lastIndex = at;
    const m = token.exec(body);
    if (m === null) {
      throw new Error(`not a plot operator: ${JSON.stringify(body.slice(at, at + 40))}`);
    }
    at = token.lastIndex;
    if (m[3] !== undefined) {
      const p: [number, number] = [Number(m[1]), Number(m[2])];
      if (m[3] === "L") {
        if (fresh) {
          if (pen === undefined) {
            throw new Error("a line without a start");
          }
          lines.push({ colour, width, dash, points: [pen] });
        }
        lines[lines.length - 1].points.push(p);
      }
      fresh = m[3] === "M";
      pen = p;
    } else {
      fresh = true;
      if (m[4] !== undefined) {
        colour = `${m[4]} ${m[5]} ${m[6]}`;
      } else if (m[7] !== undefined) {
        width = Number(m[7]);
      } else if (m[8] !== undefined) {
        dash = m[8].trim().replace(/\s+/g, " ");
      }
    }
  }
  return lines;
}

const ROOT = path.resolve(__dirname, "..", "..", "..", "..", "tests", "data", "plots");

/** The lines of tests/data/plots/`sample`/`plot`.ps. */
export function avlPlot(sample: string, plot: string): AvlLine[] {
  return readAvlPlot(fs.readFileSync(path.join(ROOT, sample, `${plot}.ps`), "utf8").replace(/\r\n/g, "\n"));
}

/** How far `p` is from the polyline `points`. */
export function distanceTo(p: readonly [number, number], points: readonly (readonly [number, number])[]): number {
  let best = Infinity;
  for (let k = 1; k < points.length; k++) {
    const [a, b] = [points[k - 1], points[k]];
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const l2 = dx * dx + dy * dy;
    const t = l2 === 0 ? 0 : Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2));
    best = Math.min(best, Math.hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy));
  }
  return best;
}
