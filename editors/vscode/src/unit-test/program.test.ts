// T2566: the terminal commands run the `volar` program Run Case uses.

import * as assert from "assert";
import { test } from "node:test";
import { terminalEnv, volarProgram } from "../program";

const none = () => false;
const all = () => true;

test("the program, in the server's order", () => {
  const env = { VOLAR_CLI: "/v/volar", PATH: "/usr/bin" };
  assert.strictEqual(volarProgram("/s/volar", env, "/x/server/volar-lsp", all, false), "/s/volar");
  assert.strictEqual(volarProgram("", env, "/x/server/volar-lsp", all, false), "/v/volar");
  for (const e of [{}, { VOLAR_CLI: "" }]) {
    assert.strictEqual(volarProgram("", e, "/x/server/volar-lsp", all, false), "/x/server/volar");
    assert.strictEqual(volarProgram("", e, "/x/server/volar-lsp", none, false), undefined);
    assert.strictEqual(volarProgram("", e, undefined, all, false), undefined);
  }
  const asked: string[] = [];
  const isFile = (p: string) => asked.push(p) > 0;
  assert.strictEqual(
    volarProgram("", {}, "C:\\My Planes\\server\\volar-lsp.exe", isFile, true),
    "C:\\My Planes\\server\\volar.exe",
  );
  assert.deepStrictEqual(asked, ["C:\\My Planes\\server\\volar.exe"]);
});

test("the terminal's PATH", () => {
  const env = { PATH: "/usr/bin:/bin", HOME: "/h" };
  assert.deepStrictEqual(terminalEnv("/my planes/volar", env, false), { PATH: "/my planes:/usr/bin:/bin" });
  assert.deepStrictEqual(terminalEnv("/a/volar", {}, false), { PATH: "/a" });
  // Windows: the variable's own spelling, `;` between folders.
  assert.deepStrictEqual(terminalEnv("C:\\t\\volar.exe", { Path: "C:\\Windows" }, true), { Path: "C:\\t;C:\\Windows" });
  assert.deepStrictEqual(terminalEnv("C:\\t\\VOLAR.CMD", { PATH: "C:\\W" }, true), { PATH: "C:\\t;C:\\W" });
  // Elsewhere `Path` is another variable.
  assert.deepStrictEqual(terminalEnv("/a/volar", { Path: "/x" }, false), { PATH: "/a" });
  // Nothing to change: the program on PATH, a bare or relative name, another file name.
  assert.strictEqual(terminalEnv(undefined, env, false), undefined);
  assert.strictEqual(terminalEnv("volar", env, false), undefined);
  assert.strictEqual(terminalEnv("./volar", env, false), undefined);
  assert.strictEqual(terminalEnv("/a/volar-old", env, false), undefined);
  assert.strictEqual(terminalEnv("/a/volar.exe", env, false), undefined);
  assert.strictEqual(terminalEnv("C:\\t\\volar-0.1.exe", { Path: "C:\\W" }, true), undefined);
});
