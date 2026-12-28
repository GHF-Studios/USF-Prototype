# USF POC Field-First Redesign

> **Direction superseded in part (28 December 2026):** the current POC starts from explicit cross-layer `SphericalMassCreation` records, not solely from two unbacked Field procedures. Field-originating inference remains a separate supported input. Initial Phenomena may be removed. Use [USF Cross-Layer Transition and Authoring Design](2026-12-28-usf-cross-layer-transition-authoring.md) and [`docs/usf-todo.md`](../../usf-todo.md) for the active direction. The remainder below records the earlier field-first proposal and its useful transition invariants; do not treat its initial-source or permanence rules as current.

**Status:** Approved direction; implementation is underway in the feature branch. This note records the selected design, not a claim that every planned cleanup is complete.

## Intent

Rebuild the POC so it demonstrates the USF object model through running content. The POC should begin with detailed procedural Field state, classify that state into accepted Semantic State, and materialize Phenomena from the accepted classifications. The default scene remains a small, single-scale 3D gravity example, but its source code should make those responsibilities and transitions clear enough to author another content type by following the example.

The present POC runs on `usf-ecs` / `usf-app`, but it starts with a collection of PointMass bodies and derives the Mass Field from those Phenomena. Its transition code then coordinates body state, Field reconstruction, orbit classification, and publication. That is a workable gravity demo; it does not demonstrate the field-first relationship the user now wants the POC to prove. Authored content files live under `usf-content/` and are included by a small `src/usf_content/` Rust module tree; that tree is module glue rather than a second copy of the content. Orbital and runtime responsibilities also remain spread across `src/orbit/`, `src/runtime/`, `src/fields/`, and the POC ECS integration module, now located at `src/ecs_integration/mod.rs`.

## Approaches considered

1. **Simplify the current Phenomenon-first POC.** Keep authored PointMass bodies as the initial source, derive Fields from them, and consolidate the runtime. This is the least risky route, but it retains the central conceptual mismatch.
2. **Field-first POC with an explicit accepted transition.** Start from procedural mass Field contributions, classify them into Semantic State, materialize Phenomena from those classifications, and run gravity/orbit through a prepared-and-accepted transition. This is the selected direction because it demonstrates the agreed ontology with the existing small gravity scenario.
3. **Build a general USF content/runtime framework first.** Add generic registries, authoring interfaces, and lifecycle machinery before rewriting the POC. This makes the initial scope much larger and risks adding abstractions without pressure from a second real content domain.

## Goals

- Give each Field a durable primordial/root baseline, including when its non-root contents are empty. In the default scene, the Mass Field's root baseline is zero density and the Gravity Field's is zero acceleration.
- Start the default Universe from two identified, temporary analytical mass Field contributions, not a PointMass collection. These are authored bootstrap changes to a non-empty Field, not the Field's primordial baseline.
- Treat a non-root Field contribution as temporary unless it has both accepted Semantic State and a materialized Phenomenon backing it. It becomes durable only through the initial accepted transition that establishes both backing relationships. If its originating procedure is later removed, remove the contribution rather than demoting it to an unbacked pending state.
- Make the transition from temporary contribution to accepted Semantic State to Phenomenon an explicit emergence path; the Phenomenon and its accepted Semantic State then sustain the corresponding Field contribution through later changes.
- Classify Field state into complete, typed, persistent Semantic State records.
- Materialize a PointMass Phenomenon for each accepted spherical-mass classification. Phenomena are runtime representations of accepted state, not an independently maintained source collection.
- Compute the continuous Gravity Field from the Mass Field procedures. Sampling is address-based and analytical; any display probes belong to the workbench.
- Advance the scene through the Gravity Kernel and update orbital Semantic State through the Orbital Classifier.
- Make the transition that accepts Field, Semantic State, Phenomenon, and classifier working state explicit and reviewable.
- Route interactive edits through Semantic State before they update the corresponding Field procedure and Phenomenon representation.
- Propagate changes through explicit transition deltas instead of rebuilding full parallel domain snapshots every tick.
- Keep POC content files focused, directly authored Rust, and grouped by the concept each file defines.
- Preserve the current Scale 0 two-body gravity experience and keep the runtime workbench able to run and inspect it.

## Proposed model and ownership

### Authored composition

`PocUniverseDefinition` remains a typed Rust composition, not a runtime registry. It groups the POC's one-scale content by named role: initial Field procedures, Field definitions, Classifiers, Kernels, Semantic-State definitions, and Phenomenon materialization. The current case needs named fields in a struct, not heterogeneous runtime lists or a new general composition framework. It declares Scale 0 explicitly.

The POC continues to use the approved USF ECS/App surface (`usf-ecs` and `usf-app`), which is Bevy-backed. `usf-core` remains ECS-independent. This rewrite does not reopen the Bevy integration decision, add reflection, create a generic content registry, or introduce a new universal participant contract.

### Field and classification

Every Field exists with a primordial/root baseline, even in an otherwise empty Universe. The Mass Field baseline yields zero density; the Gravity Field baseline yields zero acceleration. Root contributions are durable by definition and do not need Semantic State or Phenomenon backing. The two initial spherical procedures are explicitly temporary bootstrap contributions added on top of that baseline.

The initial scene introduces two identified, temporary uniform-sphere density contributions into the Mass Field. A procedure has a sample function and its own quantitative state; the Field samples the composed procedure set at any 3D position. It is not a stored point grid, and it does not contain Phenomena. A non-root contribution remains temporary until an accepted Semantic State and a materialized Phenomenon both back it. The initial contributions become durable only when one accepted transition establishes that backing. If classification or materialization fails, a candidate contribution must not silently become durable Field state.

This is a POC emergence rule, not a universal Core guarantee. The root baseline supplies a defined empty starting condition; authored bootstrap procedures create candidate quantitative structure; classification accepts an interpretation; and materialization creates an interactive Phenomenon in the initial transition. There is no cross-tick pending-classification queue. If the POC cannot classify or materialize a required bootstrap contribution in that transition, fail fast rather than publish an incomplete Universe. If an originating procedure is removed later, its contribution is removed; it does not revert to pending. The POC's authored transition must resolve linked Semantic-State and Phenomenon effects in that same accepted change, rather than silently leaving an accepted classification or materialized representation whose source Field procedure no longer exists.

The Mass Classifier reads the Field's relevant procedural state and produces accepted `SphericalMass` Semantic State. Each accepted record carries the stable identity and all data needed to represent that classification, including the sphere's spatial state and kinematics. Classifier working evidence is separate from the accepted records. For this deliberately small first proof, the classifier recognizes the POC's authored parametric sphere procedures in one transition; this does not claim recognition of an arbitrary scalar Field as a sphere. The algorithm must make its recognition and invalidation behavior explicit in POC code; a record is not accepted merely because a type with a matching name exists.

The accepted mass classification is the bridge between detailed Field state and its interactive Phenomenon. A PointMass Phenomenon is materialized from the accepted classification and refers to its stable USF identity. Bevy entities are runtime handles for that representation, not the identity or the source of the classification.

### Gravity, orbit, and an accepted update

The Gravity Field is computed from the current Mass Field procedures and can be sampled at arbitrary addresses. The Gravity Kernel uses this Field and the classified mass state to prepare candidate movement of the mass procedures. The Orbital Classifier evaluates the resulting candidate state and prepares updated orbit classification and its working evidence. It does not silently replace the bodies' state with an ideal orbit.

The runtime is change-focused. A transition carries authored changes such as contribution additions, edits, promotion, expiry, accepted classification changes, and Phenomenon materialization changes. A normal tick does not snapshot every domain or clone all domain state merely to discover what changed. A Field may still evaluate procedurally at arbitrary addresses, and a computed Field such as Gravity need not cache all samples. Where a physical interaction affects many contributions, the POC may visit that affected set; change-focused does not promise every algorithm an incremental constant-time update. Read-only workbench observations may still be snapshots; that does not make snapshots the simulation's state-transition mechanism.

The POC transition owner prepares the next Mass Field, Gravity Field, accepted Semantic State, Phenomenon projection, and classifier state before publishing any of them. It checks the POC-specific identity and representation invariants, then accepts the candidate as one transition. If preparation or validation fails, no portion of that candidate becomes the accepted Universe state. This is a POC-owned rule, not a claim that Core globally guarantees a coherent Universe.

The intended emergence and per-tick flow is:

```text
root Mass Field baseline + pending bootstrap procedures
          │
          ├── sample/combine ──> Gravity Field ──> Gravity Kernel candidate
          │                                         │
          └──────────── candidate Field state <────┘
                              │
                    Mass Classifier
                              │
        classified/accepted mass Semantic State
                     │                    │
             Orbit Classifier      Phenomenon materialization
                     └──────────┬─────────┘
                                │
     promote temporary contribution only when both backings exist
                        prepared transition
                                │
                        accept or reject
```

This gives Field and Phenomenon interaction an explicit Semantic-State route. A workbench command aimed at a selected Phenomenon resolves to its accepted semantic classification first; POC transition code then updates the associated Field procedure and refreshes the Phenomenon projection. The UI never rebuilds Fields or writes simulation ECS state directly. Root baselines remain when every non-root contribution expires or is removed.

### Code organization

Keep each authored concept in its existing `usf-content/<domain>/Name.<type>.rs` location. Keep only the Rust module declarations needed to expose those files under `src/usf_content/`; do not maintain a second definition of authored content there. Reorganize implementation modules by actual ownership rather than by overlapping `runtime`, `orbit`, and gravity-specific perspectives. Expected ownership is:

- authored content modules: definitions and domain algorithms;
- a small POC composition module: names the installed content and registers its USF ECS systems/schedule;
- a transition module: candidate preparation, POC validation, and publication;
- a thin Core lifecycle/workbench adapter: `UniverseDefinition`, `UniverseState`, observations, and command routing.

Exact file names and whether a helper stays beside its authored content are implementation decisions, subject to keeping each responsibility easy to locate and avoiding a new layer solely for symmetry.

## Non-goals and anti-goals

- No changes to the runtime workbench's overall UI/UX in this pass. It must remain runnable and downstream of the new POC; a broader UI overhaul is a separate workstream.
- No electrostatics, multi-scale execution, portals, alternative spacetime, or new simulation domain.
- No generic relation lifecycle, universal classification protocol, dynamic registry, authoring DSL, graph editor, or second backend.
- No Field raster grid as the simulation source of truth.
- No unbacked non-root contribution silently becoming permanent.
- No Phenomenon collection that duplicates or independently owns the Field/semantic source data.
- No new automated test suite. Document only the concrete transition invariants worth preserving; compile and runtime evidence will be reported separately.
- No compatibility preservation for the current POC-only API or saved data.

## Constraints and verification

- Preserve the existing small USF Core contracts unless implementation exposes a specific missing contract that cannot reasonably remain POC-owned. Any proposed Core expansion must be called out separately before it is made.
- Keep the demo's gravitational law and visible interactive experience recognizable, while replacing the underlying source and ownership model.
- Use the user's change-focused direction as an architectural constraint: accepted transitions communicate and apply changes; do not make full-domain snapshot comparison the normal simulation update strategy.
- The runtime app must still start with two spherical masses. The computed Gravity Field must be sampleable at arbitrary positions, and accepted ticks must change the bodies' motion through the POC's authored transition.
- Verify with the workspace compile and a small executable runtime probe or the running workbench. Do not equate compilation with proof of the simulation path. The owner will perform interactive acceptance after implementation.

## Completion condition

The POC is complete when a reader can follow the content from the two initial Mass Field procedures through Mass classification, accepted Semantic State, Phenomenon materialization, Gravity Field sampling, Gravity Kernel evolution, orbital classification, and one accepted transition without finding a parallel PointMass source of truth or a workbench-owned simulation path. The default workbench should remain usable for the owner to inspect and interactively judge that flow. The implementation report must state any part of the intended no-skip relationship that remains an explicit POC limitation rather than implying that the Core enforces it universally.
