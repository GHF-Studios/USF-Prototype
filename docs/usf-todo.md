# USF / POC Development Checklist

**Status:** Addressed nested-grid and composite shape path implemented on `usf-poc-clean-retry` (31 December 2026); awaiting interactive review. The workbench carries a scale address plus bounded local remainder, derives each scale's grid around that observer, and requests the selected Phenomenon Model plus its coarser ancestors with address-derived meshes. Historical research remains in the [Living Research Map](USF-Living-Research-Map.md).

**Architectural target:** keep `usf-core` small and ECS-independent; keep POC engine behavior in `usf-poc/src/`; keep concise authored choices in `usf-poc/usf-content/`; keep hosting and presentation downstream. Content chooses and parameterizes reusable capabilities. The POC owns addressed evaluation and scale-local realization. The workbench camera belongs to one active scale; its focus address is a root cell plus one three-axis base-10 digit per traversed scale and a bounded local remainder. Composite presentation re-expresses that observer into each declared scale, draws the nested grids, and requests authored surfaces only for the active model and its coarser ancestors.

**Current proof:** one logical Phenomenon is realized along one selected ancestry path from S+35 through S−35. Every scale evaluates a local window of the same quaternionic quadratic Mandelbrot 3D slice from its full radix-10 address plus bounded local coordinates. The authored parameter window has extent 3.79, independent of the scale radix. Marching tetrahedra extracts a colored interpolated isosurface from a 21³ sample lattice.

The workbench's composite mode projects every declared scale grid around the same addressed observer and combines the active Phenomenon Model with its coarser ancestors. Per-chart observer anchors avoid flattening huge translations into one float. Cube and fractal surfaces use realization relations to define each finer child as a 3D region in its parent's chart. The depth-buffered renderer tests that oriented volume in bounded parent-chart coordinates and removes a parent fragment only when the child volume lies farther along the view ray; no parent/child vertex matching, cross-scale float flattening, or screen-rectangle guess is involved. A parent remains intact when its child surface has no triangles. The fractal mesh cache is keyed by full scale address so a changed region cannot reuse another region's mesh. The current proof follows one child lineage per parent; a multi-region chunk loader and field overlays are not yet composed across scales. This is not yet a shape-conforming aperture: the current aperture is the authored child volume, not the silhouette of arbitrary child geometry. Zooming across local boom bounds changes active scale and camera units; it does not change simulation time. Scenarios remain Fractal, Cube, and Empty Universe. Composite grid cells are one local unit at each scale, giving each child chart a 10× finer projected cell; the renderer shares cached lines and fades levels by projected size. Interactive review remains necessary, including frame-time inspection at deep scales.

## 1. Core and content contracts

- [x] Core provides the fixed S+35…S−35 ladder, bounded local positions, radix-10 child-cell rebasing, and structured scale-path addresses without ECS dependencies.
- [x] The same arbitrary-named logical Phenomenon is represented by distinct address-identified scale-local Phenomenon Models along one 71-level ancestry path.
- [x] Core observations expose each logical Phenomenon once and expose its scale-local Phenomenon Models as separate records; the workbench lists model rows beneath the logical identity.
- [x] Authored geometry stays scale-local and does not name child cells, regions, or path traversal.
- [x] A content geometry file selects and parameterizes an engine-owned geometry evaluator.
- [x] Replace the radix-aligned Menger demo with one quaternionic quadratic Mandelbrot 3D slice through the exact boundary parameter `c = i`.
- [x] Keep the authored 3.79 parameter extent separate from the radix-10 scale hierarchy.
- [x] Preserve full address digits during parameter mapping; do not flatten a 70-step path to `f64`.
- [x] Carry optional generic per-vertex sRGBA through Core's geometry snapshot and the reusable surface renderer.
- [x] Cache requested scale-local meshes so immutable per-frame observations do not recompute the fractal.
- [x] Keep each cached surface keyed by its full realization address, so changing a region cannot reuse another region's geometry.
- [ ] Keep the implementation and authored parameter file readable while tuning the visual proof; avoid introducing general fractal or math frameworks without a second concrete consumer.

## 2. One fractal across nested scales

- [x] Every evaluated mesh uses the same addressed quaternionic escape-time function, not a restarted or cloned per-scale template.
- [x] Keep mesh vertices bounded in their scale-local chart; use fixed precision internally to retain the decimal address through S−35.
- [x] Extract an interpolated marching-tetrahedra isosurface from the same bounded evaluator; increase its orbit threshold by about log2(10) per decimal address digit and derive color from orbit samples.
- [x] Compute scale-local meshes on demand; composite observation includes the active model and its coarser ancestors, while finer descendants remain unobserved.
- [x] Temporary non-test observation probe confirmed the one-identity, 71-address ancestry and distinct nonempty indexed meshes at S+35, S0, and S−35. Before indexed-vertex deduplication, the observed triangle counts were 3,416, 160, and 160. After deduplication, S+35 has 1,734 vertices / 3,416 triangles and S0 has 123 vertices / 160 triangles. A later composite probe included S+35 through S0.
- [ ] Inspect the cube and fractal together with nested grids in composite mode at S+35, S0, and S−35.
- [ ] Verify the color and geometry make the nested subregion relationship visually legible; tune the slice axes, palette, and sampling density from that review.
- [ ] Confirm selecting another scale updates the display without stale mesh, blank view, or long UI stall.

## 3. Runtime and presentation boundary

- [x] Scale-specific `RuntimeAccess::observe` requests return the requested scale’s own address-derived geometry; a cached mesh is reused across UI redraws.
- [x] Mesh colors remain generic surface data, with default fill preserved for uncolored meshes and selection tint layered on top.
- [x] The `All` scope remains an observation mode, not a scale label.
- [x] Add structured observer position: root chart cell, per-scale child digits, and bounded local remainder.
- [x] Derive nested grid chart anchors from the observer's scale address instead of giving each scale an unrelated zero origin.
- [x] Project chart-relative offsets without flattening global position into a large `f64`.
- [x] Include the active and coarser Phenomenon Model meshes in composite observations.
- [x] Keep local chart projection distinct from camera scale rebasing; zoom thresholds switch to the adjacent scale, update the observer address, and do not change simulation time.
- [x] Fix the scenario selector layout so its width no longer overlaps neighboring toolbar controls.
- [x] Restore authored Fractal, Cube, and Empty Universe startup scenarios behind one workbench selector.
- [ ] Interactive inspection is still required; source checks cannot establish whether the current composite reads clearly in the running workbench.
- [ ] Confirm the paused workbench is responsive in Fractal, Cube, and Empty Universe composite. A temporary POC probe measured nested observation at S+35/S0/S−35 as 3.5/255/568 ms cold and 8/41/91 μs warm. This isolates most steady-state delay outside the POC observation path; it does not measure the UI/GPU frame.

## 4. Deliberately deferred

- Shape-conforming apertures or true stencil replacement, screen-space adaptive mesh LOD, frustum-driven residency, broad multi-region chunk loading, and address-driven repopulation after the observer leaves the currently authored ancestry path.
- A production-grade deep-zoom/reference-orbit renderer; the current fixed-point evaluator is a bounded proof implementation.
- General-purpose fractal/geometry/math frameworks and additional shape inventory.
- New Phenomena, attached matter, physical domains, Fields, Classifiers, Semantic State, or Kernels for this geometry proof.
- Permanent tests without a named, user-valued invariant.

## Active acceptance gate

1. `cargo check --workspace --offline` and `cargo fmt --all --check` succeed.
2. The workbench displays nested grids and authored surfaces together, without empty-grid transitions while following the populated model ancestry from S+35 through S−35.
3. Meshes at different scales are generated from the same root-addressed fractal, have bounded local coordinates, and are not cloned templates.
4. Stable color and fractal structure make the cross-scale identity understandable during interactive inspection.
5. The Empty, Cube, and Fractal startup scenarios all construct the same POC Universe type.
6. The branch is reviewed, committed, and pushed with temporary probes removed.
