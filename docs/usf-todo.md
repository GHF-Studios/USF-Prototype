# USF / POC Development Checklist

**Status:** The POC keeps logical Phenomena separate from address-local Phenomenon Model entities. Its active geometry proof uses one addressed implicit unit-box description, sampled independently in each bounded chart. Local mesh density is 10 divisions per axis and does not define spatial scale. Core `ChildCell` owns the shared parent-chart bounds and rebasing for each radix-10 child volume; the POC's geometry partitioner uses that boundary for its surface transition. Runtime residency follows the workbench's observed window: all ancestors through the active scale and one finer buffer model. This avoids rebuilding unobserved descendants while panning. Compile integration is checked; visible seam quality and deep projection precision still need interactive review.

**Architectural target:** keep `usf-core` small and ECS-independent; keep POC engine behavior in `usf-poc/src/`; keep authored values in `usf-poc/usf-content/`; keep hosting and presentation downstream. Content selects a shape description and sampling values. The POC evaluates it from structured addresses and extracts local surfaces. The workbench composes parent and child presentations without owning the shape.

## 1. Current geometry proof

- [x] Core provides the fixed S+35…S−35 ladder, bounded local positions, radix-10 child rebasing, and structured scale-path addresses without ECS dependencies.
- [x] A logical Phenomenon and each address-local Phenomenon Model have separate ECS entities and explicit ownership.
- [x] Cube content selects one root-cell unit-box description and a 10-division local sampling density; it does not author per-scale vertex copies.
- [x] The Quaternion Mandelbrot scenario uses the same authored implicit-shape contract and at most three overlapping scale windows per chart; each window follows no more than two finer address digits and has a distinct scale-dependent parameter offset.
- [x] Every local model samples the same shape using its complete address and bounded local point; root distance is calculated from path digits rather than a flattened global coordinate.
- [x] Local mesh sample resolution is independent of the scale ladder; the POC extracts and clips one local isosurface per requested address.
- [x] The requested model meshes are cached by complete structured address.
- [x] Composite parent triangles and edges are split against the exact child volume in the parent chart; surrounding parent surface remains.
- [x] The canonical child cell supplies both the nested volume bounds and the parent↔child position rebase used by materialization and mesh transitions.
- [x] Runtime residency stops at the active scale plus one finer buffer; a changed path rebuilds only from the last shared ancestor.
- [ ] Inspect Cube at S+35, S0, and S−35 in the running workbench; confirm a visible surface patch follows the same face and child apertures reveal it cleanly.
- [ ] Inspect deep composite projection for `f64`→`f32` precision loss and assess seam quality in the actual Bevy viewport.
- [ ] Confirm cached navigation does not repeatedly trigger cold mesh construction for the same address.

## 2. Runtime and presentation boundary

- [ ] Split logical Phenomenon/Model ownership from presentation entities. Simulation identity and state must not live on render-only entities; one subject may have multiple presentation and interaction-proxy entities.
- [ ] Route world-grid projection and rendering through the same reusable presentation machinery as authored geometry.
- [x] Scale-specific observations return scale-local geometry; composite observations include the selected model and its coarser ancestors.
- [x] The `All` scope remains an observation mode, not a scale label.
- [x] The observer carries a root cell, per-scale child digits, and a bounded local remainder.
- [x] Scale zoom rebases the camera and observer without changing simulation time.
- [ ] Interactive inspection remains necessary; source checks cannot establish whether the composite is visually coherent.

## 3. Deliberately deferred

- General shape families, screen-space mesh LOD, frustum-driven residency, and broad multi-region chunk loading.
- General-purpose geometry, math, or fractal frameworks without another concrete consumer.
- Additional simulation domains, Fields, Classifiers, Semantic State, or Kernels for this geometry proof.
- Permanent tests without a named, user-valued invariant.

## Active acceptance gate

1. `cargo check --workspace --offline` succeeds.
2. Cube is visible at S+35, S0, and S−35 without flattening its cross-scale address into a global coordinate.
3. Each scale-local mesh samples the same authored box description, with sample density independent of scale.
4. The parent stays visible outside the exact child-volume aperture, and the child replaces the surface within it.
5. Empty Universe and Cube use the same POC Universe runtime.
6. The workbench receives interactive visual review before further rendering architecture is added.
