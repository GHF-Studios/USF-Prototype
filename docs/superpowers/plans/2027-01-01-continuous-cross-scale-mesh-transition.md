# Continuous Cross-Scale Mesh Transition Implementation Plan

> **For agentic workers:** Use subagent-driven review where work is independent; keep shared geometry/render changes sequential. Steps use checkbox tracking.

**Goal:** Replace coarse parent-surface seams around finer child regions with a locally refined transition strip whose presentation follows continuous camera zoom progress.

**Architecture:** The POC continues to own one reusable shape evaluator and scale-local mesh sampling. The workbench derives a bounded refinement strip around each loaded child aperture, sampling the same shape source in the parent chart with denser local tessellation. The camera's existing fractional scale zoom controls a smooth transition between coarse parent and refined strip; scale examples remain data, not a hard-coded range. This path must also work for a future fractal shape evaluator without shape-specific branching.

**Tech Stack:** Rust, `AddressedPosition`, existing POC implicit-shape/mesh types, workbench `ViewState`, Bevy-backed surface submission.

**Spec:** Current addressed-shape contract in `docs/superpowers/specs/2027-01-01-addressed-shape-description-design.md`, extended by this plan's transition requirements.

## Global Constraints

- Evaluate the same authored shape at every scale; do not author per-scale copies.
- Keep geometry calculations in bounded addressed charts; do not introduce a flattened global coordinate.
- Do not codify the illustrative +35→+30 window or any fixed scale span.
- Keep parent geometry visible outside the child replacement region.
- Drive the handoff continuously from the existing fractional zoom state; avoid alpha-overlapping opaque surfaces and discrete-only swaps.
- Keep refinement local to the child aperture boundary; do not globally increase mesh density.
- Do not add a cube-specific transition algorithm; the cube is the first consumer, with an implicit/fractal evaluator as the near-future consumer.

## Review Focus

- The parent refinement is spatially limited and has a bounded cost.
- Parent and child evaluate the same shape at corresponding addressed positions.
- The transition remains continuous through both zoom directions and at scale rebasing.
- Edges/corners receive the same boundary treatment as flat regions.
- A shape with detail below parent coarse sampling can still refine near the child strip.

---

### Task 1: Expose the normalized continuous zoom phase

**Files:**
- Modify `crates/usf-runtime-workbench-ui/src/ui/viewport.rs`
- Modify the workbench visualization context only if necessary

- [x] Derive a normalized local zoom phase from `scale_zoom_log10` without changing camera navigation semantics or exposing private camera internals to content.
- [x] Carry the phase to the spatial geometry representation.
- [x] Confirm the phase is continuous and direction-independent at scale rebases by inspecting the existing wheel update path.

### Task 2: Generate a bounded parent transition strip from the shared shape

**Files:**
- Modify `crates/usf-poc/src/geometry.rs` and its runtime mesh request only if the existing shape contract cannot support local refinement.
- Modify workbench geometry provider/representation types as needed.

- [x] Identify the child aperture boundary in the parent chart.
- [x] Sample denser geometry only in a bounded parent-chart band, evaluating the same shape source at addressed positions.
- [x] Morph the refined strip from nearby coarse parent surface correspondence; parent geometry remains outside the replacement band.
- [x] Keep the implementation driven by generic shape sampling, not `RootCellBox` or cube semantics.

### Task 3: Blend geometry continuously with zoom

**Files:**
- Modify `crates/usf-runtime-workbench-ui/src/ui/visualization/representations/surfaces.rs`
- Modify `crates/usf-runtime-workbench-ui/src/ui/viewport_scene.rs` only if submission data requires it

- [x] Use normalized zoom phase to morph/refine the seam geometry continuously in both directions.
- [x] Avoid opaque surface cross-fading that creates double geometry or z-fighting.
- [x] Preserve visibility, depth, and presentation order outside the transition strip.

### Task 4: Review and compile

- [x] Get an independent read-only review of the final diff.
- [x] Run `cargo check -p usf-poc -p usf-runtime-workbench`.
- [ ] Report compilation separately from visual/interactively verified behavior; leave interactive review to the user.

## Implementation note

Each parent/child pair shares one morph contract. Parent strip samples are taken at the child-grid resolution within a one-parent-sample-cell collar; child vertices use the same parent evaluator and a local coarse-surface correspondence. Correspondence farther than two parent sample cells collapses to a local origin for emergence instead of borrowing a distant face. If a child or collar has no surface, the parent remains intact. This bounds edge/corner distortion, but the collar's outer boundary is not yet a formally stitched shared edge mesh; interactive inspection should check for a visible crack at that boundary. The strip stays generic over `ImplicitShape`, so a fractal evaluator can use this path without a cube-specific branch.
