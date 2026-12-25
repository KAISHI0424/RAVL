// T2847, T2858: what the tests of the 3D view share to compare its lines with
// those of AVL's hardcopies (tests/data/plots, read by avl-plot.ts).
import * as fs from "fs";
import * as path from "path";
import type { AvlLine } from "./avl-plot";

export type Point = [number, number, number];
export type Flat = [number, number];
export type Piece = [Flat, Flat];

/** The hardcopies' folder. */
export const PLOTS = path.resolve(__dirname, "..", "..", "..", "..", "tests", "data", "plots");

/** AVL's colours in the hardcopies (black stands for the text colour). */
export const COLOURS: Record<string, string> = {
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
export function viewed(azimuth: number, elevation: number, rad = 0.01745329): (p: Point) => Point {
  const [ca, sa] = [Math.cos(rad * azimuth), Math.sin(rad * azimuth)];
  const [ce, se] = [Math.cos(rad * elevation), Math.sin(rad * elevation)];
  const k = [-ca * ce, sa * ce, se];
  const long = Math.hypot(k[1], k[0]);
  const i = [-k[1] / long, k[0] / long, 0];
  const j = [k[1] * i[2] - k[2] * i[1], k[2] * i[0] - k[0] * i[2], k[0] * i[1] - k[1] * i[0]];
  const dot = (a: number[], p: Point) => a[0] * p[0] + a[1] * p[1] + a[2] * p[2];
  return (p) => [dot(i, p), dot(j, p), dot(k, p)];
}

/** Two hardcopy units: each end of a line is rounded to one, and AVL's own coordinates are single precision. */
export const TOL = 2;

/**
 * The strokes of the characters of AVL's plot font, in character widths from
 * the lower left (PLCHARABS: `sxxyy`, 2 starts one).
 */
export const STROKES: Readonly<Record<string, Piece[]>> = (() => {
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
  const characters = [...font.matchAll(/DATA CHARS\([^)]*\) \/ '([^']*)' \//g)].map((m) => m[1]).join("");
  // 20 nodes for each.
  return Object.fromEntries(
    [...characters].map((c, n) => {
      const own = nodes.slice(20 * n, 20 * (n + 1)).filter((v) => v > 0);
      const at = (v: number): Flat => [(Math.floor((v % 10000) / 100) - 16) / 64, ((v % 100) - 16) / 64];
      return [c, own.flatMap((v, k): Piece[] => (v < 20000 ? [[at(own[k - 1]), at(v)]] : []))];
    }),
  );
})();

/** AVL's lines taken apart: it joins those that follow on. */
export const pieces = (lines: AvlLine[]): Piece[] =>
  lines.flatMap((l) => l.points.slice(1).map((p, k): Piece => [[...l.points[k]], [...p]]));

/** The part of a line on AVL's page, whose left edge and top it reaches in these plots; null for one off it. */
export function clipped([a, b]: Piece): Piece | null {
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

export function length([a, b]: readonly (readonly [number, number])[]): number {
  return Math.hypot(b[0] - a[0], b[1] - a[1]);
}
