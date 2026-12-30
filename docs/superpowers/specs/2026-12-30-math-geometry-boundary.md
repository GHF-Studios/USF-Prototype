# Math and Geometry Boundary

## Goal

Establish one coherent reusable math surface in the POC source tree, with geometry as a first-class submodule, and keep shape-authored geometry content small and easy to find.

## Current problem

At the start of this work, geometry had no stable owner. The former `src/math.rs` and `src/geometry.rs` mixed small vector operations, a standalone hyperbolic model, and `#[path]` imports of content files. Shape-specific subdivision lived in `usf-content`, the Box Field owned mesh extraction, and the Cube Phenomenon called into that Field for its mesh. That initial path mixed mathematical algorithms, content policy, simulation data, and runtime residency.

## Design

- `usf-poc/src/math/` is the reusable mathematical API surface. `math::geometry` owns reusable geometric value types, algorithms, mesh data, shape primitives, and spatial partition operations. Hyperbolic geometry is a model under this math/geometry namespace rather than a sibling catch-all.
- `usf-poc/usf-content/geometry/` owns authored shape definitions such as `Cube.geometry.rs` and `Sphere.geometry.rs`. These files describe local shape data and compose the math API; they do not implement general tessellation, chart mapping, or partition algorithms.
- Fields remain Field content. A Field may use a geometric shape/procedure to answer its own queries, but it does not own general mesh or shape algorithms.
- Phenomena remain Phenomenon content. A Phenomenon manifestation consumes geometry data and reusable geometry operations without depending on a Field implementation to obtain a mesh.
- Content exposes reusable spatial capabilities: `Mesh` attaches local mesh data to a realization, and `MeshPartitionCapability` describes finite, addressable regions for a content-defined shape. Math owns the geometric partition/intersection operations; the capability owns its policy and address meaning.
- POC runtime translates view demand into geometric queries and keeps scale/chart resolution, chart allocation, and residency lifecycle. It does not define shape partition mathematics or turn a view-resident partition into a Phenomenon.
- The workbench keeps projection and drawing. The geometry API returns mathematical geometry; it does not know about egui, wgpu, camera UI, or rendering policy.
- No new crate or broad shape framework is introduced in this pass. Shared APIs are introduced only where the current cube, box-field, and sphere-mass use cases demonstrate reuse.

## Dependency direction

Pure mathematical values do not need to import `usf-core`. A math or geometry
library may depend on `usf-core` when it provides reusable Field
implementations or adapters against the Core Field contract. Core does not
depend on that library. This keeps Field integration available without
bringing Bevy, an application, or a runtime host into the math modules. The
current POC content already follows that shape: authored Field code uses both
Core contracts and POC math values. This pass does not create a separate math
crate; that package boundary should be chosen when shared math and Field
integrations have enough real consumers to justify it.

## Scope

Move/restructure current geometry and math ownership, remove Field-to-mesh coupling, and keep behavior stable. Add the simplest useful Cube and Sphere shape content using shared primitives; do not broaden USF Core or change physical-domain semantics. Update the living research map and checklist to record the boundary and any remaining gaps.

## Not goals

This does not solve general multiscale geometry, crack-free aperture rendering, arbitrary manifold composition, full physical spacetime geometry, or workbench rendering architecture. Those remain separate questions.

## Capability and mechanism vocabulary

`Mesh.capability.rs` and `MeshPartition.capability.rs` are focused authored
units, not a new universal registration framework. A Mesh capability is a
representation component attached to a spatial realization. A Mesh Partition
capability can describe finite addressable geometric regions; its results do
not by themselves become entities or Semantic State. The relationship between
the broader USF terms “capability” and “mechanism” remains open: this first
use establishes an operation-focused authoring surface, not a new Core
ontology. The Cube is the first Mesh Partition implementation; Sphere and
other geometric domains should only join when they have real partition
behavior to express.
