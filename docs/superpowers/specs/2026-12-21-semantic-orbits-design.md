# Semantic orbit tracking and the runtime map

## Purpose

Give the runtime workbench a KSP-like 3D map for inspecting actual trajectories and, when the current motion supports it, a semantically classified orbital representation with live orbital controls. The map must explain which representation is active and why. It must not call every curved path an orbit or hide a model change.

## Agreed direction

- The always-available representation is the trajectory produced by the gravity POC's ordinary softened N-body simulation.
- Orbital classification is inferred from live masses, positions, velocities, and gravitational influence. It is not granted by a display label or by manually assigning orbital parameters.
- When a well-defined, sufficiently isolated two-body relation is recognized, the POC may prepare and enter an exact Kepler two-body representation. Its relative state is propagated from orbital elements and converted back to the two Phenomena's positions and velocities around their barycenter. Gravity fields are evaluated from the active physical state and model.
- Adding a third or later body invalidates the isolated pair model at that state-edit boundary, so the POC immediately selects the ordinary N-body model. Its next update advances the full body collection. It does not suppress third-body gravity or apply hidden steering forces.
- In orbital mode, editing orbital parameters is a live edit to the active representation. The changed elements immediately determine the pair's physical state; subsequent field observations use the resulting Phenomenon positions. This is not a one-shot launch target followed by uncontrolled drift.
- The user can choose whether the map presents trajectory or orbital views. A requested orbital view falls back to trajectory presentation when no usable orbital classification exists, with a visible explanation.

## Representation handoff

Representation changes keep the current representation authoritative and visible until a complete replacement is available. Adding a third body itself invalidates the pair representation, while the current positions and velocities are already a valid initial state for N-body; the model changes at that state boundary and the next N-body update can pause with an error if its calculation fails. No hybrid force interval is introduced.

Entry requires three consecutive valid elliptic two-body updates. Exit is categorical in this slice: adding any third body ends the exact two-body representation immediately at the edit boundary. Re-entry is impossible while three or more bodies exist, so the representation cannot flip-flop at a perturbation threshold. The transition preserves the current positions and velocities as the N-body initial state; the acceleration law changes from unsoftened pair gravity to softened N-body gravity at that boundary, and the active model is shown explicitly.

The POC snapshot exposes the active model and measured differential perturbation ratio. Candidate failure leaves the prior state authoritative and prevents the simulation tick from advancing.

## Orbital meaning and limitations

The initial supported orbital representation is an isolated two-body Kepler relation, not a general claim that arbitrary N-body paths are conics. The classifier uses stable Phenomenon IDs, relative position and velocity, total pair mass, and differential influence from all other bodies. It must handle equal-mass binaries in barycentric coordinates as well as a dominant primary and lighter orbiting body. A configured perturbation tolerance defines when external influence is small enough to use the reduced pair model; status reports the measured influence rather than implying the full N-body solution is exact.

The existing solver uses softened Newtonian gravity. Exact Kepler propagation does not. Therefore the active representation must include the gravity law used to compute acceleration fields: unsoftened inverse-square for the prepared exact two-body mode, and the existing softened N-body law for trajectory mode. Samples at singular point-mass locations return explicit sample errors. A transition preserves position and velocity but changes the subsequent force model; this is visible in the model/status panel and recorded in trajectory segment provenance.

Classification is derived from quantitative state and reevaluated after each step or accepted state edit. It is not a permanent fact that overrides masses or motion. While the pair-mode representation is active, its orbital elements are the compact evolving state that produces the pair's physical positions and velocities; editing the elements is a canonical intervention on current state. In trajectory mode, raw mass positions and velocities remain active. Failed or invalid candidates cannot leave stale pair IDs, elements, or derived field values behind.

Pair discovery must be deterministic and explain ambiguity. An equal-mass isolated pair is classified as a binary relation around its barycenter. In larger scenes, a relation is selected only when one pair clearly dominates under the documented influence measure; ties, zero reference acceleration, zero gravitational constant, radial-degenerate motion, or unsupported conics stay in trajectory mode with a reason. Mass/identity/gravity-setting edits are validated atomically and either prepare a valid new representation or leave the active state unchanged.

For the first implementation, automatic classification is limited to exactly two live masses. A third or later mass enters the ordinary trajectory representation; choosing among multiple plausible pairs is deferred until the POC can define and test a defensible dominance rule. At each tick boundary, entry candidates are derived from the latest authoritative state, not a stale earlier copy. The tick dispatcher advances exactly one model before field observations or history capture. A model handoff starts a new provenance segment at the shared boundary state.

Only finite, non-degenerate elements are exposed as editable controls. Circular/equatorial angular elements that have no unique meaning are shown as undefined/conventional, never as fabricated measured values. Escape/parabolic cases may be displayed as trajectory classifications, but live controls are enabled only for conics the implementation can propagate robustly. Invalid edits leave the active state unchanged.

## Map and data ownership

- The POC owns orbital classification, relation identity, Kepler conversion/propagation, influence tests, transition state, typed orbital semantic state, and bounded time-stamped trajectory capture at simulation-step boundaries.
- Core remains free of gravity and orbital mechanics. It may add only backend-neutral snapshot/command data proven necessary for a Core-only workbench to display trajectory segments, semantic observations, and submit live edits.
- The runtime workbench owns the egui tool, camera, selected map layers, selection, trajectory history presentation, and user controls. It renders snapshot data and sends Core commands; it does not calculate orbital mechanics or create physical history from repaint timing.
- Recent actual trajectory history and future predicted paths remain distinct lines. Future predictions use a prepared copy of the active simulation representation and are labeled as predictions. Stored world points remain independent of camera transforms.
- A bounded history buffer sampled on simulation updates survives a representation handoff without connecting unrelated points. Each segment records its model/regime; reset or a discontinuous user edit starts a new segment. The POC owns capture; the Core snapshot carries the owned samples to the UI.

## First useful viewport

One configurable 3D viewport shows both masses, their barycenter, coordinate axes, and current simulation time. It can show actual recent paths, a short predicted path, or one-period classified orbital geometry, with different line styles and a small legend. Selecting a body highlights its trajectory; the map shows pair-relative position and velocity while a binary classification is active. The Semantic State page exposes orbital elements, perturbation ratio, active model, and the explanation for the current classification. Live orbital controls appear only while a valid orbital representation is active. The workbench remains a single egui/eframe tool; no full 3D game renderer is introduced in this slice.

The default two-mass POC scene becomes an equal-mass circular binary at positions `[-1, 0, 0]` and `[1, 0, 0]`, with opposite tangential velocities of magnitude `0.5` for `G = 1`. This gives the map an immediately recognizable orbit and zero center-of-mass drift in the exact pair model. The former zero-velocity radial fall remains a required classifier/fallback test, so the change does not erase that behavior from the experiment.

Reset restores the original authored scene and gravity settings. Accepted runtime field or orbital edits change the current state only; they do not silently rewrite the authored reset definition. Every accepted discontinuous edit starts a new trajectory segment.

## Validation expectations

- Recognize an isolated circular/eccentric pair, including equal-mass barycentric motion; reject invalid, radial-degenerate, and unsupported states with an explanation.
- Show that a third-body addition changes the active model at the edit boundary, records differential influence, and remains in trajectory mode while three or more bodies exist; the next update matches one complete N-body step.
- Show that an invalid N-body step does not advance simulation time and leaves its current positions and velocities intact.
- Verify orbital-element-to-state and state-to-element round trips, analytic propagation, center-of-mass behavior, and field samples under each active gravity law.
- Verify live parameter edits update both Phenomenon state and subsequent field observations; failed edits preserve the whole prior state.
- Verify the workbench renders actual history, future prediction, and orbital geometry as distinct world-space data, and camera motion does not mutate any trajectory or semantic state.
- Verify reset restores the authored POC state and starts a new trajectory segment.

## Open implementation choices

- Numerical element conventions and singularity policy for near-circular, near-equatorial, parabolic, and hyperbolic states.
- How and when pair selection may be generalized beyond exactly two Phenomena.
- The minimal Core representation for typed orbital semantic observations, trajectory segments, live parameter edits, and explanatory status while retaining a Core-only workbench dependency.
- The 3D egui implementation and focused usability evaluation. Current eframe is 0.38.1; the reviewed egui_plot3d release is on egui 0.36.2, so compatibility must be established before adoption.
