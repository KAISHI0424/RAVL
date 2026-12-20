// The RAVL Model tree's nodes, built from a `ravl/model` answer (T506).
// Pure functions of the model, so they can be tested without a server.

import type { Model, RunCases, Variable } from "./model";

/** A tree node: what it shows and where it jumps to. */
export interface Node {
  readonly id: string;
  readonly label: string;
  readonly description?: string;
  readonly tooltip?: string;
  /** Codicon name for the icon. */
  readonly icon: string;
  /** Show the icon in the error colour. */
  readonly error?: boolean;
  /** 0-based line to reveal when clicked. */
  readonly line?: number;
  /** Run case (from 1) to run when clicked (T119). */
  readonly runCase?: number;
  readonly children: readonly Node[];
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

function variableNodes(kind: string, vars: readonly Variable[]): Node[] {
  return vars.map((v, i) => ({
    id: `${kind}/${i}`,
    label: v.name,
    description: plural(v.uses.length, "section", "sections"),
    icon: kind === "control" ? "symbol-event" : "symbol-constant",
    line: v.uses[0]?.line,
    children: v.uses.map((u, k) => ({
      id: `${kind}/${i}/${k}`,
      label: `${u.surface}, section ${u.section}`,
      icon: "symbol-property",
      line: u.line,
      children: [],
    })),
  }));
}

/** AVL's title of a run case without one. */
export const UNNAMED = "-unnamed-";

/**
 * The "Run cases" node (T119) for a `ravl/runCases` answer: one child per
 * case, which runs it when clicked; the reason on the node when there are
 * none.
 */
export function runCasesNode(rc: RunCases): Node {
  if (rc.error !== null) {
    return {
      id: "runcases",
      label: "Run cases",
      description: "error",
      tooltip: rc.error,
      icon: "error",
      error: true,
      children: [],
    };
  }
  const base = rc.run === null ? undefined : rc.run.split(/[\\/]/).pop();
  return {
    id: "runcases",
    label: `Run cases (${rc.cases.length})`,
    description: base ?? "AVL's default case",
    tooltip: rc.run ?? "No .run file beside the .avl file: AVL's one default case.",
    icon: "run-all",
    children: rc.cases.map((c) => ({
      id: `runcase/${c.number}`,
      label: c.title === UNNAMED || c.title === "" ? `Case ${c.number}` : `Case ${c.number}: ${c.title}`,
      description: c.trim.length === 0 ? "untrimmed" : `trims ${c.trim.join(", ")}`,
      tooltip: `Run case ${c.number}`,
      icon: c.trim.length === 0 ? "play" : "debug-alt",
      runCase: c.number,
      children: [],
    })),
  };
}

/** The top-level nodes for a model, with its run cases when given (T119). */
export function buildNodes(m: Model, runCases?: RunCases): Node[] {
  const config: Node = (() => {
    const base = { id: "config", icon: "settings-gear", line: m.title?.line, children: [] };
    if (m.status === "error" && m.error !== null) {
      return {
        ...base,
        label: m.title?.name ?? "Configuration",
        description: `error, line ${m.error.line + 1}`,
        tooltip: m.error.message,
        icon: "error",
        error: true,
        line: m.error.line,
      };
    }
    const h = m.header;
    const warn = m.warnings > 0 ? `, ${plural(m.warnings, "warning", "warnings")}` : "";
    return {
      ...base,
      label: m.title?.name ?? "Configuration",
      description: h === null ? undefined : `Mach ${h.mach}, Sref ${h.sref}${warn}`,
      tooltip:
        m.summary === null
          ? undefined
          : `${m.summary.surfaces} surfaces, ${m.summary.strips} strips, ${m.summary.vortices} vortices (images included)`,
      icon: m.warnings > 0 ? "warning" : "settings-gear",
    };
  })();
  const surfaces: Node = {
    id: "surfaces",
    label: `Surfaces (${m.surfaces.length})`,
    icon: "symbol-class",
    children: m.surfaces.map((s, i) => ({
      id: `surface/${i}`,
      label: s.name,
      description: s.detail ?? undefined,
      icon: "symbol-class",
      line: s.line,
      children: s.sections.map((sec) => ({
        id: `surface/${i}/section/${sec.index}`,
        label: `Section ${sec.index}`,
        description: sec.detail ?? undefined,
        icon: "symbol-property",
        line: sec.line,
        children: [
          ...sec.controls.map((c, k) => ({
            id: `surface/${i}/section/${sec.index}/control/${k}`,
            label: c.name,
            description: "control",
            icon: "symbol-event",
            line: c.line,
            children: [],
          })),
          ...sec.designs.map((d, k) => ({
            id: `surface/${i}/section/${sec.index}/design/${k}`,
            label: d.name,
            description: "design",
            icon: "symbol-constant",
            line: d.line,
            children: [],
          })),
        ],
      })),
    })),
  };
  const bodies: Node = {
    id: "bodies",
    label: `Bodies (${m.bodies.length})`,
    icon: "symbol-struct",
    children: m.bodies.map((b, i) => ({
      id: `body/${i}`,
      label: b.name,
      description: b.detail ?? undefined,
      icon: "symbol-struct",
      line: b.line,
      children: [],
    })),
  };
  const controls: Node = {
    id: "controls",
    label: `Controls (${m.controls.length})`,
    icon: "symbol-event",
    children: variableNodes("control", m.controls),
  };
  const designs: Node = {
    id: "designs",
    label: `Design variables (${m.designs.length})`,
    icon: "symbol-constant",
    children: variableNodes("design", m.designs),
  };
  const nodes = [config, surfaces, bodies, controls, designs];
  return runCases === undefined ? nodes : [...nodes, runCasesNode(runCases)];
}

/** The number on the view's badge: 1 for an error, else the warning count. */
export function badgeCount(m: Model): number {
  return m.status === "error" ? 1 : m.warnings;
}
