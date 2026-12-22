# Semantic orbit map implementation plan

> **For agentic workers:** Follow the current-session implementation workflow task by task. All work stays on `main`; do not create a branch or worktree. The user explicitly requested main-branch commits.

**Goal:** Add automatic pair-orbit recognition, live orbital-state editing, immediate validated model handoffs, and an egui 3D trajectory/orbit map while preserving the Core/POC/workbench boundary.

**Architecture:** Core adds only a generic time-stamped trajectory snapshot. The gravity POC owns pair discovery, Kepler math, derived classification, model handoffs, live edit validation, history capture and predictions. The runtime workbench consumes Core snapshots and commands, renders trajectory/orbit layers and exposes controls only when the POC reports an active usable orbital representation.

**Tech Stack:** Rust, existing Bevy-backed POC, `usf-core` Core DTOs, `eframe`/egui 0.38.1 Painter. Do not add a renderer or a plotting dependency in this pass.

**Spec:** `docs/superpowers/specs/2026-12-21-semantic-orbits-design.md`

## Global Constraints

- All work stays on `main`; preserve the unrelated untracked `Cargo.lock`.
- Core remains free of gravity and orbital mechanics.
- The always-available representation is the POC's softened N-body trajectory.
- Exact two-body mode uses unsoftened inverse-square dynamics; trajectory mode uses the existing softened N-body law.
- Classification is derived from quantitative state; orbital-element edits are canonical interventions while orbital mode is active.
- Keep the active representation authoritative and visible while its replacement is prepared off-screen; expose no visible `preparing` regime.
- If background preparation cannot keep up, throttle or pause rather than show unfinished data.
- Entry requires three consecutive valid elliptic ticks. Adding any third body ends pair mode at the edit boundary; the next update advances the full N-body state and cannot re-enter pair mode while three or more bodies exist.
- POC captures bounded timestamped history at simulation-step boundaries; repaint timing must not create physical history.
- Preserve a Core-only runtime-workbench dependency; keep orbit interpretation and calculation in the POC.
- Keep actual history, future prediction, and orbital geometry visibly distinct.

## Review Focus

- Degenerate orbital elements (radial, circular, equatorial, near-parabolic) produce documented conventions or trajectory fallback, never NaN or fabricated angles.
- Zero/near-zero gravity and perturbation denominators produce trajectory fallback with a reason.
- Third-body handoff is tested against one exact N-body step; invalid steps do not advance simulation state.
- Edits to body identity, pair membership, mass, or gravity settings cannot leave stale orbit state or partially update masses/fields.
- Reset, user edits, and model handoffs preserve path provenance and do not connect discontinuous history segments.

---

### Task 1: Add generic trajectory observation DTOs to Core

**Files:**
- Modify: `crates/usf-core/src/runtime.rs`

**Interfaces:**
- Add `TrajectoryPoint { simulation_time: f64, position: Vec<f64> }`.
- Add `TrajectorySnapshot { phenomenon_id: PhenomenonId, segment_id: u64, model: String, kind: TrajectoryKind, points: Vec<TrajectoryPoint> }`, where generic `TrajectoryKind` distinguishes `History`, `Prediction`, and `Geometry`.
- Add `trajectories: Vec<TrajectorySnapshot>` to `UniverseSnapshot`.
- Core DTOs carry no camera, orbit, gravity, or canonical coordinate-dimension meaning.

- [ ] **Step 1: Write a failing test** that constructs history and prediction trajectory segments and checks identity, segment, model, timestamps, points, and kind survive owned snapshots.
- [ ] **Step 2: Run the focused Core test** and verify it fails because the DTO/field is missing.
- [ ] **Step 3: Implement the three DTO fields and add empty `trajectories` to every POC `UniverseSnapshot` initializer.**
- [ ] **Step 4: Run `cargo test -p usf --locked -j1` and verify all Core tests pass.**
- [ ] **Step 5: Commit the Core transport change.**

### Task 2: Implement stable elliptic two-body mechanics

**Files:**
- Create: `crates/content/usf-poc/src/orbit.rs`
- Modify: `crates/content/usf-poc/src/lib.rs`
- Test: `crates/content/usf-poc/src/orbit.rs`

**Interfaces:**
- `OrbitPair { first: PhenomenonId, second: PhenomenonId }` has stable canonical ordering by ID.
- `OrbitalElements { semi_major_axis, eccentricity, inclination, longitude_ascending_node, argument_periapsis, mean_anomaly }` stores finite elliptic elements with angles in radians and `0 <= eccentricity < 1`.
- `OrbitError` distinguishes invalid input, missing/duplicate pair members, radial degeneracy, unbound/unsupported conic, and numerical failure.
- `elements_from_state(pair, masses, gravitational_constant) -> Result<(OrbitalElements, Vec3, Vec3), OrbitError>` returns elements plus barycenter position and velocity.
- `pair_state_at(pair, masses, elements, barycenter, barycenter_velocity, gravitational_constant, elapsed_seconds) -> Result<[PointMass; 2], OrbitError>` converts the ellipse at a time to barycentric body states.
- Use a stable elliptic Kepler solve with bounded iterations and residual checks; no dependency is added.

- [ ] **Step 1: Write failing tests** for equal-mass circular binaries, eccentric ellipses, unequal-mass barycenter preservation, element/state round trips, finite propagation, and radial/unbound/invalid inputs.
- [ ] **Step 2: Run focused orbit tests** and verify they fail because the module and functions are missing.
- [ ] **Step 3: Implement the element conversion and elliptic propagation API.**
- [ ] **Step 4: Verify circular/equatorial angle conventions and near-parabolic rejection with focused tests.**
- [ ] **Step 5: Run `cargo test -p usf-poc orbit::tests --locked -j1` and verify all orbit tests pass.**
- [ ] **Step 6: Commit the orbital math module.**

### Task 3: Add POC semantic classification, handoffs, fields, and trajectory history

**Files:**
- Modify: `crates/content/usf-poc/src/gravity.rs`
- Modify: `crates/content/usf-poc/src/gravity_poc.rs`
- Modify: `crates/content/usf-poc/src/definition/gravity.rs`
- Modify: `crates/content/usf-poc/src/definition/tests.rs`
- Test: POC gravity/orbit unit tests

**Interfaces:**
- The default equal-mass pair starts at `[-1, 0, 0]` and `[1, 0, 0]` with opposite tangential speed `0.5` for `G=1`; retain the former zero-velocity radial state as a test fixture.
- POC semantic state stores the active pair IDs, elliptic elements, barycenter state, active representation, entry/exit evidence, and a reason when trajectory-only.
- Pair discovery is deterministic; ties and unsupported/degenerate states select trajectory mode.
- First-slice pair policy is bounded: exactly two live masses may enter orbit mode; three or more remain in N-body trajectory mode with an explicit reason.
- The active representation remains authoritative until a valid replacement exists. Adding a third body makes the current state the N-body initial state and switches the active model immediately; the next update performs one complete N-body step, with no hybrid force interval or UI-visible preparing state.
- Recompute the candidate from the latest authoritative state at the committing tick boundary. A single dispatcher advances exactly one model before field observation/history capture. Every handoff starts a new provenance segment at the shared boundary state.
- In active orbit mode, propagate the pair from elements and derive `PointMasses` before field observations. In trajectory mode, continue `step_masses` with the existing softened solver.
- A semantic edit arrives as a `SetFieldValue` command to POC field ID `orbital-semantics`, is fully validated before mutation, preserves pair barycenter, and updates subsequent gravity samples.
- Stable semantic record at address `0`: `active_model` text (`softened-n-body` or `kepler-two-body`), `classification` text (`trajectory` or `elliptic-binary`), `reason` text, `pair` sequence of Phenomenon references, `perturbation_ratio` scalar, and `elements` record containing the six `OrbitalElements` scalars. Only the six element scalars are accepted as an edit; status/pair fields are output-only. Malformed or unsupported edits are rejected atomically.
- Capture bounded history on each POC simulation update. Use `segment_id` changes for reset and discontinuous user edits. Return both actual history and bounded future predictions using `TrajectorySnapshot`.
- Rejected identity/mass/G/element edits leave point masses, semantic state, reset inputs, and history unchanged.

- [ ] **Step 1: Write failing tests** for automatic entry, next-tick third-body N-body handoff, invalid candidates, live element edits, atomic failed edits, field recomputation, history provenance, and reset.
- [ ] **Step 2: Run the focused POC tests** and verify the missing classification/transition behaviors fail.
- [ ] **Step 3: Implement the POC-owned typed semantic state and off-screen representation preparation.**
- [ ] **Step 4: Implement atomic orbital edits and route snapshots through existing Core field inspection plus trajectory DTOs.**
- [ ] **Step 5: Implement bounded per-update history and active-model future prediction.**
- [ ] **Step 6: Run `cargo test -p usf-poc --locked -j1` and verify tests pass.**
- [ ] **Step 7: Commit the POC behavior.**

### Task 4: Build the runtime 3D trajectory/orbit map

**Files:**
- Modify: `crates/apps/usf-runtime-workbench/src/viewport.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/viewport_ui.rs`
- Modify: `crates/apps/usf-runtime-workbench/src/runtime.rs`
- Test: viewport and UI unit tests

**Interfaces:**
- The viewport offers `Trajectory` and `Orbital` display modes plus independent actual-history and prediction layers.
- It consumes only `UniverseSnapshot`, `InspectableValue`, `TrajectorySnapshot`, `ObservationContext`, and `RuntimeCommand` from Core.
- An unavailable orbital view displays the actual trajectory and an explanation; orbit controls are enabled only for a valid active orbit record.
- Orbital control edits submit a validated `SetFieldValue` on `orbital-semantics`; the UI never computes orbital mechanics or mutates a trajectory sample.
- Existing 3D camera transforms affect only projection. History, predicted, and orbital paths are separate world-space lines with visible style/legend differences.

- [ ] **Step 1: Write failing tests** for extracting POC orbit semantic snapshots through generic records, projecting time-stamped paths, keeping actual/predicted/orbital layers distinct, camera-invariant source data, and suppressing controls on trajectory fallback.
- [ ] **Step 2: Run focused viewport tests** and verify the new presentation paths/controls are absent.
- [ ] **Step 3: Implement snapshot adapters and draw actual history, future prediction, orbital curve, barycenter, selected pair, and time/status cues.**
- [ ] **Step 4: Implement live element controls and trajectory fallback explanations using Core commands only.**
- [ ] **Step 5: Run `cargo test -p usf-runtime-workbench --locked -j1` and verify all tests pass.**
- [ ] **Step 6: Commit the runtime map.**

### Task 5: Reconcile architecture docs and verify the workspace

**Files:**
- Modify: `docs/USF-Living-Research-Map.md`
- Modify: `docs/USF-Pseudo-Architecture.md`
- Modify: `docs/USF-Workbench-Direction.md`
- Test: whole workspace

- [ ] **Step 1: Update the living map** with orbital classification and model handoff as POC evidence, keeping R09/Q21/Q23/Q24 open and clearly separating derived classification from canonical element edits.
- [ ] **Step 2: Update current architecture/workbench notes** with Core DTO scope, POC ownership, invisible handoff behavior, and the 3D map layers.
- [ ] **Step 3: Run `cargo test --workspace --locked -j1` and `git diff --check`.**
- [ ] **Step 4: Review the final diff and `git status --short`, confirming `Cargo.lock` remains untouched.**
- [ ] **Step 5: Commit the reconciled documentation and report the full test result.**

## Self-review

- All design sections map to Tasks 1–5: core transport, orbital mechanics, POC authority/transition/history/edit behavior, UI map/control behavior, and research/architecture documentation.
- Review Focus inputs appear in Tasks 2–3 tests; transition, history, camera invariance, and fallback presentation appear in Tasks 3–4.
- Trajectory DTO signatures are fixed in Task 1 and consumed unchanged by Tasks 3–4.
- The only deferred scope is no renderer/dependency addition; the plan uses the existing egui Painter and exposes future trajectories from a bounded copied simulation.
