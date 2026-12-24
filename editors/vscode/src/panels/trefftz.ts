// T2842: the Trefftz plane panel: a webview that draws AVL's Trefftz plane
// plot (media/trefftz.js) of a file's last run. The geometry is asked from
// the server at each run, so a later edit doesn't move the plot's strips.

import * as crypto from "crypto";
import * as vscode from "vscode";
import type { LanguageClient } from "vscode-languageclient/node";
import type { RunEvent } from "../commands/report";

export const SHOW_TREFFTZ_COMMAND = "volar.showTrefftz";
export const TREFFTZ_VIEW_TYPE = "volar.trefftz";

/** The page's report after drawing. */
export interface TrefftzDrawn {
  /** "y", "z" or "trace". */
  readonly view: string;
  /** The curves shown (keys of media/trefftz.js CURVES). */
  readonly shown: readonly string[];
  readonly surfaces: number;
  /** The lines drawn (a rear view: a trace per surface and an arrow per strip). */
  readonly curves: number;
  /** The places a hover finds a strip at. */
  readonly points: number;
  /** Why nothing is drawn, or a caution; "" without one. */
  readonly note: string;
}

/** The one case of `volar solve --json` in a run's answer, or null. */
function caseOf(e: RunEvent): Record<string, unknown> | null {
  const cases = (e.answer?.result as { cases?: unknown[] } | null | undefined)?.cases;
  return e.answer?.ok === true && Array.isArray(cases) ? ((cases[0] as Record<string, unknown>) ?? null) : null;
}

/** The plot's heading: the file, the case and its title. */
export function trefftzHeading(uri: string, n: number, run: Record<string, unknown>): string {
  const name = decodeURIComponent(uri.split("/").pop() ?? uri);
  const title = typeof run.title === "string" ? run.title.trim() : "";
  return `${name}, case ${n}${title === "" || title === "-unnamed-" ? "" : `: ${title}`}`;
}

export class TrefftzPanel implements vscode.Disposable {
  private panel: vscode.WebviewPanel | undefined;
  private ready = false;
  private queue: unknown[] = [];
  private readonly drawn = new vscode.EventEmitter<TrefftzDrawn>();
  /** Fires after each drawing. */
  readonly onDidDraw = this.drawn.event;
  private readonly hovered = new vscode.EventEmitter<readonly string[] | null>();
  /** For tests: the hover box's lines after {@link hover}. */
  readonly onDidHover = this.hovered.event;
  private readonly picked = new vscode.EventEmitter<{ uri: string; case: number; surface: number; strip: number }>();
  /** Fires when a click picks a strip (surface and strip from 0). */
  readonly onDidPickStrip = this.picked.event;
  /** Each file's last solved run with its geometry, by URI. */
  private readonly plots = new Map<string, { case: number; message: Record<string, unknown> }>();
  /** The file shown. */
  private shownUri: string | undefined;

  constructor(
    private readonly extensionUri: vscode.Uri,
    private readonly client: LanguageClient,
  ) {}

  /** Whether the panel is open. */
  get visible(): boolean {
    return this.panel !== undefined;
  }

  /** The case of `uri` the panel can show without a run. */
  caseOf(uri: vscode.Uri): number | undefined {
    return this.plots.get(uri.toString())?.case;
  }

  /** Keeps run `e` for its file; an open panel turns to it. */
  async ran(e: RunEvent): Promise<void> {
    const run = caseOf(e);
    if (run === null) {
      return;
    }
    const geometry = await this.client.sendRequest<unknown>("volar/geometry", { textDocument: { uri: e.uri } });
    this.plots.set(e.uri, {
      case: e.case,
      message: {
        type: "plot",
        heading: trefftzHeading(e.uri, e.case, run),
        geometry,
        run,
        stale: e.answer?.stale === true,
      },
    });
    if (this.panel !== undefined) {
      this.draw(e.uri);
    }
  }

  /** Opens the panel (or brings it forward) with the last run of `uri`. */
  show(uri: vscode.Uri): void {
    if (this.panel === undefined) {
      this.attach(
        vscode.window.createWebviewPanel(
          TREFFTZ_VIEW_TYPE,
          "VOLAR Trefftz Plane",
          { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
          { enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [this.media()] },
        ),
      );
    } else {
      this.panel.reveal(undefined, true);
    }
    this.draw(uri.toString());
  }

  /** Takes back the panel VS Code restores after a reload; the page keeps its last plot. */
  restore(panel: vscode.WebviewPanel): void {
    panel.webview.options = { enableScripts: true, localResourceRoots: [this.media()] };
    this.attach(panel);
  }

  /** For tests: press a toolbar button ("views/z", "curves/ai"). */
  press(button: string): void {
    this.post({ type: "press", button });
  }

  /** For tests: the mouse on a strip, with a click when `click`. */
  hover(surface: number, strip: number, click = false): void {
    this.post({ type: "hover", surface, strip, click });
  }

  dispose(): void {
    this.panel?.dispose();
    this.drawn.dispose();
    this.hovered.dispose();
    this.picked.dispose();
  }

  private draw(uri: string): void {
    const plot = this.plots.get(uri);
    if (plot !== undefined && this.panel !== undefined) {
      this.shownUri = uri;
      this.panel.title = `VOLAR Trefftz Plane: ${decodeURIComponent(uri.split("/").pop() ?? "")}`;
      this.post(plot.message);
    }
  }

  private media(): vscode.Uri {
    return vscode.Uri.joinPath(this.extensionUri, "media");
  }

  private attach(panel: vscode.WebviewPanel): void {
    this.panel = panel;
    this.ready = false;
    panel.webview.html = this.html(panel.webview);
    panel.webview.onDidReceiveMessage((m) => this.receive(m));
    panel.onDidDispose(() => {
      this.panel = undefined;
      this.ready = false;
      this.queue = [];
    });
  }

  private post(message: unknown): void {
    if (this.panel === undefined) {
      return;
    }
    if (this.ready) {
      void this.panel.webview.postMessage(message);
    } else {
      this.queue.push(message);
    }
  }

  private receive(m: { type?: string } & Record<string, unknown>): void {
    if (m.type === "ready") {
      this.ready = true;
      const queued = this.queue;
      this.queue = [];
      queued.forEach((q) => this.post(q));
    } else if (m.type === "drawn") {
      this.drawn.fire({
        view: String(m.view),
        shown: Array.isArray(m.shown) ? m.shown.map(String) : [],
        surfaces: Number(m.surfaces),
        curves: Number(m.curves),
        points: Number(m.points),
        note: String(m.note ?? ""),
      });
    } else if (m.type === "hovered") {
      this.hovered.fire(Array.isArray(m.lines) ? m.lines.map(String) : null);
    } else if (m.type === "pick" && this.shownUri !== undefined) {
      const n = this.plots.get(this.shownUri)?.case;
      if (n !== undefined) {
        this.picked.fire({ uri: this.shownUri, case: n, surface: Number(m.surface), strip: Number(m.strip) });
      }
    }
  }

  private html(webview: vscode.Webview): string {
    const nonce = crypto.randomBytes(16).toString("base64");
    const main = webview.asWebviewUri(vscode.Uri.joinPath(this.media(), "trefftz-panel.js"));
    const csp = [
      "default-src 'none'",
      `style-src ${webview.cspSource} 'unsafe-inline'`,
      `script-src 'nonce-${nonce}' ${webview.cspSource}`,
    ].join("; ");
    return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta http-equiv="Content-Security-Policy" content="${csp}">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>VOLAR Trefftz Plane</title>
<style>
  body { margin: 0; padding: 8px 12px; color: var(--vscode-foreground); background: var(--vscode-editor-background); font-family: var(--vscode-font-family); font-size: 13px; }
  h1 { font-size: 14px; font-weight: 600; margin: 0 0 6px; }
  [hidden] { display: none !important; }
  #note { margin: 0 0 6px; color: var(--vscode-descriptionForeground); }
  #toolbar { display: flex; flex-wrap: wrap; gap: 4px 16px; margin-bottom: 6px; }
  #toolbar div { display: flex; flex-wrap: wrap; gap: 4px; }
  button { color: var(--vscode-foreground); background: transparent; border: 1px solid var(--vscode-button-border, var(--vscode-panel-border)); padding: 2px 8px; cursor: pointer; font-family: inherit; font-size: 12px; opacity: 0.65; }
  button[aria-pressed="true"] { opacity: 1; color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); }
  button:focus-visible { outline: 1px solid var(--vscode-focusBorder); }
  .key { vertical-align: middle; }
  #plot svg { display: block; }
  svg text { fill: currentColor; font-size: 11px; font-family: var(--vscode-font-family); }
  svg .name { font-size: 12px; }
  .grid { stroke: currentColor; stroke-opacity: 0.14; fill: none; }
  .axis { stroke: currentColor; stroke-opacity: 0.6; fill: none; }
  .curve { fill: none; stroke-width: 2; stroke-linejoin: round; }
  .arrow { stroke-width: 1.25; }
  .orange { stroke: var(--vscode-charts-orange); }
  .red { stroke: var(--vscode-charts-red); }
  .green { stroke: var(--vscode-charts-green); }
  .blue { stroke: var(--vscode-charts-blue); }
  .mark { fill: var(--vscode-foreground); stroke: var(--vscode-editor-background); stroke-width: 2; }
  #tip { position: fixed; pointer-events: none; padding: 4px 8px; font-size: 12px; white-space: nowrap; color: var(--vscode-editorHoverWidget-foreground, var(--vscode-foreground)); background: var(--vscode-editorHoverWidget-background, var(--vscode-editor-background)); border: 1px solid var(--vscode-editorHoverWidget-border, var(--vscode-panel-border)); }
  #tip div:first-child { font-weight: 600; }
</style>
</head>
<body>
<h1 id="heading"></h1>
<div id="note" role="status" hidden></div>
<div id="toolbar" role="toolbar" aria-label="Trefftz plane plot"><div id="views" role="group" aria-label="View"></div><div id="curves" role="group" aria-label="Curves"></div></div>
<div id="plot"></div>
<div id="tip" hidden></div>
<script type="module" nonce="${nonce}" src="${main.toString()}"></script>
</body>
</html>`;
  }
}
