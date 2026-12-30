# Recursive Scale Worlds: Design

> **Historical proposal:** The recursive world-generation design below is not the current cube proof. The active acceptance target is one canonical cube with view-scoped surface partitions, as specified in `docs/superpowers/specs/2026-12-30-one-cube-scale-refinement.md`. Do not infer recursive Phenomenon generation from the historical proposal.

## Goal

Replace the cube demo's repeated per-scale arrangement with two explicit demonstrations:

1. **Nested presentation:** a coarse surface remains visible except where a mapped finer region opens an aperture. The finer realization is drawn in that bounded region using its own local chart. This is observation/presentation only.
2. **Recursive world generation:** cube content defines a deterministic parent-to-child rule. Each child is generated from one accepted parent region at the next finer scale. Missing detail is a pass-through ancestor, not a cloned arrangement. Generation and accepted geometry state belong to the POC runtime; rendering demand does not author reality.

## Existing evidence

`Cubes.universe.rs` currently constructs the same logical root and six fresh attached Phenomena at every scale. Attached cubes have same-scale `part-of` links but no cross-scale ancestry. `CubeUniverseState::step` only updates Bevy and increments a counter. `geometry_projection` composes complete meshes toward a root chart. The reusable Glow surface renderer depth-tests triangles but has no aperture relationship or stencil pass. Thus neither recursive generation nor nested surface composition exists yet.

The Living Research Map establishes top-down generative authority, complete scale ancestry, and pass-through ancestors. It also distinguishes a realization from its presentation and says scale-local simulation must stay in bounded local coordinates. The Spacetime Engine precedent supports separate logical identity, local realization, and view projection; its documented residency/demand machinery is inspiration, not a completed generator precedent.

## Ownership

- **Content (`usf-content/universes/Cubes.universe.rs`)** authors the scale range, root geometry, recursive face-child geometry and size ratio, continuation face, and bounded generation policy.
- **POC cube runtime** evaluates that rule top-down, accepts child realizations inside parent regions, and preserves parent authority. It does not inspect the workbench camera or viewport.
- **Core observations** expose realization identity and authored refinement/region relations without defining cube meaning.
- **Workbench provider** reads accepted geometry and relations, chooses an explicit view-composition operation for supported relation kinds, and builds a nested render tree. The renderer consumes that operation rather than interpreting semantic relation names.
- **Surface renderer** draws parent geometry outside child apertures, marks aperture coverage with the configured stencil buffer, then draws child geometry through the corresponding aperture using child-local depth. It does not write simulation state.

## World-generation proof

The first proof uses a lazy, deterministic recursive rule. A cube node can produce six face-attached children at exactly the next finer scale. One authored face continues the chain; the other five children are terminal until content explicitly expands them. This creates six child regions at every scale with O(6N) realizations across N transitions, rather than materializing an impossible full `6^N` tree. Child identity derives from the root seed and path; it does not depend on frame order. The continuation starts at the coarsest authored realization and reaches the configured floor, so the 36-domain demonstration covers all 35 adjacent-scale transitions. Edits to a parent invalidate/rebuild only descendants whose authored mappings depend on that parent. One committed POC transition owns this work. The POC's simulation tick remains unchanged; scale does not multiply the host tick rate.

For this proof, the configured current scale is the finest supported boundary. Coarser ancestors may present or simulate their own local realizations; there is no requirement to descend into scales finer than the configured current scale. The full 71-label range is not implicitly activated by this rule.

The proof should show a root and recursively nested face children across the full configured scale range, with a bounded frontier and stable IDs. It demonstrates a scale-spanning recursive spine, not a fully branched fractal. A future complete six-way fractal requires procedural or demand-driven unmaterialized subtrees; the POC must not call the compact spine a full tree.

## Nested-presentation proof

Each child realization carries a bounded region in its direct parent chart. The workbench composes one parent-child mapping at a time and draws that child inside the region, never flattening the full scale chain into one large world coordinate. Before drawing the child, the GPU writes the projected aperture into an explicitly requested 8-bit stencil buffer. The parent color pass excludes stencil-marked pixels; the child pass requires the matching stencil value and starts a child-local depth interval. After the child chart is drawn, parent depth is rebuilt inside the aperture before any sibling is drawn; depth values from separate local charts are never compared as if they shared coordinates. Independent root charts also begin with a clean depth interval. Nested apertures are limited by the 8-bit stencil depth; current ancestry stays comfortably below that capacity. Surface labels remain ordinary UI overlays. Apertures are only needed down to the configured current scale in this pass; there is no below-current-scale traversal.

The current region payload is a bounded center/half-extent/basis mapping. The renderer rasterizes the mapped cuboid faces in the parent chart and compares their depth with the parent surface before writing stencil coverage, so a hidden/back-facing region cannot erase nearer parent geometry. The stencil is still the compositing mechanism, not the relation contract. This is not yet an arbitrary-shape/topology aperture contract, and the provider currently follows only one parent path per realization; broader shape and multi-placement rules remain open.

View-dependent detail is independent of generation and accepted state. The workbench clips the projected cuboid silhouette to the viewport, including perspective near-plane edge crossings, then opens nested detail at 64 square logical pixels with at least a 2-pixel span on both screen axes. Once open, it closes below 16 square logical pixels or 1 pixel on either axis. These thresholds supply hysteresis and prevent a long edge-on sliver from triggering detailed geometry. The coarser parent chart stays visible when the child is omitted, and the child's actual mapped faces are still depth-tested against the parent. Depth occlusion does not currently feed back into the LOD estimate, and arbitrary content-provided geometric proxies are not yet modeled.

An aperture is only a way to present finer content. It does not spawn or advance that content. Conversely, generated descendants exist independently of whether a particular viewport currently displays them.

## Acceptance evidence

- Fractal children are not regenerated as six fresh siblings for every scale.
- The recursive spine reaches every configured scale from its coarsest root to the current-scale floor, while six siblings are generated at each expansion and no exponential tree is materialized.
- The recursive rule is deterministic for the same seed and path, bounded in work per expansion, and leaves the host tick cadence untouched.
- The cube geometry recipe lives in the content definition; runtime code applies it and owns identity/frontier bookkeeping.
- Pass-through scales preserve parent context while adding no cloned geometry.
- Composite geometry shows a coarse parent surface with a real aperture and finer content visible through it; single-scale views continue to show their native geometry.
- “All scales” includes geometry at the remembered current-scale floor and coarser domains only; changing to All does not erase the floor or expose finer descendants.
- Sibling child charts do not leave their local depth values behind to occlude later siblings or parent geometry.
- Mapped aperture faces are depth-tested against the parent chart before their pixels are replaced by child charts.
- Nested chart display uses a projected-footprint threshold with hysteresis and does not change content generation or simulation cadence.
- Geometry remains in local charts through projection; no `10^35`-style global positions are used.
- No Field sample grid is introduced as a prerequisite for geometry or generation.

## Deliberate limits

This is a POC proof, not a universal world-generation framework or general portal/topology system. The first recursive content is the cube face rule. The first aperture is a mapped bounded surface region. Stencil depth, active generated frontier size, and geometry detail remain explicitly bounded. There is no claim of physical simulation, arbitrary non-Euclidean transfer, or 71 fully materialized branching levels.
