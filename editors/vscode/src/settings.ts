// The extension's settings (T131, `ravl.*` in package.json): read with a
// fallback to the default for a missing or invalid value. Free of the
// vscode module so unit tests can load it.

export type ColourMap = "rainbow" | "blue-white-red";
export type NumberFormat = "avl" | "significant";
/** T1665: how the results panel writes a change: the difference itself, or in percent of the other value. */
export type DifferenceMode = "absolute" | "relative";

export interface Settings {
  /** Run case Run Case runs without asking (from 1); 0 asks. */
  readonly defaultRunCase: number;
  /** Re-run the results panel's case on save (T121). */
  readonly autoRun: boolean;
  /** The 3D view's colour map (T138). */
  readonly colourMap: ColourMap;
  /** Numbers in the results panel: AVL's fixed decimals, or 6 significant digits. */
  readonly numberFormat: NumberFormat;
  /** T1665: changes as differences or percentages. */
  readonly differences: DifferenceMode;
}

export const DEFAULTS: Settings = {
  defaultRunCase: 0,
  autoRun: true,
  colourMap: "rainbow",
  numberFormat: "avl",
  differences: "absolute",
};

/** The settings from `get` (VS Code's `getConfiguration("ravl").get`), each checked. */
export function readSettings(get: (key: string) => unknown): Settings {
  const n = get("defaultRunCase");
  const auto = get("autoRun");
  const map = get("colourMap");
  const fmt = get("numberFormat");
  const diff = get("differences");
  return {
    defaultRunCase: typeof n === "number" && Number.isInteger(n) && n >= 0 ? n : DEFAULTS.defaultRunCase,
    autoRun: typeof auto === "boolean" ? auto : DEFAULTS.autoRun,
    colourMap: map === "rainbow" || map === "blue-white-red" ? map : DEFAULTS.colourMap,
    numberFormat: fmt === "avl" || fmt === "significant" ? fmt : DEFAULTS.numberFormat,
    differences: diff === "absolute" || diff === "relative" ? diff : DEFAULTS.differences,
  };
}
