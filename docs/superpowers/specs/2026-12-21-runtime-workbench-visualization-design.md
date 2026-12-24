# Runtime Workbench Visualization Design

## Intent

Make the runtime workbench a more useful inspection and interaction tool by fixing viewport scale/visibility defects and letting the same visual representations be reused by Universe, Fields, Semantic State, and Phenomena views. Keep presentation and UI adapters in the runtime-workbench crate. Keep USF Core's runtime observations backend-neutral and keep POC content responsible for the meaning of its data.

## Goals

- Keep world positions, vector values, trajectory points, orbit elements, and sampled field values in their source coordinate/value domains. Convert only at the projection boundary. Use pixels for UI affordances such as labels, selection targets, and gizmo hit regions.
- Let the user hide the grid and configure representation choices and settings per view.
- Make vector glyph length reflect vector magnitude in world units under an explicit scale policy; provide a bounded, understandable default and visible settings.
- Reuse workbench-local visualization methods across data sources and pages.
- Make Fields, Semantic State, and Phenomena navigable and interactive through a shared view/canvas plus their own source-specific controls.
- Keep fields, computed fields, semantic state, trajectories, and Phenomena separate in providers and UI.

## Non-goals

- No renderer, provider registry, visualization DTO, or page model in USF Core.
- No broad Semantic State ontology or field-snapshot migration in this pass. The orbital-semantic provider will explicitly adapt the current POC projection.
- No arbitrary reflection, scripting, dynamically loaded plugins, or universal arbitrary-data rendering.
- No commitment to physical units, metres, kilograms, or seconds for the POC's G=1 data.
- No claim that these views resolve open research-map ontology questions.

## Approaches considered

1. Keep page-specific hardcoded painters and add a grid checkbox, arrow scale, and a few preview widgets. This is cheapest but repeats the current source-to-renderer coupling and makes new data types add more branches to the same large UI module.
2. Use a workbench-local typed provider → visualization-data → representation-method composition, with concrete Rust catalogs and settings. This adds a small interface layer while preserving compile-time visibility and keeping content meaning in providers. **Chosen:** it directly supports reusing a vector-field representation for computed gravity samples and other vector data, and supports path, hierarchy, and value views without adding Core abstractions.
3. Use a type-erased reflective registry or graph for arbitrary providers and renderers. This is maximally extensible but duplicates the rejected genericity problem, weakens typed compatibility, and is not supported by multiple real domains yet.

## Architecture and behavior

- A provider reads an owned `UniverseSnapshot` plus `ObservationContext`, then returns one typed workbench visualization dataset with source identity and available metadata. Providers are responsible for decoding their source; rendering does not look up field IDs or parse `InspectableValue`.
- A representation method descriptor declares the one currently supported dataset kind, supplies method-specific defaults/settings, and renders through a method-owned Rust implementation. The local static catalog composes provider requests and methods into `ViewportLayer`s. Users configure layers, not executable plugin code. Adding a method remains a compile-time code change; this is not a dynamic plugin registry.
- Workbench view settings live outside simulation state. Each viewport owns a `ViewportComposition`, an ordered set of `ViewportLayer`s. A layer binds a typed source request to a representation setup; providers decide what data is requested, representation methods decide how it is drawn, and the layer controls whether that pairing participates in the viewport. Later layers draw over earlier ones; hit-testing considers the resulting interactive points in reverse draw order. The Display menu calls these entries visualizations and labels them from their actual Field/property plus representation (for example, `Gravitational acceleration · Vectors`), instead of exposing provider implementation names. A Field is added once with a default visualization selected from its value type; compatible alternatives are available in Configure. The Add menu groups choices by World, Fields, Phenomena, and Paths. The layer stack is a presentation and interaction composition, not a simulation hierarchy, source registry, or execution schedule.
- A `ProviderRequest` contains only source-specific choices. Computed Field sampling locations belong to that request because they determine which samples are produced. `MethodSettings` belongs to the representation because it determines how already-produced data is drawn. Neither is stored in USF simulation state.
- Provider configuration controls live with provider adapters; renderer settings and drawing live with representation methods. The canvas resolves each provider request, validates its dataset against the selected representation, and dispatches drawing. Orbit semantics and Phenomenon hierarchy remain page-level experiences instead of being advertised as spatial methods.
- Gravity vectors use source vectors. Default arrow length is proportional to magnitude in world units with configurable scale and maximum world length. A direction-only mode is explicit. The drawing code must not normalize values into an unlabeled fixed two-world-unit arrow.
- `Grid` is a separately hideable, configurable world-space representation. The perspective grid is a fixed origin-anchored world XYZ lattice. Orthographic grid lines follow a world-coordinate plane with visible extent determined by the camera's world-space view. Probe samples instead follow an explicit, workbench-owned plane/volume configuration, independent of all camera and viewport settings.
- Fields, Semantic State, and Phenomena share camera-only canvas gestures: left drag pans orthographic views or orbits perspective; right/middle drag pans; Ctrl/Command plus wheel zooms so plain wheel can continue scrolling enclosing panels. These gestures do not edit data or the observation's sample coordinates.
- Fields view selects a stored field/address or computed field provider, shows an editable value inspector where applicable, and supports compatible spatial representations for point/vector/scalar datasets.
- Semantic State view selects the orbital-semantic provider and shares the orbit representation with other pages. It shows live controls alongside an interactive orbit minimap. The provider documents that it adapts the current field-shaped POC projection; this is transport, not ontology.
- Phenomena view keeps a selectable hierarchy and adds a selected-Phenomenon detail/visual view. Selection stays synchronized with the shared viewport and source data; display hierarchy remains a display relation.
- Shared view code is split by responsibility: provider data/adapters, representation catalog/configuration, world viewport geometry, vector/trajectory representations, and page composition. No renderer is a monolithic page switch.

## Constraints and open limits

- Preserve the current Core/POC/runtime-workbench boundary and current saved simulation behavior.
- Retain world-coordinate tests for projection, probes, vectors, gizmos, and camera movement. Add regressions for hidden grid and arrow sizing policy.
- Keep POC unit labels honest: current source values are unitless POC coordinates/values unless the content defines units.
- This iteration is a focused reusable visualization foundation, not a fully general editor for every conceivable data type. The Living Research Map remains authoritative for unresolved field/semantic/Phenomenon relationships.
