// T2842: the Trefftz plane panel's page: draws the run the extension sends
// (media/trefftz-view.js), again when the panel's size changes, with buttons
// for AVL's views and curves, a strip's values beside the mouse and a click
// that picks the strip.

import { nearest } from "./plot-frame.js";
import { CURVES, trefftzData } from "./trefftz.js";
import { VIEWS, stripLines, trefftzSvg } from "./trefftz-view.js";

const vscode = acquireVsCodeApi();
const element = (id) => document.getElementById(id);
const [heading, note, plot, tip] = ["heading", "note", "plot", "tip"].map(element);

/** The page's state, kept over a reload: the last plot message, the view and the curves shown. */
const saved = vscode.getState() ?? {};
let message = saved.message ?? null;
let view = VIEWS.some((v) => v.key === saved.view) ? saved.view : "y";
let shown = Array.isArray(saved.shown) ? saved.shown : CURVES.map((c) => c.key);
let data = null;
let points = [];

const buttons = new Map();
const button = (group, key, label, title, press) => {
  const b = document.createElement("button");
  b.title = title;
  b.append(label);
  b.addEventListener("click", press);
  element(group).append(b);
  buttons.set(`${group}/${key}`, b);
  return b;
};
for (const v of VIEWS) {
  button("views", v.key, v.label, `The Trefftz plane plot: ${v.label.toLowerCase()}`, () => {
    view = v.key;
    draw();
  });
}
for (const c of CURVES) {
  const b = button("curves", c.key, ` ${c.name}`, `Show or hide the ${c.label} (${c.name})`, () => toggle(c.key));
  b.insertAdjacentHTML(
    "afterbegin",
    `<svg class="key" width="26" height="8" aria-hidden="true"><path class="curve ${c.colour}" stroke-dasharray="${c.dash}" d="M 1 4 H 25"/></svg>`,
  );
}

function toggle(key) {
  shown = CURVES.map((c) => c.key).filter((k) => (k === key ? !shown.includes(k) : shown.includes(k)));
  draw();
}

function draw() {
  tip.hidden = true;
  data = message === null ? null : trefftzData(message.geometry, message.run);
  heading.textContent = message?.heading ?? "Run a case from the VOLAR Model tree.";
  note.textContent =
    message === null
      ? ""
      : data === null
        ? (message.error ?? "This run doesn't match the file as it is now. Run the case again.")
        : message.stale === true
          ? "The file has unsaved changes: the run used the saved file."
          : "";
  note.hidden = note.textContent === "";
  element("toolbar").hidden = data === null;
  element("curves").hidden = view === "trace";
  for (const v of VIEWS) {
    buttons.get(`views/${v.key}`).setAttribute("aria-pressed", String(v.key === view));
  }
  for (const c of CURVES) {
    buttons.get(`curves/${c.key}`).setAttribute("aria-pressed", String(shown.includes(c.key)));
  }
  points = [];
  if (data === null) {
    plot.replaceChildren();
  } else {
    const width = Math.max(200, Math.floor(plot.clientWidth));
    const room = Math.floor(window.innerHeight - plot.getBoundingClientRect().top - 8);
    const height = Math.max(180, Math.min(room, Math.round(0.75 * width)));
    const drawn = trefftzSvg(data, view, shown, { width, height });
    plot.innerHTML = drawn.svg;
    points = drawn.points;
  }
  vscode.setState({ message, view, shown });
  vscode.postMessage({
    type: "drawn",
    view,
    shown,
    surfaces: data?.surfaces.length ?? 0,
    curves: plot.querySelectorAll(".curve").length,
    points: points.length,
    note: note.textContent,
  });
}

/** Shows the strip at point `k` beside it, or hides the box (k < 0). */
function show(k) {
  const p = points[k];
  const lines = p === undefined ? null : stripLines(data, p.surface, p.strip);
  plot.querySelectorAll(".mark").forEach((m) => m.remove());
  tip.hidden = lines === null;
  if (lines === null) {
    return null;
  }
  tip.replaceChildren(
    ...lines.map((text) => {
      const row = document.createElement("div");
      row.textContent = text;
      return row;
    }),
  );
  // Every curve's point of the strip.
  for (const q of points.filter((q) => q.surface === p.surface && q.strip === p.strip)) {
    const dot = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    dot.setAttribute("class", "mark");
    dot.setAttribute("cx", q.x);
    dot.setAttribute("cy", q.y);
    dot.setAttribute("r", "4");
    plot.firstElementChild.append(dot);
  }
  const at = plot.getBoundingClientRect();
  const [w, h] = [tip.offsetWidth, tip.offsetHeight];
  const x = at.left + p.x + 14;
  tip.style.left = `${Math.max(4, x + w > window.innerWidth - 4 ? at.left + p.x - w - 14 : x)}px`;
  tip.style.top = `${Math.max(4, Math.min(at.top + p.y - h / 2, window.innerHeight - h - 4))}px`;
  return lines;
}

const under = (e) => {
  const at = plot.getBoundingClientRect();
  return nearest(points, e.clientX - at.left, e.clientY - at.top);
};
plot.addEventListener("mousemove", (e) => show(under(e)));
plot.addEventListener("mouseleave", () => show(-1));
const pick = (k) => {
  if (points[k] !== undefined) {
    vscode.postMessage({ type: "pick", surface: points[k].surface, strip: points[k].strip });
  }
};
plot.addEventListener("click", (e) => pick(under(e)));

window.addEventListener("message", ({ data: m }) => {
  if (m.type === "plot") {
    message = m;
    draw();
  } else if (m.type === "press") {
    // For tests: a button by its group and key ("views/z", "curves/ai").
    buttons.get(m.button)?.click();
  } else if (m.type === "hover") {
    // For tests: the mouse on a strip's first point; it answers with the box's lines.
    const k = points.findIndex((p) => p.surface === m.surface && p.strip === m.strip);
    vscode.postMessage({ type: "hovered", lines: show(k) });
    if (m.click === true) {
      pick(k);
    }
  }
});
window.addEventListener("resize", draw);
draw();
vscode.postMessage({ type: "ready" });
