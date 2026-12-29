# Cube scale proof: one object model across bounded scales

**Status:** implementation direction from the owner’s cube-scenario request and follow-up clarifications (29 December 2026).

## Goal

Use four small content scenarios to pressure the POC object model and runtime authoring surface: a cosmic solid cube, a cosmic fractal cube, an ordinary solid cube, and an ordinary fractal cube. These are geometry and scale proofs, not a new physics claim. They should be inspectable through the existing generic runtime workbench without cube-specific UI logic.

## Agreed model

- A scale label is a unit/chart interpretation. Larger labels are coarser; the owner-approved convention is `10^s` metres per local coordinate unit, from `S+35` (coarsest) to `S-35` (finest). This does not say that an object is one unit wide.
- Moving from a cosmic cube toward S0 selects a finite local region of the larger cube. S0 describes that bounded patch in local coordinates and may add detail. It does not redraw the entire cosmic extent as an S0 object.
- Scale ancestry and generation effort are independent. Every active scale reached by generated content has its coarser ancestry chain; any ancestor may be pass-through and add no detail.
- A logical Phenomenon is not one Bevy entity. It may have several scale-local ECS manifestations under one stable logical identity. A subregion may itself be a Phenomenon with its own identity.
- Phenomenon links must not collapse distinct meanings: `refines` links a finer representation or region to the coarser reality it elaborates; `part-of` links a distinct Phenomenon to a containing/composite Phenomenon. A fractal scenario may use both. The universe/root Phenomenon is the ancestry root; it has no higher-scale parent.
- Cube pieces are authored as Phenomena and links, not hardcoded as renderer-only decorations. A scenario may express a connected geometry as one composite or as linked pieces; the four proofs choose explicit authored content rather than deriving identity from the mesh. The fractal proof deliberately uses both relationships: repeated scale manifestations of one logical cube are linked by `refines`, while separately identified attached cubes are linked by `part-of`.
- No mass, gravity, or other physical behavior is implied by a geometric cube. A later content definition may add those meanings.
- The host tick cadence remains unchanged. A geometry-only scenario may have no state-changing tick behavior.

## Content and runtime shape

The POC owns its geometric procedures, classification result types, Phenomenon manifestations, scale ancestry, relations, and scenario composition. The workbench receives accepted observations and draws generic spatial geometry. Geometry sampling/meshing belongs to a representation request; it must not become a baked simulation grid. UI-wise, the reusable geometry view should eventually expose and edit the underlying geometric properties/procedures through content-supported commands, so changing a shape updates the state from which other content derives. The cube pass first establishes generic observation/rendering and the ownership path; editing should use the same generic interface and must not become cube-specific controls.

The initial vertical slice should use the smallest shared contract that demonstrates:

1. typed procedural geometry in a Field, with direct sampling available as an equal Field operation;
2. a Classifier that recognizes the authored geometric procedure rather than attempting impossible sphere/cube recognition from a coarse point grid;
3. classification-shaped Semantic State with the information needed to describe the recognized shape and its bounded scope;
4. Phenomenon materialization that preserves logical identity and can be represented at more than one scale;
5. explicit scale-region mappings and typed `refines` / `part-of` relationships;
6. generic geometry observation and rendering reusable for other content, with an explicit path toward generic property inspection and edits that flow back through content authority.

The authoring modules should remain focused (`Box.field.rs`, `Cube.classifier.rs`, `SolidGeometry.semantic_state.rs`, `Cube.phenomenon.rs`, scenario data, and Universe composition). Keep shared orchestration in POC `src/`; do not move cube meaning into Core or the workbench.

## Approaches considered

1. **Render-only cube descriptors:** smallest visual prototype, but bypasses Field, classification, Semantic State, identity, and authority. Rejected for the requested USF proof.
2. **Analytical/procedural geometry plus generic observation:** chosen. It directly exercises the USF object model, allows bounded local refinements, and gives the workbench generic surface data. Sampling layouts remain consumer-side; no permanent grid is authoritative.
3. **General-purpose geometry/world-generation framework first:** potentially reusable, but it would cement unproven APIs and add framework weight before the four content cases reveal what is truly shared. Defer that breadth.

## Non-goals for this slice

- No gravity or mass semantics for cubes.
- No non-Euclidean metric or relativistic claims.
- No new global 71-scale runtime loop; content declares the required ancestry and can use pass-through ancestors.
- No universal relation engine or automatic semantic recognition from raster samples.
- No workbench-specific cube behavior and no UI authoring graph. Geometry editing is not a cube tool; this pass should not invent a separate generic edit framework before a concrete property transition is carried end to end.
- No increase or rescheduling of the outer tick rate.

## Acceptance

- All four scenarios are selectable and resettable through the same scenario host path.
- Cosmic scenes preserve bounded local coordinates and show a child region in context of its parent cube.
- Fractal pieces are linked authored Phenomena; repeated scale manifestations preserve logical identity.
- The runtime observation exposes enough generic geometry for the workbench to render solid and fractal cubes, with no cube-specific draw path.
- Scale order is visibly and structurally coarse-to-fine, ancestry is closed through pass-through steps, and the S0 mapping is bounded.
- Existing gravity scenarios still build and retain their behavior. The update cadence is unchanged.
- No test pile is added. Compile/format checks and one manual workbench inspection are the verification bar for this slice.
