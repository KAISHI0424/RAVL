// The results panel's webview (T120): draws the tables the extension sends
// (src/panels/results-tables.ts) and reports back when it has drawn them.

import { restoredResults, stateOf } from "./results-state.js";

const vscode = acquireVsCodeApi();

function el(tag, text) {
  const e = document.createElement(tag);
  if (text !== undefined) {
    e.textContent = text;
  }
  return e;
}

function draw(r) {
  document.getElementById("heading").textContent = r.heading;
  const note = document.getElementById("note");
  note.hidden = !r.stale;
  note.textContent = r.stale ? "The editor has unsaved changes: these results are for the saved file." : "";
  const banner = document.getElementById("banner");
  banner.hidden = r.error === null || r.error === "";
  banner.textContent = r.error ?? "";
  const root = document.getElementById("tables");
  root.replaceChildren();
  for (const t of r.tables) {
    root.append(el("h2", t.title));
    const table = el("table");
    const head = el("tr");
    for (const c of t.columns) {
      head.append(el("th", c));
    }
    table.append(head);
    for (const row of t.rows) {
      const tr = el("tr");
      for (const cell of row) {
        tr.append(el("td", cell));
      }
      table.append(tr);
    }
    root.append(table);
  }
  vscode.setState(stateOf(r));
  vscode.postMessage({ type: "drawn", heading: r.heading, tables: r.tables.length });
}

window.addEventListener("message", (e) => {
  if (e.data?.type === "results") {
    draw(e.data.results);
  } else if (e.data?.type === "scroll") {
    // T136: a results node of the tree shows its table; T1626: a strip
    // node, its row (marked until the next scroll).
    const h = [...document.querySelectorAll("h2")].find((x) => x.textContent === e.data.title);
    for (const r of document.querySelectorAll("tr.picked")) {
      r.classList.remove("picked");
    }
    const row =
      typeof e.data.row === "number" ? h?.nextElementSibling?.querySelectorAll("tr")[e.data.row + 1] : undefined;
    if (row !== undefined) {
      row.classList.add("picked");
      row.scrollIntoView({ block: "center" });
    } else {
      h?.scrollIntoView({ block: "start" });
    }
    const found = h !== undefined && (typeof e.data.row !== "number" || row !== undefined);
    vscode.postMessage({
      type: "scrolled",
      title: e.data.title,
      found,
      ...(typeof e.data.row === "number" ? { row: e.data.row } : {}),
    });
  }
});
// T131: after a reload, draw the tables this panel last showed.
const saved = restoredResults(vscode.getState());
if (saved !== null) {
  draw(saved);
}
vscode.postMessage({ type: "ready" });
