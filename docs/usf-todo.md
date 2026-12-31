# USF / POC Development Checklist

**Status:** Grid-only nested scale view and startup scenarios implemented on `usf-poc-clean-retry` (31 December 2026); awaiting interactive review. This grid demonstration intentionally shows declared detail scales even when their Phenomenon Models are not materialized. The prior Menger geometry proof is superseded; historical research remains in the [Living Research Map](USF-Living-Research-Map.md).

**Architectural target:** keep `usf-core` small and ECS-independent; keep POC engine behavior in `usf-poc/src/`; keep concise authored choices in `usf-poc/usf-content/`; keep hosting and presentation downstream. Content chooses and parameterizes reusable capabilities. The POC owns addressed evaluation and scale-local realization. The workbench camera belongs to one active scale; the grid-only demonstration projects all declared scale grids around that chart without claiming that all corresponding models are loaded.

**Current proof:** one logical Phenomenon is realized along one selected ancestry path from S+35 through S−35. Every scale evaluates a local window of the same quaternionic quadratic Mandelbrot 3D slice from its full radix-10 address plus bounded local coordinates. The authored parameter window has extent 3.79, independent of the scale radix. Marching tetrahedra extracts a colored interpolated isosurface from a 21³ sample lattice.

The workbench's composite mode requests and draws only the world grid. Each declared scale gets a separate bounded chart centered on the current observer; its grid is projected at the corresponding power-of-ten size. This deliberately demonstrates detail scales with no materialized model and is not residency evidence. Zooming across the local boom bounds changes the active scale and rebases the camera coordinates by the Core scale conversion; it does not change simulation time. The scenario picker offers the Fractal, Cube, and Empty Universe definitions. Composite grids use a reduced chunk neighborhood, share cached line buffers, and fade scale levels according to projected chunk size before rejecting sub-pixel or off-screen lines. The earlier 336 ms debug observation measured the now-removed mesh composite path; current steady-frame latency has not yet been measured, so interactive review remains necessary.

## 1. Core and content contracts

- [x] Core provides the fixed S+35…S−35 ladder, bounded local positions, radix-10 child-cell rebasing, and structured scale-path addresses without ECS dependencies.
- [x] The same arbitrary-named logical Phenomenon is represented by distinct address-identified scale-local Phenomenon Models along one 71-level ancestry path.
- [x] Authored geometry stays scale-local and does not name child cells, regions, or path traversal.
- [x] A content geometry file selects and parameterizes an engine-owned geometry evaluator.
- [x] Replace the radix-aligned Menger demo with one quaternionic quadratic Mandelbrot 3D slice through the exact boundary parameter `c = i`.
- [x] Keep the authored 3.79 parameter extent separate from the radix-10 scale hierarchy.
- [x] Preserve full address digits during parameter mapping; do not flatten a 70-step path to `f64`.
- [x] Carry optional generic per-vertex sRGBA through Core's geometry snapshot and the reusable surface renderer.
- [x] Cache requested scale-local meshes so immutable per-frame observations do not recompute the fractal.
- [ ] Keep the implementation and authored parameter file readable while tuning the visual proof; avoid introducing general fractal or math frameworks without a second concrete consumer.

## 2. One fractal across nested scales

- [x] Every evaluated mesh uses the same addressed quaternionic escape-time function, not a restarted or cloned per-scale template.
- [x] Keep mesh vertices bounded in their scale-local chart; use fixed precision internally to retain the decimal address through S−35.
- [x] Extract an interpolated marching-tetrahedra isosurface from the same bounded evaluator; increase its orbit threshold by about log2(10) per decimal address digit and derive color from orbit samples.
- [x] Compute one selected scale mesh on demand; keep the rest of the logical scale path present without eagerly generating 71 copies of the surface.
- [x] Temporary non-test observation probe confirmed the one-identity, 71-address ancestry and distinct nonempty indexed meshes at S+35, S0, and S−35. Before indexed-vertex deduplication, the observed triangle counts were 3,416, 160, and 160. After deduplication, S+35 has 1,734 vertices / 3,416 triangles and S0 has 123 vertices / 160 triangles. A later composite probe included S+35 through S0.
- [ ] Inspect the fractal interactively through the workbench’s scale selector, including S+35, S0, and S−35.
- [ ] Verify the color and geometry make the nested subregion relationship visually legible; tune the slice axes, palette, and sampling density from that review.
- [ ] Confirm selecting another scale updates the display without stale mesh, blank view, or long UI stall.

## 3. Runtime and presentation boundary

- [x] Scale-specific `RuntimeAccess::observe` requests return the requested scale’s own address-derived geometry; a cached mesh is reused across UI redraws.
- [x] Mesh colors remain generic surface data, with default fill preserved for uncolored meshes and selection tint layered on top.
- [x] The `All` scope remains an observation mode, not a scale label.
- [x] Add a grid-only nested scale view spanning the declared ladder without generating or drawing meshes.
- [x] Keep local chart projection distinct from camera scale rebasing; zoom thresholds switch to the adjacent scale and preserve camera pose through unit conversion.
- [x] Fix the scenario selector layout so its width no longer overlaps neighboring toolbar controls.
- [x] Restore authored Fractal, Cube, and Empty Universe startup scenarios behind one workbench selector.
- [ ] Interactive inspection is still required; source checks cannot establish whether the current composite reads clearly in the running workbench.
- [ ] Confirm the paused workbench is responsive in both the Fractal and Empty Universe composite; this change removes mesh compute/copy/render work but does not yet include a measured frame-time baseline.

## 4. Deliberately deferred

- Parent aperture/stencil replacement, screen-space adaptive mesh LOD, frustum-driven residency, and broad chunk loading. Composite mesh presentation is deliberately gated on review of the grid-only scale mapping.
- A production-grade deep-zoom/reference-orbit renderer; the current fixed-point evaluator is a bounded proof implementation.
- General-purpose fractal/geometry/math frameworks and additional shape inventory.
- New Phenomena, attached matter, physical domains, Fields, Classifiers, Semantic State, or Kernels for this geometry proof.
- Permanent tests without a named, user-valued invariant.

## Active acceptance gate

1. `cargo check --workspace --offline` and `cargo fmt --all --check` succeed.
2. The workbench displays a mesh for each requested scale and offers a nested grid-only demonstration spanning finer and coarser declared scales.
3. Meshes at different scales are generated from the same root-addressed fractal, have bounded local coordinates, and are not cloned templates.
4. Stable color and fractal structure make the cross-scale identity understandable during interactive inspection.
5. The Empty, Cube, and Fractal startup scenarios all construct the same POC Universe type.
6. The branch is reviewed, committed, and pushed with temporary probes removed.
