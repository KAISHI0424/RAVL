// T137: the 3D panel's colour legend (media/legend.js): the colour maps,
// tick labels and the SVG's theme colour.

import * as assert from "assert";
import * as path from "path";
import { test } from "node:test";
import { pathToFileURL } from "url";

interface Legend {
  colourAt(map: string, t: number): number[];
  cssColour(map: string, t: number): string;
  ticks(min: number, max: number, count?: number): { value: number; label: string }[];
  endLabel(v: number): string;
  legendSvg(o: { title: string; min: number; max: number; map?: string; height?: number }): string;
}

const ROOT = path.resolve(__dirname, "..", "..");

async function legend(): Promise<Legend> {
  return (await import(pathToFileURL(path.join(ROOT, "media", "legend.js")).href)) as Legend;
}

test("colours at the minimum, middle and maximum, exact", async () => {
  const l = await legend();
  assert.deepStrictEqual(l.colourAt("rainbow", 0), [0, 0, 255]);
  assert.deepStrictEqual(l.colourAt("rainbow", 0.5), [0, 255, 0]);
  assert.deepStrictEqual(l.colourAt("rainbow", 1), [255, 0, 0]);
  assert.deepStrictEqual(l.colourAt("rainbow", 0.125), [0, 128, 255]);
  assert.deepStrictEqual(l.colourAt("blue-white-red", 0), [0, 0, 255]);
  assert.deepStrictEqual(l.colourAt("blue-white-red", 0.5), [255, 255, 255]);
  assert.deepStrictEqual(l.colourAt("blue-white-red", 1), [255, 0, 0]);
  assert.deepStrictEqual(l.colourAt("blue-white-red", 0.75), [255, 128, 128]);
  // Clamped outside [0, 1]; NaN is the minimum.
  assert.deepStrictEqual(l.colourAt("rainbow", -3), [0, 0, 255]);
  assert.deepStrictEqual(l.colourAt("rainbow", 7), [255, 0, 0]);
  assert.deepStrictEqual(l.colourAt("rainbow", NaN), [0, 0, 255]);
  assert.strictEqual(l.cssColour("blue-white-red", 0.5), "#ffffff");
  assert.strictEqual(l.cssColour("rainbow", 0.25), "#00ffff");
  assert.throws(() => l.colourAt("grey", 0), /unknown colour map grey/);
});

test("tick labels for 4 ranges, exact", async () => {
  const l = await legend();
  const labels = (min: number, max: number) => l.ticks(min, max).map((k) => k.label);
  assert.deepStrictEqual(labels(0, 1), ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]);
  assert.deepStrictEqual(labels(-0.37, 1.24), ["0.0", "0.5", "1.0"]);
  assert.deepStrictEqual(labels(-2.5, 2.5), ["-2", "-1", "0", "1", "2"]);
  assert.deepStrictEqual(labels(0.0012, 0.0047), ["0.002", "0.003", "0.004"]);
  assert.deepStrictEqual(labels(250, 1300), ["400", "600", "800", "1000", "1200"]);
  assert.deepStrictEqual(labels(3, 3), ["3"]);
  assert.deepStrictEqual(labels(1, 0), []);
  assert.strictEqual(l.endLabel(1.23456), "1.235");
  assert.strictEqual(l.endLabel(-0.000123456), "-0.0001235");
});

test("the legend's text and strokes use the theme's foreground colour", async () => {
  const l = await legend();
  const svg = l.legendSvg({ title: "Cl strip", min: -0.2, max: 1.1 });
  const texts = svg.match(/<text [^>]*>/g) ?? [];
  assert.ok(texts.length >= 3);
  for (const t of texts) {
    assert.match(t, /fill="currentColor"/, t);
  }
  assert.ok(!/fill="#(000000|ffffff)"[^/]*<\/text>/.test(svg), "no fixed text colour");
  assert.match(svg, />Cl strip</);
  assert.match(svg, />min -0\.2 {2}max 1\.1</);
  // The bar: maximum colour at the top, minimum at the bottom.
  const fills = [...svg.matchAll(/<rect [^>]*fill="(#[0-9a-f]{6})"/g)].map((m) => m[1]);
  assert.strictEqual(fills.length, 32);
  assert.strictEqual(fills[0], l.cssColour("rainbow", 1 - 0.5 / 32));
  assert.strictEqual(fills[31], l.cssColour("rainbow", 0.5 / 32));
  // Titles are escaped.
  assert.match(l.legendSvg({ title: "a<b", min: 0, max: 1 }), />a&lt;b</);
});
