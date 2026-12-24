// T2842: the Trefftz plane panel's page: draws the run the extension sends
// (media/trefftz-view.js), again when the panel's size changes, with buttons
// for AVL's views and curves, a strip's values beside the mouse and a click
// that picks the strip.

import { nearest } from "./plot-frame.js";
import { CURVES, headingNumbers, trefftzData, trefftzLimits, typedAxis } from "./trefftz.js";
import { VIEWS, stripLines, trefftzFile, trefftzSvg } from "./trefftz-view.js";

const vscode = acquireVsCodeApi();
const element = (id) => document.getElementById(id);
const [heading, note, plot, tip] = ["heading", "note", "plot", "tip"].map(element);

/** The page's state, kept over a reload: the last plot message, the view and the curves shown. */
const saved = vscode.getState() ?? {};
let message = saved.message ?? null;
let view = VIEWS.some((v) => v.key === saved.view) ? saved.view : "y";
let shown = Array.isArray(saved.shown) ? saved.shown : CURVES.map((c) => c.key);
/** T2844: the surface numbers shown, and the limits typed for each axis. */
let numbers = saved.numbers === true;
let limits = { y: "auto", z: "auto", load: "auto", ...saved.limits };
let size = null;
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

button("options", "numbers", "Surface numbers", "Show or hide each curve's surface number", () => {
  numbers = !numbers;
  draw();
});
button("options", "svg", "Save SVG", "Save the plot with its numbers as an SVG file", () => {
  const css = getComputedStyle(document.body);
  const of = (name) => css.getPropertyValue(`--vscode-${name}`);
  const colours = Object.fromEntries(["orange", "red", "green", "blue"].map((c) => [c, of(`charts-${c}`)]));
  colours.background = of("editor-background");
  colours.text = of("foreground");
  const svg = trefftzFile(
    data,
    view,
    shown,
    size,
    { numbers, limits },
    message.heading,
    headingNumbers(message.run),
    colours,
  );
  vscode.postMessage({ type: "save", svg, view });
});
const boxes = { across: element("across"), load: element("load") };
for (const [name, box] of Object.entries(boxes)) {
  box.addEventListener("change", () => {
    limits = { ...limits, [name === "across" ? view : "load"]: box.value.trim() || "auto" };
    draw();
  });
}

/** The heading's numbers in AVL's three columns, and the controls beside them (below in a narrow panel). */
function drawNumbers() {
  const { rows, controls } = data === null ? { rows: [], controls: [] } : headingNumbers(message.run);
  const row = (pairs) => {
    const tr = document.createElement("tr");
    for (const [name, value] of pairs) {
      const [th, td] = [document.createElement("th"), document.createElement("td")];
      th.textContent = name;
      td.textContent = value;
      tr.append(th, td);
    }
    return tr;
  };
  element("numbers").replaceChildren(...rows.map(row));
  element("controls").replaceChildren(...controls.map((c) => row([c])));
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
  element("limits").hidden = view === "trace";
  buttons.get("options/numbers").setAttribute("aria-pressed", String(numbers));
  drawNumbers();
  const errors = data === null || view === "trace" ? [] : drawLimits();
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
    size = { width, height };
    const drawn = trefftzSvg(data, view, shown, size, { numbers, limits });
    plot.innerHTML = drawn.svg;
    points = drawn.points;
  }
  vscode.setState({ message, view, shown, numbers, limits });
  vscode.postMessage({
    type: "drawn",
    view,
    shown,
    surfaces: data?.surfaces.length ?? 0,
    curves: plot.querySelectorAll(".curve").length,
    points: points.length,
    note: note.textContent,
    numbers: plot.querySelectorAll(".number").length,
    heading: ["numbers", "controls"].flatMap((id) =>
      [...element(id).rows].map((r) => [...r.cells].map((c) => c.textContent)),
    ),
    limits,
    errors,
  });
}

/** The limit boxes for this view's axes; the errors of what is typed in them. */
function drawLimits() {
  const own = trefftzLimits(data);
  element("across-name").textContent = `${view} limits`;
  return Object.entries(boxes).flatMap(([name, box]) => {
    const axis = name === "across" ? view : "load";
    const { error } = typedAxis(own[axis], limits[axis]);
    box.value = limits[axis];
    box.classList.toggle("bad", error !== null);
    box.title =
      error ?? `auto (${own[axis].min} ${own[axis].max} ${own[axis].step}), or a minimum, a maximum and a step`;
    return error === null ? [] : [error];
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
    // T2844: another file's axes are its own.
    if (message !== null && message.uri !== m.uri) {
      limits = { y: "auto", z: "auto", load: "auto" };
    }
    message = m;
    draw();
  } else if (m.type === "press") {
    // For tests: a button by its group and key ("views/z", "curves/ai").
    buttons.get(m.button)?.click();
  } else if (m.type === "limits") {
    // For tests: a limit typed in the "across" or "load" box.
    boxes[m.box].value = m.text;
    boxes[m.box].dispatchEvent(new Event("change"));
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
