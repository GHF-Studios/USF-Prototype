# USF ECS Entity Spike Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a small runnable entity-backed version of the existing two-mass gravity case to inform the still-open Core/ECS boundary.

**Architecture:** Add an experimental example to `usf-poc`, leaving the production POC and Core unchanged. Use Bevy entities for Phenomenon and Field identity, a typed relationship for mass contributions, and existing pure Rust POC field/kernel/step code for numerical behavior.

**Tech Stack:** Rust, Vapor Rust 1.97.0, Bevy `bevy_app`/`bevy_ecs` 0.20.1, existing USF POC gravity modules.

**Spec:** `docs/superpowers/specs/2026-12-22-usf-ecs-entity-spike.md`

## Global Constraints

- Preserve the current production POC and Core APIs during the spike.
- Keep Bevy ECS 0.20.1 and Vapor Rust 1.97.0.
- Do not add a generic participant/registry layer.
- Keep stable `PhenomenonId` distinct from Bevy `Entity`.
- Keep the example removable after the architecture decision.

## Review Focus

1. Stable identity remains valid independently of ECS entity allocation and is what the physical algorithm uses.
2. Field contributors are selected by an explicit relationship to a Field entity, with no second hand-maintained phenomenon roster.
3. Gravity stepping reads a consistent snapshot and commits one next state per Phenomenon.
4. The example demonstrates movement while keeping the Field/kernel algorithms backend-free.
5. Claims about authority, semantic state, and multi-scale hierarchy stay explicitly unresolved.

---

### Task 1: Add a runnable entity-backed gravity example

**Files:**
- Create: `crates/content/usf-poc/examples/ecs_entity_gravity.rs`

**Interfaces:**
- Consumes: `usf_poc::fields::mass::MassField`, `usf_poc::kernels::gravity::GravityKernel`, `usf_poc::gravity::{step_masses, GravitySettings, PointMass, Vec3}`, `usf_core::phenomenon::PhenomenonId`.
- Produces: an example executable `ecs_entity_gravity` that reports the pre/post one-step state for two entities.

- [ ] Define separate components for stable Phenomenon identity, physical mass/position/velocity, POC label, and scale membership.
- [ ] Define a typed relationship from a contributing Phenomenon entity to the scalar mass Field entity.
- [ ] Create two mass entities and the Field entity from the existing initial conditions.
- [ ] Add a Bevy system that obtains a consistent source snapshot through typed queries, calls existing field/kernel/step functions, then applies the resulting states by stable ID.
- [ ] Run the example and verify both masses move toward one another; print each body's position and velocity before and after the tick.

Run: `cargo +1.97.0 run --locked -p usf-poc --example ecs_entity_gravity`

Expected: successful exit, two distinct stable Phenomenon IDs, finite updated positions/velocities, and a smaller separation after one update.

### Task 2: Record comparison and boundary implications

**Files:**
- Modify: `docs/USF-Consolidation-Discovery.md`
- Modify: `docs/superpowers/specs/2026-12-22-usf-ecs-entity-spike.md`

- [ ] Record the source-to-entity mapping and what existing FieldRead/Kernel boundaries were reusable without modification.
- [ ] Record any extra snapshots, joins, bounds, or metadata the entity version requires.
- [ ] Compare against the current Resource-backed model by semantic responsibilities and integration enforcement, not by LOC alone.
- [ ] State the recommended next Core/POC direction while keeping unresolved changeset requirements visible.
- [ ] Run scoped formatting and `git diff --check`; do not run broad formatting.
- [ ] Commit this spike and comparison with a descriptive message.
