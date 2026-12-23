# GUI look and feel

> **Changed 2026-12-06:** Kaishi now wants a VS Code-like tool (tree view of the
> airplane, easy to explore and extend), built first as a VS Code extension
> (Phase 7a in `TASKS.md`, design plan: https://claude.ai/artifact/2zVZaKdha9JCV3MmJ29Gs2).
> The Siemens notes below are kept for a possible standalone app later.

Notes for Phase 7 (GUI), from Kaishi's answer to T050 on 2026-12-06.

Kaishi wants VOLAR's app to look like **Siemens CFD tools** (Simcenter FloEFD for
NX was the example). What that means for VOLAR:

- **Ribbon toolbar** at the top: tabs (File, Geometry, Analysis, Results, View)
  with grouped, labelled icon buttons (for example *Run*, *Trim*, *Modes*,
  *Export STL*), like the NX "Flow Analysis" tab.
- **Project tree** docked on the left: input data (geometry surfaces and bodies,
  mass, run cases, constraints) and results (forces, derivatives, eigenmodes,
  plots), with icons per item type. Selecting an item shows it in the viewport.
- **Large 3D viewport** filling the rest: shaded geometry with real airfoil
  thickness on a light grey gradient background, an orientation triad in the
  lower-left corner, and the document name on a tab above it.
- **Colour legend** bars on the right of the viewport for contour results
  (Cp, loading, downwash), with min/max labels and a rainbow scale by default.
- Engineering-tool feel: dense but tidy panels, small fonts, light theme first
  (dark theme as an option, see T131).
