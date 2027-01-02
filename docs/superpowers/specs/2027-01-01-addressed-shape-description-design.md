# Addressed Cross-Scale Shape Description

## Intent

Replace independently clipped, scale-local mesh copies with one authored mathematical shape description. Every `PhenomenonModel` evaluates that same description in its own bounded chart, so fine models reveal the relevant subregion of one shape. Keep shape math and logical geometry in the POC; keep camera projection and parent/child composition in the workbench renderer.

## Goals

- Author one shape description per logical Phenomenon.
- Evaluate the description at a structured USF position: a `ScalePathAddress` plus bounded local coordinates. Do not flatten the full cross-scale position into a global floating-point coordinate.
- Produce scale-local meshes from the same description, with detail appropriate to the local chart.
- Keep spatial scale separate from local mesh sampling: one scale-local unit may contain many samples/vertices, and sample resolution is a representation/content choice rather than one sample per scale unit.
- Preserve the existing `Phenomenon` / `PhenomenonModel` distinction: one logical Phenomenon may have several model entities at different addresses/scales.
- Composite a child model only within its addressed 3D subregion while leaving the parent visible elsewhere.
- Make the aperture cover exactly the child's addressed radix-10 subregion in the parent chart. It is not constrained by parent mesh vertex spacing.
- Keep scale-ladder address traversal generic in Core; keep shape interpretation, sampling density, and meshing policy out of Core.

## Non-goals

- A complete geometry or numerical standard library.
- A universal arbitrary-precision floating-point system.
- A general CSG editor, arbitrary GPU shader language, or all-shapes asset format.
- Generating or loading every scale at once.
- Treating scale-local models as separate authored copies.
- Cutting a hole into the parent mesh topology.

## Approaches considered

1. **Keep authored vertex meshes and recursively clip them.** Smallest change, but detail is bounded by the root mesh and still makes child geometry a derived mesh copy. This does not meet the goal.
2. **Author one parametric surface and partition its parameter domain.** Useful for surfaces, but this proof partitions volumes and needs a closed 3D shape. It would bias the model toward surface patches.
3. **Author one implicit shape description and evaluate it at addressed positions.** Each scale-local model samples the same shape function and extracts the visible local mesh. This best matches the requested same-shape semantics and keeps positions hierarchical. **Selected.**

## Shape and ownership contract

The POC owns an authored shape description/evaluator and a scale-local surface extraction policy. The evaluator receives a structured position from Core rather than a flattened global float. Core remains responsible only for valid scale/address traversal and bounded local positions; it does not define inside/outside, distance, color, shape meaning, or mesh resolution. The local extractor samples multiple points inside each model's bounded chart; the scale ladder does not dictate this resolution. The first implementation uses a 12-division local lattice and derives the root-cell box distance directly from address digits and the bounded local remainder, keeping near-face detail meaningful at deep paths.

The first proof should use one asymmetric closed shape described mathematically, not one authored mesh per scale. The exact evaluator representation and extraction algorithm may be chosen by the builder as long as they preserve the structured-address contract, use more than one sample per local axis, and generate geometry only for requested models.

A model's address identifies its bounded spatial chart. It does not become the shape's identity. All scale-local models belonging to one logical Phenomenon query the same authored description using their own structured positions.

## Parent/child presentation contract

A finer model refines one addressed child volume of its parent model. The child volume is transformed into the parent chart from the address path. The parent mesh remains intact as simulation geometry; the workbench subtracts the child volume from each parent surface polygon and edge in parent-chart coordinates before scene submission. Intersections are calculated along the primitive, so no parent mesh vertex needs to land on that boundary. The child is rendered with ordinary depth behavior. Masking the entire parent chunk is out of scope because it would remove all surrounding parent presentation and leave empty space where one loaded child does not cover the parent.

This is not a request to hide the entire parent chunk. The masked region is the exact child subregion mapped into the parent chart; adjacent parent area remains visible.

## Current implementation evidence

- `crates/usf-poc/src/geometry.rs` stores `GeometryDefinition` as one `ConvexVolumeMesh` and recursively clips/rebases it through `SurfaceMesh::child_region`.
- `crates/usf-poc/src/runtime.rs::mesh_for_address` caches those derived meshes by `ScalePathAddress`.
- `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/surfaces.rs` derives `ApertureVolume`, but `crates/usf-runtime-workbench-ui/src/ui/viewport_scene.rs::meshes_from_submission` currently drops aperture data and converts projected coordinates to Bevy `f32`.
- Core's `AddressedPosition` retains root-cell and child digits while keeping the local coordinate bounded. This is the available foundation for avoiding a flattened cross-scale position, but the POC shape evaluator does not currently consume it.

## Open implementation choices left to the builder

- The minimal Rust type or trait for authored implicit shape data.
- The first local surface extraction method and sampling policy, with local sample density kept independent of the scale ladder.
- Interactive validation of the CPU polygon split against the actual transparent Bevy surface and depth buffer.
- The first cube proof is intentionally symmetric; a later asymmetric implicit shape should be added only when it tests a distinct address/precision behavior.

These choices must not change the ownership or same-shape contract above. If the current Core `AddressedPosition` cannot support the chosen evaluation without losing the detail being inspected, stop and report that precise limitation before adding a flattened global float path.
