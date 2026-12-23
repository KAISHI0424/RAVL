// The `volar` program that the terminal commands run (T2566): Export STL,
// Run Sweep and Check Sweep File type `volar ...` in a terminal, where the
// program Run Case uses need not be on PATH. The terminal gets that
// program's folder first on its PATH, so the line typed stays readable and
// needs no shell's own quoting. Free of the vscode module so unit tests can
// load it.

import * as path from "path";

type Env = Readonly<Record<string, string | undefined>>;

/** PATH's name in `env`: Windows writes it `Path`, and ignores case. */
function pathKey(env: Env, windows: boolean): string {
  return (windows ? Object.keys(env).find((k) => k.toUpperCase() === "PATH") : undefined) ?? "PATH";
}

/**
 * The `volar` program the server runs unless it is the one on PATH, in the
 * server's order (`cli_path` in crates/volar-lsp/src/run.rs): the
 * `volar.cliPath` setting (`cliPath`, already checked for trust), the
 * `VOLAR_CLI` variable, `volar` beside the server; else `undefined`.
 */
export function volarProgram(
  cliPath: string,
  env: Env,
  serverPath: string | undefined,
  isFile: (p: string) => boolean,
  windows: boolean,
): string | undefined {
  const named = cliPath !== "" ? cliPath : env.VOLAR_CLI;
  if (named !== undefined && named !== "") {
    return named;
  }
  if (serverPath === undefined) {
    return undefined;
  }
  const p = windows ? path.win32 : path.posix;
  const beside = p.join(p.dirname(serverPath), windows ? "volar.exe" : "volar");
  return isFile(beside) ? beside : undefined;
}

/**
 * The variables a terminal needs for `volar` to be `program`: PATH with
 * the program's folder first. `undefined` when nothing has to change (no
 * program found: the one on PATH), when `program` is not a full path, or
 * when its file is not called `volar`, which no PATH can help.
 */
export function terminalEnv(
  program: string | undefined,
  env: Env,
  windows: boolean,
): Record<string, string> | undefined {
  const p = windows ? path.win32 : path.posix;
  if (program === undefined || !p.isAbsolute(program)) {
    return undefined;
  }
  const name = p.basename(program);
  if (windows ? !/^volar\.(exe|cmd|bat)$/i.test(name) : name !== "volar") {
    return undefined;
  }
  const key = pathKey(env, windows);
  const old = env[key] ?? "";
  return { [key]: old === "" ? p.dirname(program) : `${p.dirname(program)}${p.delimiter}${old}` };
}
