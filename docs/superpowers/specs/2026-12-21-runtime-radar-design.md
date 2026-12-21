# Runtime Radar Design

## Intent

Replace the missing 2D radar with one interactive, configurable viewport that can show orthographic 2D projections or a perspective 3D view. The current two-mass POC is the content being inspected; this remains a workbench view, not a game renderer. The POC owns gravity computation, field validation, and Phenomenon identity; the workbench owns projection, camera, gizmo, layout, and input.

## Goals

- Offer XY, XZ, and YZ orthographic projections plus a perspective 3D view in the single viewport.
- Let the user choose what the viewport renders: point masses, computed gravity vectors, computed gravity magnitude, mass velocity vectors, or useful combinations of those layers.
- Draw the computed field using samples from the POC's existing 3D gravitational interaction field; magnitude coloring and arrow length are presentation of those returned values, not a second gravity implementation.
- Give 2D views pan/zoom and give the 3D view orbit, pan, and zoom controls.
- Support selection and a translation gizmo; apply one validated state edit when a drag ends.
- Keep numerical inspection/editing useful, make Phenomenon IDs read-only, and surface rejected edits.
- Keep view/camera state local to the workbench so additional independently configured panes can be added later.
- Keep the runtime and comptime Definition/State split intact.

## Non-goals

- A full game renderer, persistent spatial grid, universal field visualization protocol, or four-pane workspace in this iteration.
- Moving gravity or POC-specific edit policy into USF Core or the workbench shell.
- Changing the gravity law or treating the radar's x/y projection as a general USF coordinate model.

## Approaches

- **Stay with a 2D radar:** rejected as the final direction because it hides the POC's 3D state and makes future 3D editing an architectural change.
- **Add a full 3D engine renderer or install a transform-gizmo dependency:** rejected for this slice. The scene needs point markers, axes, and projected field samples; a 3D engine/rendering stack is disproportionate, and the available gizmo crates target older egui versions than this app.
- **One configurable editor viewport with POC samples and workbench drawing:** selected. Start with one large viewport and a selector for XY/XZ/YZ/Perspective. Keep projection/camera state per viewport so a future four-view layout is additive. The observation context supplies requested probe locations; the POC returns computed vector samples through Core snapshot types. The workbench draws those samples, selects bodies, and sends validated state edits after gizmo drags.

## Interaction and ownership

The Universe page is the configurable viewport. A view selector offers XY, XZ, YZ, and Perspective; independent layer toggles control point masses, gravity vectors, gravity magnitude, and mass velocity vectors. The inspector shows the active scale, relevant slice/center, view range, selected Phenomenon identity, mass/position/velocity, and the exact gravity sample at the view center. Clicking a mass selects it. A translation gizmo exposes the two visible axes in orthographic views and the three projected axes in perspective. 2D empty-canvas dragging pans; the perspective view supports orbit, pan, and zoom with separate mouse gestures. The selected body is not dragged while the simulation is running; interaction pauses the run, then applies the completed edit.

The workbench generates a bounded list of 3D probe locations and sends it as generic observation input. Core carries probe identity/location but no camera or projection types; the POC evaluates each requested location with `GravitationalField`. Orthographic modes request a grid on the selected world plane. Perspective mode requests a fixed world-axis-aligned 5×5×5 volume, forming a volumetric 3D vector field independent of camera position, orientation, or viewport aspect. Its fixed world-space XYZ wire grid uses the same coordinate levels. The Core sample result distinguishes a value from a per-sample error so singular/overflowing samples can be shown as gaps and explained in the inspector. The UI projects successful sample positions and world-space vector glyph endpoints to screen coordinates; changing the camera changes this projection but not the underlying probe positions or computed vectors. Gravity magnitude uses a monotone color ramp keyed to sample magnitude, with a legend showing its current range. POC validation remains authoritative for field edits and protects permanent Mass A/B identities. Camera projections are diagnostic/presentation transforms, not canonical USF coordinates.

## Iterations

1. Restore the configurable 2D/3D viewport with render-layer controls, projection controls, sampled vectors and magnitude, and a clearer point-mass inspector; correct documentation that currently describes missing behavior.
2. Add picking, selection, translation gizmos, camera gestures, safe commit-on-release, and visible mutation errors. Keep the final delivery incomplete until these interactions are implemented and verified.
3. Keep view state isolated per pane so a future four-view layout can show independently selected view types without changing POC or Core state ownership.

## Builder calls

- Reuse egui Painter and existing Core snapshot/command types; add only a generic probe request and a typed per-sample result to Core so multiple sample positions can be requested and their responses correlated without camera concepts.
- Keep the probe-grid density fixed and modest for this two-mass prototype.
- Preserve existing add/remove mutation support and improve its affordance only where it directly fits the inspector.
- Build the translation gizmo in the workbench against the active viewport projection rather than adding an incompatible gizmo dependency or putting gizmo types in Core.
