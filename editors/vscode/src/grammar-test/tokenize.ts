// T501: tokenize text with the extension's TextMate grammars, the way VS Code
// does (vscode-textmate + vscode-oniguruma), for the grammar tests.

import * as fs from "fs";
import * as path from "path";
import * as oniguruma from "vscode-oniguruma";
import * as textmate from "vscode-textmate";

/** The extension folder (`editors/vscode`). */
export const EXTENSION_DIR = path.resolve(__dirname, "..", "..");
/** AVL's own sample files. */
export const SAMPLES_DIR = path.resolve(EXTENSION_DIR, "..", "..", "reference", "avl-3.52", "runs");

const GRAMMARS: Record<string, string> = {
  "source.avl": "avl.tmLanguage.json",
  "source.avl-mass": "avl-mass.tmLanguage.json",
  "source.avl-run": "avl-run.tmLanguage.json",
  "source.avl-polars": "avl-polars.tmLanguage.json",
};

/** One token: its text and its scopes, outermost first. */
export interface Token {
  readonly text: string;
  readonly start: number;
  readonly scopes: readonly string[];
}

let registry: Promise<textmate.Registry> | undefined;

function getRegistry(): Promise<textmate.Registry> {
  registry ??= (async () => {
    const wasm = fs.readFileSync(require.resolve("vscode-oniguruma/release/onig.wasm"));
    await oniguruma.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));
    return new textmate.Registry({
      onigLib: Promise.resolve({
        createOnigScanner: (patterns: string[]) => new oniguruma.OnigScanner(patterns),
        createOnigString: (s: string) => new oniguruma.OnigString(s),
      }),
      loadGrammar: async (scope: string) => {
        const file = GRAMMARS[scope];
        if (file === undefined) {
          return null;
        }
        const full = path.join(EXTENSION_DIR, "syntaxes", file);
        return textmate.parseRawGrammar(fs.readFileSync(full, "utf8"), full);
      },
    });
  })();
  return registry;
}

/** Tokens of every line of `text` (lines split on LF, CRLF or CR). */
export async function tokenize(scope: string, text: string): Promise<Token[][]> {
  const grammar = await (await getRegistry()).loadGrammar(scope);
  if (grammar === null) {
    throw new Error(`no grammar for ${scope}`);
  }
  let state = textmate.INITIAL;
  const out: Token[][] = [];
  for (const line of text.split(/\r\n|\r|\n/)) {
    const r = grammar.tokenizeLine(line, state);
    out.push(
      r.tokens.map((t) => ({
        text: line.slice(t.startIndex, Math.min(t.endIndex, line.length)),
        start: t.startIndex,
        scopes: t.scopes,
      })),
    );
    state = r.ruleStack;
  }
  return out;
}

/** The snapshot text of a file: each line, then a marker row per scoped token. */
export function snapshot(lines: readonly Token[][], source: string): string {
  const rows: string[] = [];
  source.split(/\r\n|\r|\n/).forEach((line, i) => {
    rows.push(`>${line}`);
    for (const t of lines[i] ?? []) {
      if (t.scopes.length > 1 && t.text.trim() !== "") {
        rows.push(`#${" ".repeat(t.start)}${"^".repeat(t.text.length)} ${t.scopes.slice(1).join(" ")}`);
      }
    }
  });
  return rows.join("\n") + "\n";
}
