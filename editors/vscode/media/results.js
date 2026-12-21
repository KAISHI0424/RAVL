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

// T1632: the folded tables the user opened (kept open across re-runs).
const opened = new Set();

/** Show or hide folded table `table` under heading `h`. */
function setOpen(h, table, open) {
  table.hidden = !open;
  h.classList.toggle("open", open);
  if (open) {
    opened.add(h.dataset.title);
  } else {
    opened.delete(h.dataset.title);
  }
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
  let differences = 0;
  let folded = 0;
  document.getElementById("export").hidden = r.tables.length === 0;
  document.getElementById("clear").hidden = r.compared !== true;
  // T1636: pin this run as the baseline, or unpin it.
  const pin = document.getElementById("pin");
  pin.hidden = r.tables.length === 0;
  pin.textContent = r.pinned === true ? "Unpin" : "Pin";
  for (const t of r.tables) {
    // T1620: the title, and a button that copies the table as text.
    const h = el("h2");
    h.dataset.title = t.title;
    const copy = el("button", "Copy");
    copy.className = "copy";
    copy.title = "Copy this table as tab-separated text";
    copy.addEventListener("click", () => vscode.postMessage({ type: "copy", title: t.title }));
    // T1635: the same table as Markdown.
    const md = el("button", "MD");
    md.className = "markdown";
    md.title = "Copy this table as Markdown";
    md.addEventListener("click", () => vscode.postMessage({ type: "copy", title: t.title, as: "markdown" }));
    h.append(el("span", t.title), copy, md);
    root.append(h);
    const table = el("table");
    if (t.folded === true) {
      // T1632: a surface's strips, folded under the Strips table until
      // its heading is clicked (or a strip node opens it).
      h.classList.add("fold");
      table.classList.add("fold");
      setOpen(h, table, opened.has(t.title));
      folded += table.hidden ? 1 : 0;
      h.addEventListener("click", (e) => {
        if (e.target !== copy && e.target !== md) {
          setOpen(h, table, table.hidden);
        }
      });
    }
    const head = el("tr");
    for (const c of t.columns) {
      head.append(el("th", c));
    }
    table.append(head);
    t.rows.forEach((row, i) => {
      const tr = el("tr");
      row.forEach((cell, j) => {
        const td = el("td", cell);
        // T1621: the change since the previous run of the case.
        const d = Array.isArray(t.diffs) ? t.diffs[i]?.[j] : undefined;
        if (typeof d === "string" && d !== "") {
          const span = el("span", d);
          span.className = "diff";
          td.append(span);
          differences += 1;
        }
        tr.append(td);
      });
      table.append(tr);
    });
    root.append(table);
  }
  vscode.setState(stateOf(r));
  vscode.postMessage({ type: "drawn", heading: r.heading, tables: r.tables.length, differences, folded });
}

document.getElementById("export").addEventListener("click", () => vscode.postMessage({ type: "export" }));
document.getElementById("clear").addEventListener("click", () => vscode.postMessage({ type: "clear" }));
document.getElementById("pin").addEventListener("click", () => vscode.postMessage({ type: "pin" }));

window.addEventListener("message", (e) => {
  if (e.data?.type === "results") {
    draw(e.data.results);
  } else if (e.data?.type === "press") {
    // T1620: the extension's tests press a button the way a click does.
    const b =
      e.data.button === "export" || e.data.button === "clear" || e.data.button === "pin"
        ? document.getElementById(e.data.button)
        : [...document.querySelectorAll("h2")]
            .find((x) => x.dataset.title === e.data.title)
            ?.querySelector(e.data.button === "markdown" ? "button.markdown" : "button.copy");
    b?.click();
  } else if (e.data?.type === "scroll") {
    // T136: a results node of the tree shows its table; T1626: a strip
    // node, its row (marked until the next scroll).
    const h = [...document.querySelectorAll("h2")].find((x) => x.dataset.title === e.data.title);
    for (const r of document.querySelectorAll("tr.picked")) {
      r.classList.remove("picked");
    }
    const table = h?.nextElementSibling;
    // T1632: a folded table opens to show its table or row.
    const unfolded = h !== undefined && table?.hidden === true;
    if (unfolded) {
      setOpen(h, table, true);
    }
    const row = typeof e.data.row === "number" ? table?.querySelectorAll("tr")[e.data.row + 1] : undefined;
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
      unfolded,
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
