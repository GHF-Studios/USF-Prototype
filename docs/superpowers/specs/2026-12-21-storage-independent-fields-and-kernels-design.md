# Storage-Independent Fields and Kernels

## Intent

Model Fields as typed values accessible by address while leaving their representation to their implementations. A Field may read from a map or dense array, traverse a sparse structure, or compute a sample. Domain algorithms should consume this small Field contract as ordinary Rust functions, without requiring a USF executor or backend-specific adapter graph.

In the gravity POC, point-mass Phenomena own their identities and physical state. A mass Field exposes scalar mass distribution, and a gravity Kernel consumes that Field to expose a vector acceleration Field. The runtime workbench may request a sampled grid to visualize either Field; the grid is a representation choice, not the Field's definition.

## Goals

- Make POC mass state belong to PointMass Phenomena rather than a `Field<Vec<PointMass>>` collection.
- Let USF algorithms read a Field through a storage-independent typed contract.
- Keep `Field<K>` as a simple map-backed Field implementation and preserve support for non-ordered, non-thread-safe values in its storage type.
- Let a POC-authored, ordinary Rust gravity Kernel connect the mass and acceleration Fields with its actual function/type signature.
- Make Field and Kernel definitions inspectable in the existing explicit inventory.
- Keep current Phenomenon state edits and add/remove interactions available after moving physical state out of the mass Field.
- Keep the workbench's requested spatial samples distinct from stored Field representation and make them reusable for scalar/vector displays.
- Remove the nested vertical scrolling in the Fields view.
- Correct the Living Research Map and POC boundary notes to state that Phenomena, Fields, Semantic State, and kernels have separate jobs.

## Non-goals

- No Core kernel executor, registry, plugin runtime, scheduler, reflection, or generated gravity algorithm.
- No commitment to dense grids, octrees, analytic fields, or another storage strategy as the universal representation.
- No redesign of orbital classification or Semantic State authority/persistence.
- No general rewrite of the comptime graph editor or workbench layout.
- No change to gravity's current numerical law or orbit/trajectory behavior except as required to source it from Phenomenon state and the mass Field.

## Approaches considered

1. **Small shared contracts (recommended and selected):** Core exposes a typed Field sampling contract and data-only Kernel definition descriptors. Core does not execute kernels. The map-backed `Field<K>` implements the contract where its value can be returned as an owned sample; POC types can implement it with other storage or computation. POC owns field implementations and typed algorithm functions. This lets another backend or content package reuse the vocabulary without committing USF to a representation or simulation policy.
2. **POC-local contracts:** Keep all common Field-reading and Kernel-description APIs in the POC. This avoids Core additions now, but leaves Core unable to describe storage-independent Fields or inventory Kernel-to-Field relationships consistently across content.
3. **Core-managed Kernel pipeline:** Add runtime scheduling/execution, discovery, and composition around Kernels. This could automate orchestration, but needs policy for applicability, order, errors, and ownership that the Living Research Map leaves open. It adds substantial Core machinery before multiple domains demonstrate it is shared.

## Contract and ownership

- Core adds a storage-neutral `FieldRead` contract with associated `Address`, `Value`, and `Error` types. Sampling returns `Result<Option<Value>, Error>`: `None` means no value at the requested address, and `Err` means the implementation could not evaluate it. The contract does not require `Ord`, a map, a grid, Bevy, or a scheduler. The existing map-backed `Field<K>` implements it without changing its storage requirements; its read implementation may require `K::Value: Clone` to return an owned sample.
- `FieldDefinition` continues to describe authored Field identity and its implementation/value/address types. `DefinitionInventory` gains `KernelDefinition`, with stable ID, name, Rust implementation type, description, input Field IDs, input Phenomenon type IDs, and output Field IDs. A Kernel can consume a scalar Field and obtain source locations from the Phenomenon state that manifests it; Core does not require Field enumeration. The declared relationships are inspection data; actual Rust signatures and compiler checking remain authoritative.
- `ClassifierDefinition` can declare input Phenomenon type IDs as well as input Field IDs, so a recognizer that reads actor state does not invent a surrogate Field.
- A Kernel is an ordinary Rust function or concrete type that consumes typed Field implementations and produces/evaluates output Field implementations. There is no Core Kernel trait/executor requirement. The POC's gravity algorithm is directly testable as Rust and is the implementation named by the Kernel declaration.
- POC PointMass Phenomena own stable ID, mass, position, and velocity. The POC maintains them as live runtime state through its existing Bevy adapter. It no longer stores those records inside a Field.
- Core runtime observation exposes a Phenomenon's optional authored type ID and typed inspectable properties. Generic runtime commands set one Phenomenon property, create a Phenomenon of an authored type with an initial property record, or remove a Phenomenon. Creation returns the new ID through a small command outcome, leaving allocation to content. These are state operations only: Core supplies no type validation, lifecycle, or authority policy. The POC validates commands and owns its Phenomenon IDs and domain rules.
- The POC mass Field is a scalar-valued spatial Field derived from the PointMass Phenomena. This POC uses exact point-source sampling: a sample is the sum of masses at the requested world position, or zero when no Phenomenon is there. The gravity Kernel visits unique source positions and samples each position once, then exposes gravitational acceleration as a vector-valued spatial Field. This is a POC-local mass measure, not a continuous density model; a dense or sparse sampled representation can be introduced without changing the Core contract.
- The existing POC Bevy host only registers scale systems over map-backed Fields. The POC may add its own typed Phenomenon-state resource/system hook to advance the authored actors, while leaving Core's Field-only host hook and composition graph schema unchanged.
- Computed Field observations may derive from another Field or directly from Phenomena. The Core sample source-field reference is optional; the authored inventory links Phenomenon types to the Fields they manifest and Kernels to their input/output Fields.
- Existing runtime observation remains an adapter projection. PointMass Phenomena appear in the Phenomena hierarchy; scalar mass and vector gravity appear as distinct Fields. Requested world-space probe locations are sampled through the POC Field implementation. Workbench representation methods determine how sampled scalar/vector values are drawn.
- The Fields page uses one outer vertical scroll area for the main view. The computed-sample list becomes ordinary content inside it; the separate navigator and inspector panes retain their own scroll areas.

## Constraints and open details

- Preserve the current two-body startup, 3D gravity behavior, runtime mutation/reset semantics, history, orbital mode and fallback.
- Avoid requiring `Clone`, ordering, or thread-safety for every Field value; any owned-sample bound belongs only to a concrete sampler implementation.
- The POC must demonstrate storage independence with at least two distinct Field implementations or a focused contract test proving that a non-map computed Field can be consumed by the gravity algorithm.
- No density smoothing rule or universal grid resolution is introduced. The exact point-source scalar Field returns zero at non-source positions; a visualization's display lattice remains a view request, not canonical Field storage.
- Update stale research-map statements, including the 20 December ontology reminder now superseded by the separate Semantic State snapshot channel, and mark new POC evidence as implementation evidence rather than closure of R02/R14/R24.

## Builder calls

- Keep Core Field sampling errors generic through an associated error type; domain errors remain POC types.
- Keep the Core map-backed Field implementation and its current storage API, adding the smallest adaptation needed to implement the read contract.
- Keep Phenomenon runtime state as generic owned property data at the Core host boundary; do not make Core infer property schemas or accept invalid/unknown types on behalf of content.
- Put Field implementation and Kernel implementation in focused POC modules; modify workbench projection only where the current `PointMasses` Field assumption prevents showing the corrected model.
- Treat Field and Kernel IDs as authored content IDs. Do not infer identity or schema through Rust reflection.
