# Logical Phenomena, scale realizations, and view projections

**Status:** approved for implementation after confirming the prior entity-split work in the Living Research Map and Spacetime Engine (29 December 2026).

## Intent

Make one logical Phenomenon able to have multiple bounded computational realizations without treating those realizations as independent objects or forcing their local coordinates into one enormous floating-point frame. Let each view present the realizations it needs at an appropriate apparent position, orientation, size, and draw priority. Keep this split useful for later portals, wrapping, and other nontrivial spatial topology.

## Approaches considered

1. **One Phenomenon entity with scale-dependent state.** Minimal ECS shape, but simultaneous realizations and views must overwrite or reinterpret the same components. It cannot safely express overlapping local models.
2. **Logical Phenomenon → scale-local realization → view projection.** Chosen. Stable identity and domain meaning stay on the logical Phenomenon; each realization has its own bounded chart-local data and explicit relation to the logical identity; presentation projections are per view and carry no simulation authority.
3. **Copy the Spacetime Engine’s full semantic/authority/realization/presentation ownership graph.** This offers more partitions, but imports an engine-wide authority model before the POC demonstrates that the extra authority-partition level is needed. Use it as a precedent, not a template to copy wholesale.

## Implemented foundation

- A logical Phenomenon owns its stable identity and content-defined meaning. Bevy `Entity` is never its durable identity.
- A scale-local realization is a distinct computational participant associated with one logical Phenomenon. It owns bounded local representation data for its declared chart/domain. Several realizations may coexist, including at the same scale when content requires distinct regions or topology.
- A view projection is a distinct, view-owned presentation value associated with a realization. The current cube composite composes authored adjacent-scale mappings into the coarsest mapped chart and carries visibility, omission reason, and draw order. It may be recalculated or discarded without changing Phenomenon identity or accepted simulation state.
- Geometry authored in a realization stays local and bounded. Large scale ratios are composed through relative, hierarchical mappings; the design must not multiply a chain into one unbounded `f32`/`f64` world transform. Presentation can use the observer’s local chart and finite view/horizon to decide what is representable.
- Keep three meanings distinct: **chart conversion** changes numeric coordinates between local charts; **world embedding/topology** determines semantic adjacency and interaction paths (including wrapping or portal links); **view projection** determines what a particular observer draws. A presentation transform alone cannot create a portal, wrap interactions, or move canonical reality.
- Each scale realization needs explicit content authority for its state and its relation to other realizations. A single logical identity does not imply that copies may independently evolve or that edits can be copied between scales without a domain rule. The POC owns those transition rules; Core only gains a small contract if the concrete POC needs it.
- “All scales” remains an observation/view scope, never a scale domain. A composite view must retain per-realization scale and mapping provenance instead of pretending unrelated local charts already share coordinates.

## First POC proof

Use the cube scenario to show one logical root with bounded realizations along the authored scale chain and distinct attached cube Phenomena. Keep the same simple local geometry representation at each step; derive apparent size and relative placement from the explicit scale/region mapping, then render through per-view projections. Inspect one selected scale and a composite view. The S+35 cube is the coarsest realization of the same root, not an extra Phenomenon; its attached pieces and adjacent refinement links must make that visible.

The current implementation establishes identity, realization membership, adjacent scale/region mappings, and view projection as separate data. It does not claim a general physical transform algebra or implement portal/world-wrap interactions. Those remain world-embedding/topology relations that must later be authored independently of view projection.

## Ownership and boundaries

- **USF Core:** durable logical identity plus only the representation/relationship contract the POC demonstrably needs; no Bevy dependency, renderer transform, camera state, portal law, or cube meaning.
- **USF POC content:** Phenomenon types, realization types, scale and region relations, geometry and any rule that synchronizes or evolves realizations.
- **POC integration (`src/`):** Bevy installation, realization/projection lifecycle wiring, accepted transitions and generic observations. It must not infer cube policy from type names.
- **Runtime workbench:** requests observations, selects a view/scale, and creates downstream projections. Drawing and view selection must not write authoritative realization state.

## Non-goals

- No general portal, periodic-world, non-Euclidean, or relativistic implementation in this slice.
- No global metre-space transform spanning `10^-35` to `10^35`; no assumption that one affine transform can represent arbitrary topology.
- No automatic synchronization of overlapping realizations and no universal “winner” policy for disagreement.
- No transfer of the Spacetime Engine’s dirty working-tree changes into this repository.

## Acceptance status

1. **Implemented:** one Phenomenon ID is observed through distinct scale-local realization IDs; realization-specific property edits route to the selected realization.
2. **Implemented:** each cube realization exposes its scale and authored relation; view projections are workbench-side values and do not enter accepted state.
3. **Implemented as a first proof:** local cube geometry remains bounded; the composite view composes adjacent authored mappings toward S+35. The rendering model has not yet been visually reviewed by the owner, and it does not dynamically re-anchor at the observer's scale.
4. **Implemented:** missing or invalid mapped geometry is omitted with a reason; the view path does not write or synthesize simulation state.
5. **Still open:** no world-topology mapping for wrapping or portals exists yet.
6. **Compile-checked:** the existing gravity and host scheduling paths are unchanged by this slice. No runtime/performance claim is made without interactive verification.

## Remaining design work

This foundation does not settle a reusable chart-mapping algebra, observer-scale anchoring, horizon/visibility policy, authority transfer between realizations, or world topology. Keep logical identity, local simulation state, world topology, and view state separate as those needs become concrete.
