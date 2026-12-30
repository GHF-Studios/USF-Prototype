# One POC Universe Implementation Plan

> **Historical execution plan:** The one-Universe migration described here is implemented in the current source and recorded in the later Living Research Map entry. Its unchecked boxes were not kept as a live queue. Do not resume this plan; current remaining requirements are in `docs/usf-todo.md`.

> **Original execution note:** This instruction applied before the migration was completed; the status note above takes precedence.

**Goal:** Make every POC scenario, including cube geometry, instantiate and run through one `PocUniverseDefinition`, one `PocUniverseState`, and one Bevy `App`.

**Architecture:** Separate shared scale-domain topology from typed domain-content buckets. Gravity and geometry content independently declare the scales they occupy; the shared host conditionally installs, observes, and mutates those buckets while preserving their distinct relation semantics and accepted-state rules.

**Tech Stack:** Rust, `usf-core`, `usf-ecs`, `usf-app`, POC content modules, existing runtime workbench contracts.

**Spec:** `docs/usf-todo.md` §4 and `docs/USF-Living-Research-Map.md` “POC transition input and composition ownership” plus “The first migration seam” notes.

## Global Constraints

- One POC and one authored Universe composition; cube variants are scenario configurations.
- Core remains ECS-independent; content and domain behavior remain in the POC.
- Do not create fabricated gravity settings, mass Fields, classifiers, or orbital Semantic State for geometry-only scales.
- Preserve preflight of a complete accepted transition before publishing any participant changes.
- Keep gravity aggregate/detail relations distinct from geometry `PartOf` and `AttachedTo` relations.
- Do not add tests unless a concrete invariant needs durable protection; this migration uses locked workspace compilation and focused manual review.
- Preserve the simulation tick cadence and the existing frustum-driven view-service boundary.

## Review Focus

- Geometry-only scenarios install and observe without gravity-shaped data.
- Gravity-only scenarios retain the same definitions, tick order, and published values.
- A scale may contain one domain bucket or multiple buckets without duplicate identity ownership.
- Removing a logical Phenomenon and evicting a view realization retain their distinct meanings.
- `ScaleSelection::All` combines only declared scale domains and does not create an “All” scale.

---

### Task 1: Separate scale topology from domain content

**Files:**
- Modify `crates/usf-poc/usf-content/universes/POC.universe.rs`
- Modify `crates/usf-poc/usf-content/universes/Cubes.universe.rs`
- Modify scenario constructors in `crates/usf-poc/usf-content/scenarios/*.scenario.rs`

**Interfaces:**
- Produce one shared scale-domain record containing `PocScale`, parent, and `ScaleSpacetime`.
- Produce typed gravity content keyed by `PocScale`; retain gravity settings, Fields, Phenomena, Classifiers, Semantic States, and gravity scale relations in that bucket.
- Produce typed geometry content keyed by `PocScale`; retain realizations, geometry relations, chart mappings, and generation configuration in that bucket.
- `PocUniverseDefinition::from_content` validates shared topology and only validates a domain bucket when authored.

- [ ] Move parent/spacetime metadata out of mandatory gravity scale records.
- [ ] Replace `CubeUniverseDefinition.scales` with shared POC scale-domain references; keep geometry relations and mappings typed and separate.
- [ ] Update scenario factories to construct one `PocContent` with homogeneous optional domain buckets.
- [ ] Compile the POC and workspace; verify geometry-only construction needs no gravity defaults.

### Task 2: Install and tick domain buckets through one host

**Files:**
- Modify `crates/usf-poc/src/ecs_integration/install.rs`
- Modify `crates/usf-poc/src/ecs_integration/schedule.rs`
- Modify `crates/usf-poc/src/runtime/poc_universe_state.rs`
- Migrate cube install/streaming helpers from `crates/usf-poc/src/runtime/cube_universe_state/`

**Interfaces:**
- Keep `PocUniverseState` as the sole runtime owner of one `App` and one definition.
- Install gravity transition resources only for gravity-authored scales.
- Install cube topology and streaming resources in that same App only when geometry content exists.
- Tick preparation receives only gravity transition scales; view servicing remains independent of Update cadence.

- [ ] Make POC installation prepare each present bucket before publishing into the shared World.
- [ ] Register the POC gravity schedule only for gravity scales; do not install dummy transition resources for geometry-only scales.
- [ ] Move cube host operations to `PocUniverseState`-owned helper modules and use the shared World.
- [ ] Ensure scenario reset reconstructs the one host from the selected unified definition.
- [ ] Compile the workspace and review accepted publication order.

### Task 3: Combine observations, commands, and identity ownership

**Files:**
- Modify `crates/usf-poc/src/runtime/observation.rs`
- Modify `crates/usf-poc/src/runtime/commands.rs`
- Modify `crates/usf-poc/src/runtime/poc_universe_state.rs`
- Migrate cube observation and command helpers from `crates/usf-poc/src/runtime/cube_universe_state/`
- Modify `crates/usf-poc/src/usf_content/universes/POC.universe.rs` inventory generation

**Interfaces:**
- One `RuntimeAccess` implementation returns combined `UniverseSnapshot` data for available domains.
- Reuse existing Core geometry, relationship, chart-mapping, Field, and Phenomenon command fields; add no command variants for basic migration.
- Allocate logical Phenomenon IDs across all authored POC content; keep realization identity separate.

- [ ] Merge gravity and geometry projections in the one snapshot path, including exact scale selection and All-mode floor behavior.
- [ ] Route supported commands to the matching typed participant in the shared World.
- [ ] Support BoxField sampling in the shared Field sampling path.
- [ ] Include only authored/present domain definitions in the inspection inventory.
- [ ] Compile the workspace and inspect the combined snapshot/command paths for any workbench-side authority.

### Task 4: Remove the second host and close the documentation loop

**Files:**
- Remove `crates/usf-poc/src/runtime/cube_universe_state.rs` and obsolete module exports once all behavior has moved.
- Modify `crates/usf-poc/src/runtime.rs`, `crates/usf-poc/src/lib.rs`
- Update `crates/usf-poc/INVARIANTS.md`, `docs/usf-todo.md`, and `docs/USF-Living-Research-Map.md`

- [ ] Remove `CubeUniverseState` and `CubeUniverseDefinition` as host/universe concepts; retain appropriately named geometry content and helper modules.
- [ ] Verify `PocScenario::runtime` always constructs and instantiates `PocUniverseDefinition`.
- [ ] Update invariants to describe one host, typed content buckets, and separate relation meanings.
- [ ] Run `cargo check --locked --workspace`, scoped formatting checks, and `git diff --check`; do not run or add tests.
- [ ] Review the final diff for extra registries, wrapper enums, fake defaults, or duplicate authorities before committing.
