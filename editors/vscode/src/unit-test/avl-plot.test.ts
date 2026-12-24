// T2841: the reader of AVL's hardcopies, on tests/data/plots.
import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import { avlPlot, distanceTo, readAvlPlot } from "./avl-plot";

const ROOT = path.resolve(__dirname, "..", "..", "..", "..", "tests", "data", "plots");
const wrap = (body: string) => `%!PS\n 612    0 translate   90 rotate\n${body}\nstroke showpage grestore\n`;

test("T2841: lines, pens, colours and dashes of a hardcopy", () => {
  const text = wrap(` 0.25 SL
 [ ] 0 setdash
  1  2 M  3  4 L
 5  6 L
 CPSM
 7  8 L
   235    0    0 CO
 9  9 M  9  9 M  10  9 L
 [  1  3
 1 3
 ] 0 setdash
 1.25 SL
 11 -12.5 L`);
  assert.deepStrictEqual(readAvlPlot(text), [
    {
      colour: "0 0 0",
      width: 0.25,
      dash: "",
      points: [
        [1, 2],
        [3, 4],
        [5, 6],
      ],
    },
    {
      colour: "0 0 0",
      width: 0.25,
      dash: "",
      points: [
        [5, 6],
        [7, 8],
      ],
    },
    {
      colour: "235 0 0",
      width: 0.25,
      dash: "",
      points: [
        [9, 9],
        [10, 9],
      ],
    },
    {
      colour: "235 0 0",
      width: 1.25,
      dash: "1 3 1 3",
      points: [
        [10, 9],
        [11, -12.5],
      ],
    },
  ]);
  assert.deepStrictEqual(readAvlPlot(wrap("")), []);
  assert.throws(() => readAvlPlot(wrap(" 3 4 L")), /a line without a start/);
  assert.throws(() => readAvlPlot(wrap(" 1 2 M 3 4 curveto")), /not a plot operator: "3 4 curveto/);
});

test("T2841: every recorded hardcopy reads to its last line, one segment for each L", () => {
  let files = 0;
  for (const sample of fs.readdirSync(ROOT)) {
    for (const f of fs.readdirSync(path.join(ROOT, sample)).filter((n) => n.endsWith(".ps"))) {
      const text = fs.readFileSync(path.join(ROOT, sample, f), "utf8");
      const segments = avlPlot(sample, f.replace(/\.ps$/, "")).reduce((n, l) => n + l.points.length - 1, 0);
      const page = text.slice(text.indexOf("90 rotate"), text.indexOf("showpage"));
      assert.strictEqual(segments, (page.match(/ L\b/g) ?? []).length, `${sample}/${f}`);
      assert.ok(segments > 300, `${sample}/${f}`);
      files++;
    }
  }
  assert.strictEqual(files, 26);
});

test("T2841: the spanload curves of vanilla: one line per surface, a point per strip", () => {
  const curves = avlPlot("vanilla", "trefftz-y").filter((l) => l.colour === "0 170 0" && l.width === 1);
  // Wing, its image, H-stab, its image, V-stab; then the legend's sample and letters.
  assert.deepStrictEqual(
    curves.slice(0, 6).map((l) => l.points.length),
    [12, 12, 6, 6, 5, 2],
  );
});

test("T2841: the distance of a point from a line", () => {
  const line: [number, number][] = [
    [0, 0],
    [10, 0],
    [10, 5],
  ];
  assert.strictEqual(distanceTo([3, 2], line), 2);
  assert.strictEqual(distanceTo([-3, 4], line), 5);
  assert.strictEqual(distanceTo([12, 3], line), 2);
  assert.strictEqual(distanceTo([1, 1], [line[0], line[0]]), Math.SQRT2);
});
