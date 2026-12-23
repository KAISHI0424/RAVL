// T2586: with the programs bundled (CI, VOLAR_EXPECT_BUNDLED=1, T1618) every
// run in the tests is a real one; without them a test may meet no `volar`.

import * as assert from "assert";
import * as fs from "fs";

/** Whether the extension under test brings volar-lsp and volar. */
export const BUNDLED = process.env.VOLAR_EXPECT_BUNDLED === "1";

/** Whether the tests run with a program that is not there (.vscode-test.mjs's "no-program"). */
export const MISSING = process.env.VOLAR_CLI !== undefined && !fs.existsSync(process.env.VOLAR_CLI);

/** Whether `answer` is a solved run: it must be with the programs bundled, and can't be without one. */
export function solved(answer: { readonly ok: boolean; readonly error?: string | null } | null | undefined): boolean {
  const ok = answer?.ok === true;
  assert.ok(ok || !BUNDLED, `the bundled volar failed: ${answer?.error ?? "no answer"}`);
  assert.ok(!(ok && MISSING), "a run solved without a volar program");
  return ok;
}
