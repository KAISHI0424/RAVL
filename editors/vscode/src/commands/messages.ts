// The palette commands' ids and fixed texts (T135). Free of the vscode
// module so unit tests can load them.

export const COMMANDS = {
  runCase: "ravl.runCase",
  trim: "ravl.trim",
  showModes: "ravl.showModes",
  runSweep: "ravl.runSweep",
  exportStl: "ravl.exportStl",
} as const;

/** What a command says when it can't do its job yet or here. */
export const MESSAGES = {
  trimNotYet: "RAVL: Trim is not available yet. Run Case already trims a case whose .run file sets trim constraints.",
  modesNotYet: "RAVL: Show Modes is not available yet. Run `ravl modes FILE --case N` in a terminal meanwhile.",
  noAvl: "RAVL: open an .avl file first.",
  noSweep: "RAVL: open a .sweep.toml file first.",
  untrusted: "RAVL: trust this folder to run the ravl program from it.",
  noCases: "RAVL: this file has no run cases.",
} as const;

/** A path quoted for a terminal command line (bash, zsh, PowerShell and cmd read double quotes). */
export function quoted(path: string): string {
  return JSON.stringify(path);
}

/** The terminal command that writes the STL file of `avl` (the `.avl` path) beside it. */
export function stlCommand(avl: string): string {
  const out = avl.replace(/\.avl$/i, "") + ".stl";
  return `ravl stl ${quoted(avl)} -o ${quoted(out)}`;
}

/** The terminal command that runs the sweep file `file`. */
export function sweepCommand(file: string): string {
  return `ravl sweep ${quoted(file)}`;
}
