// T2845, T2846: the root locus panel's page: draws every run case's roots
// (media/roots-view.js) with the cases' parameters above them, a mode's
// numbers beside the mouse, limits, an eigenvalue file laid over them and a
// click that selects a root.

import { nearest } from "./plot-frame.js";
import { Notes } from "./plot-notes.js";
import {
  copyPicture,
  COPY_TITLE,
  follow,
  placeOf,
  pngOf,
  roomFor,
  showTip,
  themeColours,
  toolbar,
} from "./plot-page.js";
import { Zoom } from "./plot-zoom.js";
import { PARAMETERS, caseColour, rootAxes, rootCases } from "./roots.js";
import { parameterText, rootLines, rootsFile, rootsSvg } from "./roots-view.js";
import { typedAxis } from "./trefftz.js";

const vscode = acquireVsCodeApi();
const element = (id) => document.getElementById(id);
const [heading, note, plot] = ["heading", "note", "plot"].map(element);

/** The page's state, kept over a reload. */
const saved = vscode.getState() ?? {};
let message = saved.message ?? null;
let limits = { x: "auto", y: "auto", ...saved.limits };
/** The eigenvalue file laid over the plot: `{name, roots}`, or null. */
let overlay = saved.overlay ?? null;
let overlayError = "";
/** The root clicked: `{case, root}` from 0. */
let selected = null;
let cases = [];
let axes = null;
let size = null;
let points = [];
/** T2910: where the plot's axes are and what they span (null: no plot). */
let area = null;

const { buttons, add } = toolbar();
add(
  "options",
  "overlay",
  "Overlay file...",
  "Lay the roots of an eigenvalue file (AVL's W, or volar modes) over the plot, or take them off",
  () => {
    if (overlay === null) {
      vscode.postMessage({ type: "overlay" });
    } else {
      overlay = null;
      draw();
    }
  },
);
add(
  "options",
  "animate",
  "Animate",
  "Show the selected mode's motion in the 3D view (click a root to select it)",
  () => {
    const c = cases[selected.case];
    vscode.postMessage({
      type: "animate",
      run: message.result.cases.find((r) => r.case === c.case),
      mode: c.roots[selected.root].mode,
    });
  },
);
add("options", "again", "Run again", "Find every run case's roots again, after an edit", () =>
  vscode.postMessage({ type: "again" }),
);
/** The heading, with (T2902) the runs that the thin lines join. */
const headingText = () =>
  `${message.heading}${message.moved ? `. Thin lines: case ${message.moved.case} from ${message.moved.label} (small circles)` : ""}`;
/** The plot with its parameters as an SVG file. */
const svgNow = () =>
  rootsFile(
    cases,
    size,
    axes,
    { overlay: overlay?.roots, selected, notes: notes.visible, moved: message.moved },
    headingText(),
    themeColours(),
  );
add("options", "svg", "Save plot", "Save the plot with its parameters as an SVG or PNG file", async () => {
  const svg = svgNow();
  vscode.postMessage({ type: "save", svg, png: await pngOf(svg) });
});
const copyButton = add("options", "copy", "Copy picture", COPY_TITLE, async () => {
  vscode.postMessage(await copyPicture(await pngOf(svgNow()), copyButton));
});
/** T2887: the notes on each file's plot. */
const notes = new Notes(
  plot,
  add,
  saved.notes,
  () => {
    keep();
    vscode.postMessage({ type: "notes", notes: notes.list });
  },
  () => area,
);
const keep = () => vscode.setState({ message, limits, overlay, notes: notes.all });
const boxes = { x: element("x"), y: element("y") };
for (const [name, box] of Object.entries(boxes)) {
  box.addEventListener("change", () => {
    limits = { ...limits, [name]: box.value.trim() || "auto" };
    draw();
  });
}

/** PLTPAR's table: a row per case, its circle in the case's colour. */
function drawParameters() {
  const row = (tag, texts) => {
    const tr = document.createElement("tr");
    tr.append(
      ...texts.map((text) => {
        const cell = document.createElement(tag);
        cell.textContent = text;
        return cell;
      }),
    );
    return tr;
  };
  element("parameters").replaceChildren(
    ...(cases.length === 0 ? [] : [row("th", ["case", ...PARAMETERS.map(([name]) => name)])]),
    ...cases.map((c) => {
      const tr = row("td", [` ${c.case}${c.apart === "" ? "" : `, ${c.apart}`}`, ...c.parameters.map(parameterText)]);
      tr.firstChild.insertAdjacentHTML(
        "afterbegin",
        `<svg class="key" width="12" height="12" aria-hidden="true"><circle class="root c${caseColour(c.case)}" cx="6" cy="6" r="4"/></svg>`,
      );
      return tr;
    }),
  );
}

/** The axes with the typed limits, and why one was refused. */
function limited() {
  // T2902: with room for the compared run's roots.
  const from = (message.moved?.moves ?? []).map((m) => ({ re: m.from[0], im: m.from[1] }));
  const own = rootAxes([...cases, { roots: from }]);
  const errors = [];
  const typed = Object.fromEntries(
    Object.entries(boxes).map(([name, box]) => {
      const { axis, error } = typedAxis(own[name], limits[name]);
      box.value = limits[name];
      box.classList.toggle("bad", error !== null);
      box.title =
        error ??
        `auto (${own[name].min} ${own[name].max} ${own[name].step}), or a minimum, a maximum and a step; a box dragged over the plot sets them`;
      errors.push(...(error === null ? [] : [error]));
      return [name, axis];
    }),
  );
  return { typed, errors };
}

function draw() {
  showTip(plot, null, null);
  cases = message === null ? [] : rootCases(message.result, message.apart);
  const ready = cases.some((c) => c.roots.length > 0);
  heading.textContent = message === null ? "VOLAR: Show Root Locus draws a file's roots here." : headingText();
  drawParameters();
  element("toolbar").hidden = message === null;
  if (overlay === null) {
    buttons.get("options/overlay").removeAttribute("aria-pressed");
  } else {
    buttons.get("options/overlay").setAttribute("aria-pressed", "true");
  }
  buttons.get("options/svg").hidden = !ready;
  buttons.get("options/animate").hidden = !ready || selected === null;
  element("limits").hidden = !ready;
  points = [];
  area = null;
  let errors = [];
  let outside = 0;
  if (ready) {
    const l = limited();
    [axes, errors] = [l.typed, l.errors];
    size = roomFor(plot);
    const drawn = rootsSvg(cases, size, axes, { overlay: overlay?.roots, selected, moved: message.moved });
    plot.innerHTML = drawn.svg;
    ({ points, outside, area } = drawn);
  } else {
    plot.replaceChildren();
  }
  note.textContent = [
    message?.error ?? "",
    message !== null && !ready && !message.error ? "No run case of this file has eigenvalues." : "",
    message?.stale === true ? "The file has unsaved changes: the roots are the saved file's." : "",
    overlay === null
      ? ""
      : `Over the plot (+): ${overlay.name}${outside === 0 ? "" : `, ${outside} of its roots outside the axes`}`,
    overlayError,
  ]
    .filter((s) => s !== "")
    .join("\n");
  note.hidden = note.textContent === "";
  notes.show(ready ? message.uri : null);
  keep();
  vscode.postMessage({
    type: "drawn",
    uri: message?.uri,
    cases: cases.map((c) => c.case),
    roots: points.length,
    crosses: plot.querySelectorAll(".over").length,
    selected: plot.querySelectorAll(".selected").length,
    moved: plot.querySelectorAll("path.moved").length,
    title: heading.textContent,
    parameters: [...element("parameters").rows].map((r) => [...r.cells].map((c) => c.textContent.trim())),
    note: note.textContent,
    limits,
    errors,
    notes: plot.querySelectorAll(".note").length,
    place: placeOf(plot),
  });
}

/** Shows the mode at point `k` beside it, or hides the box (k < 0). */
function show(k) {
  const p = points[k];
  const c = cases[p?.case];
  return showTip(plot, p, p === undefined ? null : rootLines(c.case, c.roots[p.root], c.apart), p && [p]);
}

const pick = (k) => {
  const p = points[k];
  if (p !== undefined) {
    selected = { case: p.case, root: p.root };
    const c = cases[p.case];
    draw();
    vscode.postMessage({ type: "pick", case: c.case, mode: c.roots[p.root].mode });
  }
};
follow(plot, (x, y) => nearest(points, x, y), show, pick);
const zoom = new Zoom(
  plot,
  () => area,
  (l) => {
    limits = { x: l?.x ?? "auto", y: l?.y ?? "auto" };
    draw();
  },
);

window.addEventListener("message", ({ data: m }) => {
  if (m.type === "plot") {
    // Another file's axes and roots are its own.
    if (message !== null && message.uri !== m.uri) {
      limits = { x: "auto", y: "auto" };
      overlay = null;
    }
    [message, selected, overlayError] = [m, null, ""];
    draw();
  } else if (m.type === "compare") {
    // T2902: another comparison, or none.
    if (message !== null && message.uri === m.uri) {
      message = { ...message, moved: m.moved };
      draw();
    }
  } else if (m.type === "overlay") {
    overlay = m.error === null ? { name: m.name, roots: m.roots } : null;
    overlayError = m.error === null ? "" : `${m.name}: ${m.error}`;
    draw();
  } else if (m.type === "note") {
    // For tests: the mouse and the keys on the notes.
    notes.act(m);
    vscode.postMessage({ type: "acted", keys: document.hasFocus() });
  } else if (m.type === "zoom") {
    // For tests: the mouse on the plot.
    zoom.act(m);
    vscode.postMessage({ type: "acted", keys: document.hasFocus() });
  } else if (m.type === "press") {
    buttons.get(m.button)?.click();
  } else if (m.type === "limits") {
    boxes[m.box].value = m.text;
    boxes[m.box].dispatchEvent(new Event("change"));
  } else if (m.type === "hover") {
    // For tests: the mouse on a run case's root (from 0), with a click when asked.
    const k = points.findIndex((p) => cases[p.case].case === m.case && p.root === m.root);
    vscode.postMessage({ type: "hovered", lines: show(k) });
    if (m.click === true) {
      pick(k);
    }
  }
});
window.addEventListener("resize", draw);
draw();
vscode.postMessage({ type: "ready" });
