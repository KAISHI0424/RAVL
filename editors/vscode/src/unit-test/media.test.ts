// T2933: the pages' scripts (media/), which nothing type-checks: each one
// parses as the module it is loaded as, and uses no name that neither it nor
// the browser has. A page that breaks either rule doesn't load at all.

import * as assert from "assert";
import { spawnSync } from "child_process";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import { test } from "node:test";
import { ESLint } from "eslint";

const ROOT = path.resolve(__dirname, "..", "..");
const MEDIA = path.join(ROOT, "media");
const SCRIPTS = fs.readdirSync(MEDIA).filter((f) => f.endsWith(".js"));

/** What `node --check` says of `file`: "" when it parses. */
function syntaxError(file: string): string {
  const r = spawnSync(process.execPath, ["--check", file], { encoding: "utf8" });
  return r.status === 0 ? "" : (/^SyntaxError: .*$/m.exec(r.stderr)?.[0] ?? r.stderr);
}

test("every page script parses as a module", () => {
  assert.ok(SCRIPTS.includes("geometry.js") && SCRIPTS.length >= 20, String(SCRIPTS.length));
  assert.deepStrictEqual(
    SCRIPTS.map((f) => [f, syntaxError(path.join(MEDIA, f))]).filter(([, e]) => e !== ""),
    [],
  );
});

test("a function declared twice is found by the parser", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "volar-media-"));
  try {
    fs.copyFileSync(path.join(MEDIA, "package.json"), path.join(dir, "package.json"));
    const file = path.join(dir, "geometry.js");
    const text = fs.readFileSync(path.join(MEDIA, "geometry.js"), "utf8");
    fs.writeFileSync(file, text + "\nfunction drawTriad() {}\n");
    assert.strictEqual(syntaxError(file), "SyntaxError: Identifier 'drawTriad' has already been declared");
  } finally {
    fs.rmSync(dir, { recursive: true });
  }
});

test("the page scripts pass ESLint, which finds a name nobody has", async () => {
  const eslint = new ESLint({ cwd: ROOT });
  const found = (await eslint.lintFiles(["media"])).flatMap((r) =>
    r.messages.map((m) => `${path.basename(r.filePath)}:${m.line}: ${m.message}`),
  );
  assert.deepStrictEqual(found, []);
  const of = async (text: string) =>
    (await eslint.lintText(text, { filePath: path.join(MEDIA, "geometry.js") }))[0].messages.map((m) => m.ruleId);
  assert.deepStrictEqual(await of('document.getElementById("legend").hidden = true;\n'), []);
  // An element's id is a name in the browser, until something else takes it.
  assert.deepStrictEqual(await of("legend.hidden = true;\n"), ["no-undef"]);
  assert.deepStrictEqual(await of("export function a() {}\nvar b = 1;\nvar b = a;\nb();\n"), [
    "no-var",
    "no-var",
    "no-redeclare",
  ]);
});
