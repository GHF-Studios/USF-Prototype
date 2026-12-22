# USF ECS entity spike

## Intent

Test one question from the tentative USF changeset against the existing gravity POC: does representing the current two-mass content as Bevy entities with separately typed identity, quantitative state, and authored relationships make the concepts and their integration clearer than the current resource-backed collection?

This is a comparative architecture spike, not a Core redesign or a new simulation feature. The existing runtime remains the behavior baseline. This example must be easy to remove if it teaches us nothing useful.

## Goals

- Represent each point-mass Phenomenon as a Bevy entity with stable `PhenomenonId` separate from Bevy `Entity` and from its physical state component.
- Represent the scalar mass Field as its own logical ECS entity and connect contributing Phenomenon entities through a typed Bevy relationship.
- Use the current storage-independent `FieldRead`, `MassField`, `GravityKernel`, and gravity stepping code where their contracts fit.
- Run one Bevy update and demonstrate both masses moving toward each other, with positions and velocities printed from the entity-backed state.
- Make the effect of ECS component bounds, typed queries, relationships, and system ordering visible in a short comparison note.
- Keep `usf-core` unchanged during the spike. The current Core dependency and API boundary must remain an honest baseline.

## Non-goals

- No production POC migration, workbench changes, Core dependency change, serialization layer, generic participant trait, or ECS registry.
- No attempt to model every requirement in the changeset in one example. Orbital classification, state-transition arbitration, semantic-state persistence, and multiscale representation are later consolidation work.
- No claim that a runnable ECS example alone proves ECS should or should not be foundational in Core.

## Chosen approach

Add one explicitly experimental example under the POC crate. Keep current production behavior as the comparison baseline. Use a typed relationship for Field contribution and keep stable logical identity independent of Bevy entity identity. Reuse existing POC algorithms instead of rewriting gravity during the experiment. After the example runs, review whether the ECS boundary clarifies or merely relocates dependencies, then choose the next architecture slice.

The other immediate paths were (1) make Bevy a mandatory Core dependency before seeing the POC entity model, which would prematurely constrain public contracts; and (2) keep discussing ECS abstractly without exercising the two-mass case, which would leave the current split untested. The example is a reversible middle step.

## Success criteria

1. The example builds and runs with Vapor Rust 1.97.0 and Bevy ECS 0.20.1.
2. Its two Phenomenon entities have stable IDs distinct from ECS handles and separate physical-state components.
3. The mass Field has its own entity, and sources are discoverable through authored typed relationships; at least one valid non-contributor demonstrates that this membership controls the update input.
4. Existing gravity algorithms can consume an ECS-derived source view without acquiring direct Bevy dependencies.
5. After one update, the distance between the two masses decreases and both positions and velocities are printed.
6. The comparison notes state what the spike does not establish, especially authority, semantic-state, and multi-hierarchy semantics.

## Open after the spike

- Whether Bevy types should occur in `usf-core` public contracts or remain in the POC/runtime substrate.
- Whether all three constituent domains should use distinct entity populations and how cross-domain identity/relationships work.
- How multiple overlapping mechanisms contribute without each becoming an independent state writer.
- Whether typed Rust systems plus runtime relationships are sufficient for content-authored composition, and which metadata or validation is truly needed.
- Whether Core should retain unconstrained Field values that cannot be Bevy Components.

## First implementation result

The runnable example is implemented at `crates/content/usf-poc/examples/ecs_entity_gravity.rs`. It keeps stable `PhenomenonId` and a local stable `FieldId` separate from Bevy `Entity`, links two contributing Phenomenon entities to one Mass Field entity, then bridges the ECS state through the existing `PointMass` snapshot into `step_masses`. A valid zero-mass third body is placed off the gravity symmetry axis and left unconnected; it would accelerate if admitted to the snapshot. One update moves both connected masses inward, leaves the third body's position and velocity unchanged, and yields finite state.

The first result supports the narrow premise that a typed ECS relationship can control source membership for this case. It does not show that the numerical Field/Kernel algorithm should operate on ECS data directly, and it does not demonstrate many-to-many contribution, overlapping Kernels, Semantic State, or authoritative transition transfer. The production POC and Core remain unchanged. The fuller comparison and limitations are recorded in `docs/USF-Consolidation-Discovery.md`.
