# USF Boundary and Authority Cleanse Design

## Intent

Address distributed architecture problems in ownership, boundaries, and state-transition authority. Treat the current POC and runtime workbench as a real system to clarify, not as a request to minimize LOC or add a general framework.

## Goals

- Trace one ordinary POC simulation tick from authored composition through Bevy execution and workbench observation.
- Give each part of that path one clear owner and make the transition's commit point explicit.
- Ensure the tick's Phenomenon state, Semantic State, derived Fields, and mechanism bookkeeping cannot disagree after a reported failure.
- Remove adjacent duplicate or misleading responsibilities when they are part of the same ownership problem.
- Keep authored simulation meaning in the POC, ECS and schedule ownership in the Bevy host, and presentation/projection in the workbench UI crate.
- Put only backend-neutral Universe definition and state-lifecycle contracts in Core; put runtime observation, sampling, and mutation exchange in the existing Bevy-host integration crate.
- Keep the runtime workbench app as the composition root and move its substantial eframe UI into a dedicated `usf-runtime-workbench-ui` library crate.
- Use the smallest concrete contracts supported by the traced path; do not make Core larger unless the existing Core contract is proven to prevent a required boundary.

## Non-goals

- Reduce the repository to a target line count.
- Design a universal authority, transaction, registry, or plugin framework for hypothetical domains.
- Expand the POC beyond its existing Scale 0 gravity and orbital behavior.
- Reintroduce a graph editor, automatic discovery, or generated authoring layer.
- Add tests. Preserve the user's high bar for tests and use code inspection, compiler feedback, and existing runnable behavior as appropriate.
- Rewrite the workbench UI unless a specific UI boundary is directly implicated in the traced transition.

## Approaches considered

1. **Broad host-authority redesign first.** Replace or substantially generalize the Bevy host registration model before tracing a concrete participant set. This could establish stronger global rules, but risks creating an abstract contract without evidence of the smallest useful shape.
2. **Trace one complete POC transition and derive the boundary from it — selected.** Follow a tick across Phenomena, Semantic State, Fields, POC mechanism state, the Bevy schedule, and the workbench adapter. Make that real transition coherent, then simplify adjacent ownership seams exposed by the trace. This gives the pass concrete acceptance criteria without declaring a universal USF protocol.
3. **Audit and document only.** Produce an ownership map and leave the current runtime behavior intact. This is insufficient because the current step path appears able to publish physical/semantic state before Field reconstruction succeeds.

## Current evidence and problem framing

`POC.universe.rs` installs typed participants and a scheduled POC step through `DefinitionContext`. The host stages Phenomenon, resource, and Semantic State values for that callback. The runtime workbench then rebuilds and publishes Mass and Gravity Fields after `Universe::update()`. If this later preparation fails, the scheduled Phenomenon/Semantic-State/resource changes have already been published although `UniverseState::step()` returns an error. This is a concrete ownership/authority seam between one logical transition and its Fields.

The host also exposes multiple registration helpers that can write the same typed Phenomenon domain or Field. The current API does not express a conflict policy or ordered composition contract for competing writers. The POC currently installs one writer, so this is not evidence that its present tick races; it is an under-specified host boundary that the traced pass must either narrow or define only as far as the existing use requires.

The content-authoring work in the current working tree is in scope and must be preserved. In particular, its design intends the POC Universe to be the semantic composition root. The implementation currently lists concept descriptors in `PocUniverseDefinition::inventory()` separately from executable installation in `install()`. The pass should check whether this is an actual duplicate source of truth for the traced path and consolidate it if it is, without introducing reflection or automatic registration.

## Design constraints

- The Core remains backend-neutral and small. Its `Kernel` and `Classifier` contracts describe evaluation/recognition, not authority to commit. A minimal `UniverseDefinition` / `UniverseState` lifecycle contract belongs here; it must not include inspection snapshots or UI commands.
- The POC owns gravity, orbital behavior, typed content, and its state-transition rules.
- The Bevy host owns `App`, `World`, schedules, and the backend-neutral runtime interaction contract used to observe, sample, and request changes from hosted content. It must not own POC physics or presentation layout.
- `usf-runtime-workbench-ui` owns eframe presentation and UI state, consuming host-owned runtime exchange values. It must not decide simulation transitions or derive authoritative Fields independently from already-published state.
- `usf-runtime-workbench` owns application composition: choosing the POC definition, creating state, and launching the UI. It is not a second runtime API crate.
- The POC may implement the host's runtime interaction contract, but must not depend on the UI crate.
- The package-boundary follow-up is specified in `docs/superpowers/specs/2026-12-25-runtime-contract-boundaries-design.md`; it clarifies where lifecycle and runtime exchange live without changing the accepted simulation-transition boundary.
- Failure behavior must be explicit. A rejected or failed transition must leave all participants covered by that transition at the previous accepted state.
- Do not silently assume `Clone` guarantees deep isolation; retain an explicit contract or remove staged-clone semantics where they create a false guarantee.
- No unrelated working-tree changes may be overwritten.

## Acceptance surface

After the pass, a reader should be able to answer from code:

1. Who constructs the candidate transition?
2. Which exact state participates in it?
3. Who validates it?
4. What single operation publishes it, and what remains unchanged on failure?
5. How does the workbench observe the accepted state without becoming a second simulation owner?
6. What happens if a second system attempts to write the same participant type?

Implementation choices for meeting these constraints remain open until the concrete trace is complete. Prefer direct POC-owned transaction code over a generic framework if that is sufficient; prefer a narrow host operation only if it makes the real atomic boundary enforceable.

## Validation

Do not add tests. Review the existing invariant documents, inspect the complete changed paths, run focused compilation and formatting only if the resulting changes require them, and report exact commands/results. If a surviving runnable example demonstrates the changed path, use it when practical. Do not claim runtime validation from compilation alone.
