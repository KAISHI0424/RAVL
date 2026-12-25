// T2910: zooming in a plot with the mouse, as AVL's "ZM zoom" with its
// cursor: a box dragged over the plot sets the axes' limits, a double-click
// sets them back to auto. The arithmetic is free of the DOM, for the unit tests.

/** A box narrower or lower than this many pixels is a click that slipped. */
const LEAST = 6;

/** Limits around `min` to `max` on whole steps of 1, 2 or 5 times a power of ten, 4 to 10 of them: "min max step", as the limits boxes take them. */
export function roundLimits(min, max) {
  const raw = (max - min) / 8;
  const power = 10 ** Math.floor(Math.log10(raw));
  const step = ([1, 2, 5].find((s) => s * power >= raw * (1 - 1e-9)) ?? 10) * power;
  // A limit a hair past a whole step is on it.
  const ends = [Math.floor(min / step + 1e-6), Math.ceil(max / step - 1e-6)].map((k) => k * step);
  return [...ends, step].map((v) => String(Number(v.toPrecision(12)) + 0)).join(" ");
}

/**
 * The limits of the box between the pixels `from` and `to` ([x, y]) of a
 * plot whose `area` is `{box: {left, right, top, bottom}, x: {min, max}, y:
 * {min, max}}`, the values at the box's edges: `{x, y}`, texts for the
 * limits boxes. The part outside the plot is cut off; null for a box too
 * small to be meant.
 */
export function boxLimits(area, from, to) {
  const { box, x, y } = area;
  const inside = (v, low, high) => Math.min(high, Math.max(low, v));
  const sorted = (k, low, high) => [from[k], to[k]].map((v) => inside(v, low, high)).sort((a, b) => a - b);
  const [left, right] = sorted(0, box.left, box.right);
  const [top, bottom] = sorted(1, box.top, box.bottom);
  if (right - left < LEAST || bottom - top < LEAST) {
    return null;
  }
  const across = (px) => x.min + ((px - box.left) / (box.right - box.left)) * (x.max - x.min);
  const up = (py) => y.min + ((box.bottom - py) / (box.bottom - box.top)) * (y.max - y.min);
  return { x: roundLimits(across(left), across(right)), y: roundLimits(up(bottom), up(top)) };
}

/** Lets the mouse zoom the plot in `plot`: `area()` is its area now (null: none), `apply` takes boxLimits' texts, or null for auto. */
export class Zoom {
  constructor(plot, area, apply) {
    this.plot = plot;
    this.area = area;
    plot.addEventListener("mousedown", (e) => {
      if (e.button === 0 && area() !== null && e.target.closest(".note, .placing, .dragging") === null) {
        this.drag(e, apply);
      }
    });
    // (A note's own double-click doesn't come here.)
    plot.addEventListener("dblclick", () => area() !== null && apply(null));
  }

  drag(down, apply) {
    down.preventDefault();
    // Which keeps the keys in the editor too, Escape among them.
    window.focus();
    const { plot } = this;
    const at = (e) => {
      const corner = plot.getBoundingClientRect();
      return [e.clientX - corner.left, e.clientY - corner.top];
    };
    const from = at(down);
    let limits = null;
    let rect = null;
    /** Whether it became a drag, and whether Escape gave it up. */
    let [dragged, off] = [false, false];
    const move = (e) => {
      if (off) {
        return;
      }
      const to = at(e);
      limits = boxLimits(this.area(), from, to);
      if (rect === null && Math.hypot(to[0] - from[0], to[1] - from[1]) >= LEAST) {
        rect = document.createElementNS("http://www.w3.org/2000/svg", "rect");
        rect.setAttribute("class", "zoom-box");
        plot.firstElementChild.append(rect);
        plot.classList.add("zooming");
        dragged = true;
      }
      if (rect !== null) {
        [Math.min(from[0], to[0]), Math.min(from[1], to[1])].forEach((v, k) => rect.setAttribute("xy"[k], v));
        ["width", "height"].forEach((name, k) => rect.setAttribute(name, Math.abs(to[k] - from[k])));
      }
    };
    const stop = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
      window.removeEventListener("keydown", key, true);
      rect?.remove();
      plot.classList.remove("zooming");
    };
    const up = () => {
      stop();
      if (!dragged) {
        return;
      }
      // The click that follows a drag picks nothing.
      const swallow = (e) => e.stopImmediatePropagation();
      window.addEventListener("click", swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", swallow, true));
      if (limits !== null && !off) {
        apply(limits);
      }
    };
    const key = (e) => {
      if (e.key === "Escape") {
        e.stopImmediatePropagation();
        off = true;
        rect?.remove();
        plot.classList.remove("zooming");
      }
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
    window.addEventListener("keydown", key, true);
  }

  /** For tests: the mouse drags a box between the parts `m.from` and `m.to` ([across, down], 0 to 1) of the plot's area (`m.escape`: gives it up), or without them double-clicks its middle. */
  act(m) {
    this.plot.firstElementChild.scrollIntoView({ block: "nearest", inline: "nearest" });
    const { box } = this.area();
    const corner = this.plot.getBoundingClientRect();
    const mouse = (type, [u, v]) => {
      const clientX = corner.left + box.left + u * (box.right - box.left);
      const clientY = corner.top + box.top + v * (box.bottom - box.top);
      (document.elementFromPoint(clientX, clientY) ?? this.plot).dispatchEvent(
        new MouseEvent(type, { bubbles: true, cancelable: true, detail: 1, clientX, clientY }),
      );
    };
    if (m.from === undefined) {
      mouse("dblclick", [0.5, 0.5]);
      return;
    }
    mouse("mousedown", m.from);
    mouse("mousemove", m.to);
    if (m.escape === true) {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    }
    mouse("mouseup", m.to);
    mouse("click", m.to);
  }
}
