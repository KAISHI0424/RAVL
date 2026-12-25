// T501: hand-written colour cases for each AVL rule the grammars follow.

import * as assert from "assert";
import { test } from "node:test";
import { tokenize } from "./tokenize";

/** The scope list (without the root) of the token covering `text` on line `line`. */
async function scopesOf(scope: string, src: string, line: number, text: string, nth = 0): Promise<string> {
  const lines = await tokenize(scope, src);
  const row = lines[line];
  assert.ok(row, `no line ${line}`);
  const hits = row.filter((t) => t.text.trim() === text);
  const hit = hits[nth];
  assert.ok(hit, `no token '${text}' on line ${line}: ${JSON.stringify(row.map((t) => t.text))}`);
  return hit.scopes.slice(1).join(" ");
}

const avl = (src: string, line: number, text: string, nth = 0) => scopesOf("source.avl", src, line, text, nth);

test("title is the first significant line, after comments", async () => {
  const src = "# comment\n! another\n  My Plane 2\n0.0\n";
  assert.strictEqual(await avl(src, 0, "# comment"), "comment.line.avl");
  assert.strictEqual(await avl(src, 1, "! another"), "comment.line.avl");
  assert.strictEqual(await avl(src, 2, "My Plane 2"), "entity.name.type.title.avl");
  assert.strictEqual(await avl(src, 3, "0.0"), "constant.numeric.avl");
});

test("a title that looks like a keyword is still the title", async () => {
  assert.strictEqual(await avl("SURFACE test plane\n", 0, "SURFACE test plane"), "entity.name.type.title.avl");
});

const KEYWORDS = [
  "SECTION",
  "YDUPLICATE",
  "SCALE",
  "TRANSLATE",
  "ANGLE",
  "AINC",
  "NOWAKE",
  "NOALBE",
  "NOLOAD",
  "COMPONENT",
  "INDEX",
  "NACA",
  "AIRFOIL",
  "CLAF",
  "CDCL",
  "CONTROL",
  "DESIGN",
  "CORE",
  "BSEC",
];

test("every keyword, full, 4-letter and in any case", async () => {
  for (const k of KEYWORDS) {
    for (const form of [k, k.slice(0, 4), k.toLowerCase(), `  ${k[0]}${k.slice(1).toLowerCase()}`]) {
      const src = `title\n${form}\n`;
      assert.strictEqual(await avl(src, 1, form.trim()), "keyword.other.avl", form);
    }
  }
});

test("three letters are not a keyword", async () => {
  const lines = await tokenize("source.avl", "title\nSEC\n");
  assert.deepStrictEqual(
    lines[1].map((t) => t.scopes.slice(1)),
    [[]],
  );
});

test("SURFACE and BODY name the next significant line", async () => {
  const src = "t\nSURFACE\n# c\n\n  Main Wing  \nBODY\nFuse 1\nSECTION\n";
  assert.strictEqual(await avl(src, 1, "SURFACE"), "keyword.control.block.avl");
  assert.strictEqual(await avl(src, 2, "# c"), "comment.line.avl");
  assert.strictEqual(await avl(src, 4, "Main Wing"), "entity.name.section.avl");
  assert.strictEqual(await avl(src, 5, "BODY"), "keyword.control.block.avl");
  assert.strictEqual(await avl(src, 6, "Fuse 1"), "entity.name.section.avl");
  assert.strictEqual(await avl(src, 7, "SECTION"), "keyword.other.avl");
});

test("a surface named like a keyword is a name", async () => {
  assert.strictEqual(await avl("t\nSURF\nSECTION tail\n", 2, "SECTION tail"), "entity.name.section.avl");
});

test("AFILE and BFILE take a file name on the next line", async () => {
  const src = "t\nAFILE 0.0 1.0\nsd7037.dat\nBFILE\n! c\nfuseBD.dat\n";
  assert.strictEqual(await avl(src, 1, "AFILE"), "keyword.other.file.avl");
  assert.strictEqual(await avl(src, 1, "1.0"), "constant.numeric.avl");
  assert.strictEqual(await avl(src, 2, "sd7037.dat"), "string.unquoted.filename.avl");
  assert.strictEqual(await avl(src, 5, "fuseBD.dat"), "string.unquoted.filename.avl");
});

test("numbers: signs, decimals, exponents with E or D", async () => {
  for (const n of ["0", "-1", "+2.", ".5", "-.25", "1.0E-3", "2d+02", "3.5e7"]) {
    assert.strictEqual(await avl(`t\n${n} 1\n`, 1, n), "constant.numeric.avl", n);
  }
});

test("parts of words are not numbers", async () => {
  const lines = await tokenize("source.avl", "t\nSECTION\nflap2 x1.5 1.2.3\n");
  const scoped = lines[2].filter((t) => t.scopes.length > 1);
  assert.deepStrictEqual(
    scoped.map((t) => t.text),
    [],
  );
});

test("'!' after text ends the line; '!' after leading blanks does not", async () => {
  const src = "t\n1.0 2.0 ! note 3.0\n   ! not a comment\n";
  assert.strictEqual(await avl(src, 1, "! note 3.0"), "comment.line.exclamation.avl");
  assert.strictEqual(await avl(src, 1, "2.0"), "constant.numeric.avl");
  const lines = await tokenize("source.avl", src);
  assert.ok(lines[2].every((t) => !t.scopes.some((s) => s.startsWith("comment"))));
});

test("'#' only starts a comment in column 1", async () => {
  const lines = await tokenize("source.avl", "t\n  # not a comment\n");
  assert.ok(lines[1].every((t) => !t.scopes.some((s) => s.startsWith("comment"))));
});

test("EOF keyword", async () => {
  assert.strictEqual(await avl("t\nEOF\n", 1, "EOF"), "keyword.control.eof.avl");
});

test("CRLF and CR line ends colour the same as LF", async () => {
  const lf = await tokenize("source.avl", "t\nSURFACE\nWing\n8 1.0 12 1.0\n");
  for (const nl of ["\r\n", "\r"]) {
    const other = await tokenize("source.avl", ["t", "SURFACE", "Wing", "8 1.0 12 1.0", ""].join(nl));
    assert.deepStrictEqual(other, lf);
  }
});

const mass = (src: string, line: number, text: string) => scopesOf("source.avl-mass", src, line, text);

test("mass file: comments, unit lines, scale and offset lines, data", async () => {
  const src = "# head\nLunit = 0.0254 m\n*  1.0 2.0\n+  0.5\n 0.1773 0.02 ! wing\n";
  assert.strictEqual(await mass(src, 0, "# head"), "comment.line.avl");
  assert.strictEqual(await mass(src, 1, "Lunit"), "variable.parameter.avl-mass");
  assert.strictEqual(await mass(src, 1, "="), "keyword.operator.assignment.avl-mass");
  assert.strictEqual(await mass(src, 1, "0.0254"), "constant.numeric.avl-mass");
  assert.strictEqual(await mass(src, 2, "*"), "keyword.operator.avl-mass");
  assert.strictEqual(await mass(src, 3, "+"), "keyword.operator.avl-mass");
  assert.strictEqual(await mass(src, 4, "0.1773"), "constant.numeric.avl-mass");
  assert.strictEqual(await mass(src, 4, "! wing"), "comment.line.exclamation.avl-mass");
});

const run = (src: string, line: number, text: string) => scopesOf("source.avl-run", src, line, text);

test("run file: case header, constraints, parameters with units", async () => {
  const src = [
    " ---------------------------------------------",
    " Run case  1:  -unnamed-  ",
    " alpha        ->  CL          =  0.544438",
    " elevator     ->  Cm pitchmom =   0.00000",
    " velocity  =   250.000     m/s",
    " Iyy       =  0.270824E+07 kg-m^2",
    " Ixx       =   706684.     kg-m^2",
  ].join("\n");
  assert.strictEqual(
    await run(src, 0, "---------------------------------------------"),
    "punctuation.separator.rule.avl-run",
  );
  assert.strictEqual(await run(src, 1, "Run case"), "keyword.other.avl-run");
  assert.strictEqual(await run(src, 1, "1"), "constant.numeric.avl-run");
  assert.strictEqual(await run(src, 1, "-unnamed-"), "entity.name.section.avl-run");
  assert.strictEqual(await run(src, 2, "alpha"), "variable.other.avl-run");
  assert.strictEqual(await run(src, 2, "->"), "keyword.operator.avl-run");
  assert.strictEqual(await run(src, 2, "CL"), "variable.parameter.avl-run");
  assert.strictEqual(await run(src, 3, "Cm pitchmom"), "variable.parameter.avl-run");
  assert.strictEqual(await run(src, 2, "0.544438"), "constant.numeric.avl-run");
  assert.strictEqual(await run(src, 4, "velocity"), "variable.parameter.avl-run");
  assert.strictEqual(await run(src, 4, "m/s"), "support.constant.unit.avl-run");
  assert.strictEqual(await run(src, 5, "0.270824E+07"), "constant.numeric.avl-run");
  assert.strictEqual(await run(src, 5, "kg-m^2"), "support.constant.unit.avl-run");
  // T2555: a value ending in a dot (b737.run's Ixx).
  assert.strictEqual(await run(src, 6, "706684."), "constant.numeric.avl-run");
  assert.strictEqual(await run(src, 6, "kg-m^2"), "support.constant.unit.avl-run");
});

const polars = (src: string, line: number, text: string) => scopesOf("source.avl-polars", src, line, text);

test("T3066: section polars file: comments, swept, sections and flap tables", async () => {
  const src = [
    "# head, 1, a.csv",
    "  # Wing, 1, a.csv",
    "swept",
    "Main wing, 1, root 1.csv; root 2.csv",
    "swept, 2, b.csv",
    "flap elevator, -10 = up.csv; 0 = zero.csv",
    "Wing, 1",
  ].join("\n");
  const [name, number, file] = ["entity.name.section", "constant.numeric", "string.unquoted"].map((s) => `${s}.avl-polars`);
  assert.strictEqual(await polars(src, 0, "# head, 1, a.csv"), "comment.line.avl");
  assert.strictEqual(await polars(src, 1, "# Wing, 1, a.csv"), "comment.line.avl");
  assert.strictEqual(await polars(src, 2, "swept"), "keyword.other.avl-polars");
  assert.strictEqual(await polars(src, 3, "Main wing"), name);
  assert.strictEqual(await polars(src, 3, "1"), number);
  assert.strictEqual(await polars(src, 3, "root 1.csv"), file);
  assert.strictEqual(await polars(src, 3, "root 2.csv"), file);
  // A surface may be named as the keyword is.
  assert.strictEqual(await polars(src, 4, "swept"), name);
  assert.strictEqual(await polars(src, 5, "flap"), "keyword.other.avl-polars");
  assert.strictEqual(await polars(src, 5, "elevator"), "variable.other.avl-polars");
  assert.strictEqual(await polars(src, 5, "-10"), number);
  assert.strictEqual(await polars(src, 5, "="), "keyword.operator.assignment.avl-polars");
  assert.strictEqual(await polars(src, 5, "zero.csv"), file);
  assert.strictEqual(await polars(src, 6, "Wing"), name);
});
