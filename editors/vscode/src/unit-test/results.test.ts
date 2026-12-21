// T120: the results panel's tables for the b737 and bd `ravl/run` answers
// (crates/ravl-lsp/tests/run/*.json, checked against `ravl solve --json`
// and `ravl derivs --json` in crates/ravl-cli/tests/lsp_run.rs).

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import type { RunAnswer } from "../commands/report";
import {
  MODES_TABLE,
  avlNumber,
  csvCell,
  csvFileName,
  modeLabel,
  resultsCsv,
  resultTables,
  stripTableTitle,
  tableText,
  type Results,
} from "../panels/results-tables";

const FIXTURES = path.resolve(__dirname, "..", "..", "..", "..", "crates", "ravl-lsp", "tests", "run");

function load(name: string): RunAnswer {
  return JSON.parse(fs.readFileSync(path.join(FIXTURES, `${name}.json`), "utf8")) as RunAnswer;
}

/** The tables as text: a title line, then one line per row, cells joined by " | ". */
export function dumpResults(r: Results): string {
  return [
    r.heading,
    ...r.tables.flatMap((t) => [`## ${t.title}`, t.columns.join(" | "), ...t.rows.map((row) => row.join(" | "))]),
  ].join("\n");
}

const want = (name: string) =>
  fs
    .readFileSync(path.join(__dirname, "..", "..", "src", "unit-test", "results", `${name}.txt`), "utf8")
    .replace(/\r\n/g, "\n");

test("b737 tables, exact", () => {
  const r = resultTables(load("b737"), 1);
  assert.strictEqual(dumpResults(r) + "\n", want("b737"));
  assert.strictEqual(r.error, null);
  assert.strictEqual(r.stale, false);
});

test("bd tables, exact", () => {
  assert.strictEqual(dumpResults(resultTables(load("bd"), 1)) + "\n", want("bd"));
});

test("AVL's F format", () => {
  assert.strictEqual(avlNumber(1.16647, 5), "1.16647");
  assert.strictEqual(avlNumber(-1.6e-17, 5), "-0.00000");
  assert.strictEqual(avlNumber(-0, 5), "-0.00000");
  assert.strictEqual(avlNumber(0, 6), "0.000000");
  assert.strictEqual(avlNumber(4.770992030640923, 6), "4.770992");
  assert.strictEqual(avlNumber(-20.20423635781008, 6), "-20.204236");
  assert.strictEqual(avlNumber("NaN", 5), "NaN");
  assert.strictEqual(avlNumber(null, 5), "");
});

test("a failed run: the error, no tables; no derivatives: FT tables only", () => {
  const r = resultTables({ schema: 1, ok: false, result: null, error: "ravl solve: x", stale: true }, 9);
  assert.deepStrictEqual(r, { heading: "run case 9", tables: [], error: "ravl solve: x", stale: true });
  const b = load("b737");
  const only = resultTables({ ...b, derivatives: null }, 1);
  assert.deepStrictEqual(
    only.tables.map((t) => t.title),
    ["Reference", "Flight state", "Control deflections", "Forces and moments (FT)"],
  );
});

// T1629: bd case 1's modes (crates/ravl-lsp/tests/run/bd-modes.json, checked
// against `ravl modes --json` in crates/ravl-cli/tests/lsp_run.rs) after its
// FT and ST tables, as `ravl modes --table` names and orders them.
test("bd modes table, exact", () => {
  const a = { ...load("bd"), ...(load("bd-modes") as unknown as object) } as RunAnswer;
  const r = resultTables(a, 1);
  assert.strictEqual(r.tables[r.tables.length - 1].title, MODES_TABLE);
  assert.strictEqual(dumpResults(r) + "\n", want("bd") + want("bd-modes"));
  const only = resultTables({ schema: 1, ok: true, result: null, error: null, stale: false, modes: { cases: [] } }, 1);
  assert.deepStrictEqual(only.tables, []);
});

test("mode names", () => {
  assert.deepStrictEqual(["short_period", "phugoid", "dutch_roll", "roll", "spiral", "heave_like", 3].map(modeLabel), [
    "short period",
    "phugoid",
    "Dutch roll",
    "roll",
    "spiral",
    "heave like",
    "3",
  ]);
});

// T1626: vanilla case 1's strip tables (crates/ravl-lsp/tests/run/
// vanilla-strip-table.json, checked against `ravl solve --json` in
// crates/ravl-cli/tests/lsp_run.rs; it has no x_cp, so that column is blank).
test("vanilla strip tables, exact", () => {
  const r = resultTables(load("vanilla-strip-table"), 1);
  // The fixture holds only the surfaces, so the other tables are blank.
  const strips = { ...r, tables: r.tables.filter((t) => t.title.startsWith("Strips: ")) };
  assert.deepStrictEqual(
    strips.tables.map((t) => [t.title, t.rows.length]),
    [
      ["Strips: Wing", 12],
      ["Strips: Wing (YDUP)", 12],
      ["Strips: H-stab", 6],
      ["Strips: H-stab (YDUP)", 6],
      ["Strips: V-stab", 5],
    ],
  );
  assert.deepStrictEqual(r.tables.slice(-5), strips.tables, "the strip tables come last");
  assert.strictEqual(stripTableTitle("Fin"), "Strips: Fin");
  assert.strictEqual(dumpResults(strips) + "\n", want("vanilla-strips"));
  // Each row as AVL 3.52 printed it (reference/outputs/vanilla/text/fs-1.txt),
  // all but the centre of pressure, which the fixture leaves out.
  const fs1 = fs
    .readFileSync(
      path.resolve(FIXTURES, "..", "..", "..", "..", "reference", "outputs", "vanilla", "text", "fs-1.txt"),
      "utf8",
    )
    .split(/\r?\n/);
  const avl: string[][][] = [];
  for (let i = 0; i < fs1.length; i++) {
    if (/^\s+j\s+Xle\s+Yle/.test(fs1[i])) {
      const rows: string[][] = [];
      for (let k = i + 1; k < fs1.length && /^\s+\d+\s/.test(fs1[k]); k++) {
        rows.push(fs1[k].trim().split(/\s+/));
      }
      avl.push(rows);
    }
  }
  assert.strictEqual(avl.length, 5);
  // Equal numbers as printed; a printed -0.0000 equals 0.0000 (the sign of
  // a strip force that is rounding noise, as on the fin, is not compared).
  strips.tables.forEach((t, i) => {
    assert.strictEqual(t.rows.length, avl[i].length, t.title);
    t.rows.forEach((r, k) => {
      for (let c = 0; c < 14; c++) {
        assert.ok(
          Number(r[c]) === Number(avl[i][k][c]),
          `${t.title} row ${k + 1} column ${c}: ${r[c]} vs ${avl[i][k][c]}`,
        );
      }
    });
  });
});

// T1620: the Copy button's text (tab-separated, as the panel shows the
// cells) and the Export CSV file.
test("bd FT and ST tables copied as text, exact", () => {
  const r = resultTables(load("bd"), 1);
  const text = (title: string) => {
    const t = r.tables.find((x) => x.title === title);
    assert.ok(t, title);
    return tableText(t);
  };
  assert.strictEqual(text("Forces and moments (FT)"), want("bd-ft"));
  assert.strictEqual(text("Stability derivatives (ST)") + text("Control derivatives (ST, per degree)"), want("bd-st"));
});

test("b737 CSV: the heading, then one block per table with its headings", () => {
  const r = resultTables(load("b737"), 1);
  const csv = resultsCsv(r);
  assert.ok(csv.endsWith("\r\n"));
  const [first, ...blocks] = csv.split("\r\n\r\n");
  assert.strictEqual(first, csvCell(r.heading));
  assert.strictEqual(blocks.length, r.tables.length);
  const heads = blocks.map((b) => b.split("\r\n").slice(0, 2));
  assert.deepStrictEqual(heads, [
    ["Reference", ",value"],
    ["Flight state", ",value"],
    ["Control deflections", ",deflection"],
    ["Forces and moments (FT)", ",value"],
    ["Stability derivatives (ST)", ",alpha,beta,roll rate p,pitch rate q,yaw rate r"],
    ['"Control derivatives (ST, per degree)"', ",CL,CD,CY,Cl,Cm,Cn,CDff,e"],
    ["Stability", ",value"],
  ]);
  // Every row, cell for cell (no row cell of b737 needs quotes).
  blocks.forEach((b, i) => {
    const lines = b.replace(/\r\n$/, "").split("\r\n");
    assert.deepStrictEqual(
      lines.slice(2).map((l) => l.split(",")),
      r.tables[i].rows.map((row) => [...row]),
      r.tables[i].title,
    );
  });
});

test("CSV quoting and the export's file name", () => {
  assert.strictEqual(csvCell("Plane Vanilla, run case 1"), '"Plane Vanilla, run case 1"');
  assert.strictEqual(csvCell('a "b"'), '"a ""b"""');
  assert.strictEqual(csvCell("x\ny"), '"x\ny"');
  assert.strictEqual(csvCell("-0.00000"), "-0.00000");
  const csv = resultsCsv({
    heading: "h",
    tables: [{ title: "T, 1", columns: ["", "v"], rows: [["a,b", "1"]] }],
    error: null,
    stale: false,
  });
  assert.strictEqual(csv, 'h\r\n\r\n"T, 1"\r\n,v\r\n"a,b",1\r\n');
  assert.strictEqual(csvFileName("/x/y/bd.avl", 1), "bd-case-1.csv");
  assert.strictEqual(csvFileName("C:\\x\\b737.avl", 12), "b737-case-12.csv");
  assert.strictEqual(csvFileName("", 2), "ravl-case-2.csv");
});
