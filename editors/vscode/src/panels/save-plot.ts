// T2883: the file a saved plot goes to: an SVG file, or a PNG picture of
// twice the plot's size for slides and documents that take no SVG.

import * as vscode from "vscode";

/** A plot as its page sends it: the SVG file's text, and its picture (a PNG file in base 64). */
export interface PlotFile {
  readonly svg: string;
  readonly png: string;
}

/** The plot in the message `m` of a page. */
export const plotOf = (m: Record<string, unknown>): PlotFile => ({
  svg: String(m.svg ?? ""),
  png: String(m.png ?? ""),
});

/**
 * Writes `plot` to `target`, or to a file the user picks (`offered` first,
 * under `title`): as a picture when its name ends in `.png`, else as SVG.
 * The file written, if any.
 */
export async function writePlot(
  plot: PlotFile,
  target: vscode.Uri | undefined,
  offered: vscode.Uri | undefined,
  title: string,
): Promise<vscode.Uri | undefined> {
  if (plot.svg === "") {
    return undefined;
  }
  const uri =
    target ??
    (await vscode.window.showSaveDialog({
      defaultUri: offered,
      filters: { "SVG drawing": ["svg"], "PNG picture": ["png"] },
      title,
    }));
  if (uri !== undefined) {
    const data = /\.png$/i.test(uri.path) ? Buffer.from(plot.png, "base64") : Buffer.from(plot.svg, "utf8");
    await vscode.workspace.fs.writeFile(uri, data);
  }
  return uri;
}
