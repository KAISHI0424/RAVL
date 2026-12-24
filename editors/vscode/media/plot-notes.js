// T2887: notes typed on a plot, as AVL's "A nnotate": the Note button, then a
// click where the note goes and its text. A note keeps its place in the plot
// (a fraction of its width and height), moves with a drag, opens for another
// text with a double-click and goes with Delete.

import { notesSvg } from "./plot-frame.js";

const within = (v) => Math.min(1, Math.max(0, v));

export class Notes {
  /**
   * Notes on the plot in `plot` (an SVG in it), whose toolbar's `add` makes the button;
   * `all` holds the notes saved before by the plots' keys (see `show`), and
   * `changed(all)` is called with them after each change.
   */
  constructor(plot, add, all, changed) {
    this.plot = plot;
    this.all = typeof all === "object" && all !== null ? { ...all } : {};
    this.changed = changed;
    this.key = null;
    /** The place in `list` of the note a click selected, or -1. */
    this.selected = -1;
    /** The box a text is typed in, or null, and what closes it, keeping the text or not. */
    this.box = null;
    this.close = () => undefined;
    this.button = add(
      "options",
      "note",
      "Note",
      "Put a note on the plot: click where it goes and type it. Drag a note to move it, double-click to change it, Delete to take it off",
      // A press from the keyboard has no place on the plot: the middle.
      (e) => (e.detail === 0 ? this.type(-1, { x: 0.5, y: 0.5, text: "" }) : this.place(!this.placing)),
    );
    this.button.hidden = true;
    this.place(false);
    // Before the plot's own clicks, which pick its points.
    plot.addEventListener("click", (e) => this.click(e), true);
    plot.addEventListener("dblclick", (e) => this.open(e), true);
    plot.addEventListener("mousedown", (e) => this.drag(e), true);
    window.addEventListener("keydown", (e) => this.press(e), true);
    // A click anywhere else.
    window.addEventListener("click", () => this.selected >= 0 && this.select(-1));
  }

  /** The notes of the plot shown: `[{x, y, text}]`. */
  get list() {
    return (this.key !== null && Array.isArray(this.all[this.key]) ? this.all[this.key] : []).filter(
      (n) => Number.isFinite(n?.x) && Number.isFinite(n.y) && typeof n.text === "string",
    );
  }

  /** Draws the notes of plot `key` (null: no plot) over the picture now in the page. */
  show(key) {
    // A new drawing, as after a run: what is typed so far stays.
    this.close(true);
    if (key !== this.key) {
      this.key = key;
      this.selected = -1;
      this.place(false);
    }
    this.button.hidden = key === null;
    this.draw();
  }

  /** The plot's size in its own units, which a page may show smaller. */
  get size() {
    const { width, height } = this.plot.firstElementChild.viewBox.baseVal;
    return { width, height };
  }

  draw() {
    this.plot.querySelectorAll(".note").forEach((n) => n.remove());
    if (this.plot.firstElementChild === null) {
      return;
    }
    this.plot.firstElementChild.insertAdjacentHTML("beforeend", notesSvg(this.list, this.size));
    this.select(this.selected);
  }

  /** Puts `list` in the place of the plot's notes, `selected` the one selected. */
  set(list, selected) {
    const others = Object.entries(this.all).filter(([key]) => key !== this.key);
    this.all = Object.fromEntries([...others, ...(list.length === 0 ? [] : [[this.key, list]])]);
    this.selected = selected;
    this.draw();
    this.changed(this.all);
  }

  /** Selects note `k` (-1: none); its text stays the same element, for the second click of a double-click. */
  select(k) {
    this.selected = k;
    this.plot.querySelectorAll(".note").forEach((n, i) => n.classList.toggle("picked", i === k));
  }

  /** Whether the next click on the plot puts a note there. */
  place(on) {
    this.placing = on;
    this.button.setAttribute("aria-pressed", String(on));
    this.plot.classList.toggle("placing", on);
  }

  /** Where the mouse is on the plot, as a note's place. */
  at(e) {
    const box = this.plot.firstElementChild.getBoundingClientRect();
    return { x: within((e.clientX - box.left) / box.width), y: within((e.clientY - box.top) / box.height) };
  }

  /** The note under the mouse, or -1. */
  under(e) {
    return [...this.plot.querySelectorAll(".note")].indexOf(e.target);
  }

  click(e) {
    const k = this.under(e);
    if (this.placing) {
      this.place(false);
      this.type(-1, { ...this.at(e), text: "" });
    } else if (k >= 0) {
      this.select(k);
    } else {
      return; // the plot's own click
    }
    e.stopImmediatePropagation();
  }

  open(e) {
    const k = this.under(e);
    if (k >= 0) {
      e.stopImmediatePropagation();
      this.type(k, this.list[k]);
    }
  }

  drag(e) {
    const k = this.under(e);
    if (k < 0 || e.button !== 0 || this.placing) {
      return;
    }
    e.preventDefault();
    // Which keeps the keys in the editor too: Delete would edit the file there.
    window.focus();
    const [from, note] = [this.at(e), this.list[k]];
    let moved = null;
    this.plot.classList.add("dragging");
    const move = (m) => {
      const to = this.at(m);
      moved = { ...note, x: within(note.x + to.x - from.x), y: within(note.y + to.y - from.y) };
      const drawn = this.plot.querySelectorAll(".note")[k];
      drawn.setAttribute("x", moved.x * this.size.width);
      drawn.setAttribute("y", moved.y * this.size.height);
    };
    const end = () => {
      this.plot.classList.remove("dragging");
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", end);
      if (moved !== null) {
        this.set(this.list.with(k, moved), k);
      }
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", end);
  }

  /** Opens the box for the text of note `k` (-1: a new one) at `note`'s place; Enter keeps it, Escape doesn't. */
  type(k, note) {
    this.close(true);
    const box = document.createElement("input");
    this.box = box;
    box.className = "note-text";
    box.setAttribute("aria-label", "Note");
    box.value = note.text;
    const svg = this.plot.firstElementChild.getBoundingClientRect();
    box.style.left = `${window.scrollX + svg.left + note.x * svg.width}px`;
    box.style.top = `${window.scrollY + svg.top + note.y * svg.height - 14}px`;
    this.close = (keep) => {
      if (this.box !== box) {
        return;
      }
      this.box = null;
      box.remove();
      const text = box.value.trim();
      const list = this.list;
      if (!keep || (k < 0 && text === "")) {
        return;
      }
      if (k < 0) {
        this.set([...list, { ...note, text }], list.length);
      } else if (text === "") {
        this.set(list.toSpliced(k, 1), -1);
      } else {
        this.set(list.with(k, { ...note, text }), k);
      }
    };
    box.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === "Escape") {
        this.close(e.key === "Enter");
      }
      e.stopPropagation();
    });
    box.addEventListener("blur", () => this.box === box && this.close(true));
    document.body.append(box);
    box.focus();
  }

  press(e) {
    if (e.target.closest?.("input, textarea, select")) {
      return;
    }
    if (e.key === "Escape" && (this.placing || this.selected >= 0)) {
      this.place(false);
      this.select(-1);
    } else if ((e.key === "Delete" || e.key === "Backspace") && this.selected >= 0) {
      this.set(this.list.toSpliced(this.selected, 1), -1);
    } else {
      return;
    }
    e.stopImmediatePropagation();
  }

  /**
   * For tests: `m.action` as the mouse and the keys do it: "put" `m.text` at
   * (`m.x`, `m.y`), "move" note `m.note` there, "change" its text, "click"
   * it, or "key" `m.key`.
   */
  act(m) {
    // A small panel can hold the plot below what it shows, where no mouse gets.
    this.plot.firstElementChild.scrollIntoView({ block: "nearest", inline: "nearest" });
    const box = this.plot.firstElementChild.getBoundingClientRect();
    const mouse = (type, [clientX, clientY]) =>
      (document.elementFromPoint(clientX, clientY) ?? this.plot).dispatchEvent(
        new MouseEvent(type, { bubbles: true, cancelable: true, detail: 1, clientX, clientY }),
      );
    const enter = (text) => {
      const typed = this.box;
      typed.value = text;
      typed.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    };
    // The mouse over the note's first letter, which draws what a hover does.
    const own = this.plot.querySelectorAll(".note")[m.note]?.getBoundingClientRect();
    const on = own && [own.left + 4, (own.top + own.bottom) / 2];
    if (on !== undefined) {
      mouse("mousemove", on);
    }
    if (m.action === "put") {
      this.button.dispatchEvent(new MouseEvent("click", { detail: 1 }));
      mouse("click", [box.left + m.x * box.width, box.top + m.y * box.height]);
      enter(m.text);
    } else if (m.action === "move") {
      const { x, y } = this.list[m.note];
      const to = [on[0] + (m.x - x) * box.width, on[1] + (m.y - y) * box.height];
      mouse("mousedown", on);
      mouse("mousemove", to);
      mouse("mouseup", to);
    } else if (m.action === "change") {
      mouse("dblclick", on);
      enter(m.text);
    } else if (m.action === "click") {
      mouse("mousedown", on);
      mouse("mouseup", on);
      mouse("click", on);
    } else {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: m.key, bubbles: true }));
    }
  }
}
