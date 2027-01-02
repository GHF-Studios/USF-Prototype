# Deep-scale composition performance exploration

Status: isolated experiment only. No findings below are accepted architecture decisions.

## Workspace boundary

This work is on `codex/deep-scale-perf-exploration` in the linked worktree `/mnt/storage_alpha/Vapor/tmp/USF-Prototype-deep-scale-storage`. The user's RustRover checkout and branch are untouched. This worktree includes the pre-existing uncommitted changes from the source checkout so the measurements use the same code snapshot.

## Interactive Tracy capture

The workbench mirrors Loo Cast's Tracy setup: `profiling-tracy` enables Bevy's Tracy subscriber and Tracy 0.19's on-demand client, while the Tracy 0.14 profiler remains a separate desktop tool. The experiment build is:

```sh
cd /tmp/USF-Prototype-deep-scale
PATH=/mnt/storage_alpha/Vapor/tools/rustup/home/toolchains/1.101.0-x86_64-unknown-linux-gnu/bin:$PATH \
CARGO_HOME=/mnt/storage_alpha/Vapor/tools/cargo/home \
cargo build -p usf-runtime-workbench --features profiling-tracy
```

Launch the host-compatible Tracy viewer at `/tmp/usf-tracy-build/tracy-profiler`, then launch the app from this worktree:

```sh
cd /tmp/USF-Prototype-deep-scale
PATH=/mnt/storage_alpha/Vapor/tools/rustup/home/toolchains/1.101.0-x86_64-unknown-linux-gnu/bin:$PATH \
CARGO_HOME=/mnt/storage_alpha/Vapor/tools/cargo/home \
CARGO_TARGET_DIR=/mnt/storage_alpha/Vapor/target/usf-prototype \
cargo run -p usf-runtime-workbench --features profiling-tracy
```

The app binary was built successfully, but was intentionally not launched so the user can drive the capture. The Vapor-managed profiler binary at `/mnt/storage_alpha/Vapor/tools/tracy/0.14.0/x86_64-unknown-linux-gnu/display-x11/tracy-profiler` exits with an illegal-instruction signal on this CPU. The temporary viewer was built from Vapor's pinned Tracy source with generic x86-64 settings; launching it from the isolated command environment cannot open `DISPLAY=:0`, so start it from the desktop session. Named `usf.*` zones divide the viewport frame into runtime preparation/observation, provider composition, surface work, Bevy CPU mesh construction, and asset mutation. The camera wheel and each scale rebase have their own zones with scale/zoom inputs. Bevy's own render spans are enabled by the same Cargo feature. This is diagnostic instrumentation only; no rendering, navigation, or simulation behavior is intentionally changed.

## User Tracy capture: S+35 transition mesh

The capture `/home/leslieghf/Documents/usf_prototype_trace.tracy` was exported with Tracy 0.14's `tracy-csvexport` utility. It confirms a large repeated presentation cost:

- `usf.presentation.surface_mesh{scale="35" triangles=5810 transition_strip=true}` ran 107 times, totaling 6.549 s; mean 61.21 ms, maximum 189.38 ms. Tracy reports 12.997% of captured execution time for this zone.
- Other broad presentation scopes are also large: scale-33 provider composition totaled 6.170 s over 94 calls (mean 65.64 ms), and scale-33 surface composition totaled 5.299 s over 90 calls (mean 58.88 ms).
- These scopes may be nested or overlapping, so their totals and percentages must not be added as independent costs.

The 5810-triangle mesh is an already-materialized transition-strip snapshot. The profiled zone surrounds presentation processing, not the POC's procedural shape sampling or transition-cache construction. In `surfaces.rs`, it includes per-frame morph interpolation, projection of every vertex to view and screen coordinates, per-triangle aperture processing, edge/adjacent-normal traversal and clipping, plus label/diagnostic generation. This capture proves the whole per-mesh presentation path is expensive and repeatedly rerun; it does not yet isolate which inner stage dominates.

To make the next capture discriminating, the Tracy build now has nested spans for vertex projection, triangle processing (with aperture clipping state), edge processing, and label/diagnostic work. The Tracy-enabled workbench passes `cargo check`; the app remains unlaunched for interactive capture.

## What “parent modification” currently means

The cached parent `SurfaceMesh` is not mutated. `RuntimeAccess::observe` attaches derived transition data for a parent/child address pair. The workbench then clips the parent's submitted presentation triangles outside the child region and may submit a separate transition-strip mesh. That clipping happens while composing a view. It is not a write back to the authored/source parent mesh.

There are two distinct costs:

1. A parent/child transition is computed on a cache miss, normally when a new addressed child path appears. The cache currently retains only live address pairs, so moving to a different cell can evict the previous pair and make a return pan cold again.
2. Every viewport draw walks/project/clips the submitted triangles and edges, then `viewport_scene::draw` builds and assigns new Bevy meshes. That is per repaint even when geometry data is cached.

So the source parent can stay immutable. The current algorithm still performs a view-specific aperture clip against its triangles. A GPU fragment mask/discard against the addressed child region could remove the need for the CPU to split triangles, while keeping any seam bridge as a separate cached presentation object. This is a candidate, not yet benchmarked end to end.

## Benchmark setup and limits

The POC probe is a Rust example with no window or GPU. It moves the authored camera address from S+35 down to S−35 and calls `prepare_observation` and `observe` at each scale. It records path preparation, observation, model count, and geometry counts. It then samples 80 repeated observations at a stable S−35 address and 10 cold sibling-cell pans. The workbench probe runs its real `surfaces::draw` composition path against the resulting deep snapshot, then separately measures `meshes_from_submission` on synthetic triangles at the actual submitted triangle count. Commands omit `--release`; these are dev-profile timings with `usf-runtime-workbench-ui` now explicitly optimized at `opt-level = 3`.

These measurements identify CPU generation costs; they do not measure app frame time, WGPU upload latency, or GPU rasterization. Timing is machine- and load-dependent. The synthetic scene-batch probe is deliberately a throughput bound rather than a faithful captured frame.

## Findings so far

### Stable deep observation is cheap in the POC alone

For the grid-aligned cube probe at a stable S-35 address, repeated cached `prepare_observation + observe` was about 0.14 ms median and 0.15 ms p95. This makes the POC snapshot call alone an unlikely explanation for persistent deep-scale seconds-per-frame behavior while the address remains unchanged.

### A previous culling speedup was invalid for a misaligned surface

The first profile appeared to show a very large win from `RootCellBox` region culling. A boundary probe showed why that result cannot be trusted: the authored cube face at `x = 0.425` was reconstructed as `center - half_extent`, producing a root-chart boundary about `5.55e-17` away from the authored face. Repeated chart re-expression amplified that residual by 10 per level. By S+18, the prepared local signed distance at the same addressed boundary point was about `3.47` and `may_intersect_surface` returned false; at S−35 it reported about `3.47e53`. The cull was dropping a real boundary, so the apparent speedup was hiding geometry. I do not count it as a valid performance improvement.

The next experiment stores authored `min/max` directly and uses the same subtract-then-scale operation as `ChildCell::from_parent`. In the controlled root-box probe, the boundary signed distance remained exactly zero and the conservative surface check stayed true from S+35 through S−35. That restored the surface at all 71 levels, but it also exposed the actual cost that the invalid cull had hidden: the selected chain contained 53,344 base-mesh triangles and 515,300 transition-strip triangles. Cold neighboring-cell observations at S−19 took about 40–81 ms. This is now a credible source for severe pan lag, though the values are specific to the current POC and machine.

The address-to-shape conversion is therefore a correctness issue before it is a tuning issue. The experiment demonstrates that `center/half_extent` reconstruction plus repeated `f64` chart transforms can lose alignment after about 17 scale steps. Any culling or mesh cache built on that conversion can produce a false empty cell. The direct-bounds variant fixes this probe, but it is not yet a general exact-address representation for every authored shape.

### New address pairs can be expensive, even when they emit no geometry

Before the early-out experiment, a grid-aligned path with no surface below the first few scales still took roughly 75–200 ms to prepare each deeper transition. The emitted strip for those levels had 0 vertices and 0 triangles. The builder was sampling an outer band and evaluating the implicit shape through an increasingly long address path, only to retain an empty result.

With the initial experimental `RootCellBox::may_intersect_surface(address)` check and empty-child early-out, those deep mesh/transition misses fell below the timer's 0.001 ms display resolution. That result is superseded for the misaligned root-boundary case by the probe above: the cull could classify the actual surface as empty. The stable S−35 observation itself remained around 0.14–0.15 ms because the benchmark had already visited and cached its path.

The culling contract is important: the generic `ImplicitShape` default remains `true`. A generic sampled SDF cannot safely say “empty” just because a coarse sample found nothing; thinner details can appear at the next scale. Even an analytic shape's cull is invalid unless its address transform is proven conservative at deep paths.

### Why costs grow at deep addresses

`RootCellBox::signed_distance` re-expresses the shape's root interval through each address digit. Each SDF call therefore costs O(address depth). Surface and strip sampling multiply that path walk by their local 3-D lattice. Empty regions should be rejected before creating those lattices, but only when content can supply a conservative region test.

The next isolated prototype added `prepare_chart(address) -> LocalImplicitShape`. The chart-specific evaluator resolves the address once, then samples only local `[f64; 3]` points. `RootCellBox` provides a prepared evaluator with transformed local bounds; unknown shapes use a correctness-first fallback. In the first comparison, stable observation was still ~0.14 ms, while cold observation at an empty S-34 child dropped from a ~216 ms no-preparation/no-cull baseline to single-digit milliseconds with a prepared evaluator, and then to ~0.15 ms when the exact region miss also bypassed extraction. That is a combined change and not a general 1,000× claim; it demonstrates why the two optimizations should be measured separately.

The profile then split strip extraction into local SDF evaluation and polygonization/deduplication. At divisions `[30, 30, 30]`, local SDF evaluation was roughly 0.4–0.7 ms, while polygonization/dedup was roughly 9–16 ms with cell-sign rejection disabled. At `[20, 20, 20]`, the corresponding polygonization was roughly 2.6–2.9 ms. This points at tetrahedron traversal and vertex de-duplication, rather than address conversion, as the remaining active-strip cost.

An output-preserving-by-construction prototype skips a volume cell before tetrahedralization when all eight corner distances have the same strict sign. It keeps zero-touching cells on the original code path. In the small A/B, `[30, 30, 30]` polygonization samples moved from about 9–16 ms to about 4–10 ms, and `[20, 20, 20]` from about 2.6–2.9 ms to about 1.6 ms. These are local benchmark timings under changing system load; compare the source mesh counts and boundary cases before treating the speed-up as an invariant.

A fixed-size stack-buffer experiment removed the temporary heap vectors used by tetrahedron crossings and six-plane polygon clipping. In the same kind of 30³ sample, the no-cell-cull measurement moved from roughly 10 ms median to roughly 8 ms median; combining stack buffers with homogeneous-cell rejection brought the active 30³ samples to about 4.7 ms median. The old source mesh count of 2,330 vertices / 3,944 triangles and 17 non-empty scale labels came from the invalid boundary-culling path above and must not be used as evidence that the full shape was preserved. These local polygonization timings remain useful, but they do not justify skipping boundary cells.

### Repaint work is another independently measured bottleneck

`surfaces::draw` reprojects source vertices, classifies edges/normals, clips parent triangles to apertures, and builds a `SurfaceBatch` on every draw. `viewport_scene::draw` then CPU-transforms and frustum-clips batch triangles, expands them into a new triangle-list Bevy `Mesh`, and assigns it to the persistent asset handle. A headless profile now invokes the real `surfaces::draw` path against the 71-scale misaligned-cube snapshot; no workbench window is launched.

At the deep nested snapshot, real surface composition took **225–230 ms median** for 336,545 submitted triangles and 14,981 edges. A diagnostic A/B that bypassed CPU aperture clipping (incorrect image, performance bound only) took **71.8 ms**. That points to roughly 150 ms of the current composition cost in aperture triangle/edge clipping, allocation, and fragment expansion.

The CPU Bevy mesh-build probe completed without opening a window: 1k, 8k, 32k, and 336,545 synthetic triangles took 0.23, 1.81, 7.23, and 76.13 ms median respectively (p95 0.24, 1.83, 7.27, and 78.49 ms). The 336k case uses the real composition's triangle count, though synthetic vertex positions. Combined with the measured surface composition this suggests at least **about 300 ms of CPU work per deep repaint** before provider/UI overhead, Bevy asset mutation/upload, or GPU rasterization. This is a strong explanation for several-fps behavior and shows the lag is made of multiple large costs.

## First repeated-frame renderer cut

The UI geometry crate was compiling its hot projection and clipping loops at dev `opt-level = 0`, while the POC crate was already optimized. The workspace now applies `opt-level = 3` specifically to `usf-runtime-workbench-ui` in dev builds. With the RustRover toolchain, `CARGO_HOME`, and shared `CARGO_TARGET_DIR`, the headless profile measured:

- First deep composition: **117.8 ms**.
- Repeated identical deep composition: **3.7 ms** (35-run median **3.4 ms**), for the same **315,336 submitted triangles / 14,742 edges**.
- Synthetic CPU Bevy mesh construction at 336,545 triangles: **6.5 ms median**, p95 **7.5 ms**.

This is about a **34× reduction in warm surface-composition time** versus the earlier 225–230 ms capture/probe. It is not a 1,000× total-frame improvement. The expensive surface/aperture projection packet is retained while its exact source geometry, projection, morph progress, aperture, selection, and label state remain unchanged. The cache keeps the source `Arc`s alive, and camera position/rotation are deliberately excluded because the cached packet is in the view chart, not screen coordinates.

The Bevy viewport now retains the mesh assets by the identity of those immutable geometry packets. Camera-only movement updates the Bevy camera transform/projection and lets Bevy clip/rasterize; it no longer transforms/clips every triangle on the CPU or replaces the full mesh assets each repaint. The **6.5 ms mesh-build figure is therefore a rebuild cost**, not the expected cost of an unchanged camera frame. The first mesh construction and a geometry-changing scale transition can still hitch. This path converts bounded active-chart coordinates to `f32`; it does not convert cross-scale physical coordinates to one global float. Interactive visual verification is still required, especially for fine-scale jitter and camera clipping.

## Second hot-path pass: transition construction and cache hits

The first cache retained full `SpatialGeometry` values and tested a cache hit with derived `PartialEq`. That equality walked all vertex, triangle, morph, and topology buffers even when the providers had cloned the same immutable `Arc`s. The cache now compares the small metadata normally, but compares immutable buffers with `Arc::ptr_eq`; the cache itself pins each source buffer for the lifetime of the entry. A real content regeneration still gets a new allocation and invalidates the entry. On the same deep snapshot, repeated surface composition fell from about **3.05 ms** to **0.39 ms** median, while changed wheel-morph frames fell from **about 5.0–5.6 ms** to **about 2.3–3.1 ms**. Submitted geometry remained **315,373 triangles / 14,742 edges**.

Two cold transition stages were also consuming substantial time. First, the strip sampler clipped every marching-tetrahedron polygon against all six sample-region planes even when the polygon was already within the region. It now checks the same epsilon-expanded bounds used by the clipping predicates and skips clipping only when those six passes would be identities. The original clipping path remains for any crossing polygon. Second, each boundary strip vertex scanned every parent boundary segment. Each of the six outer planes now has a segment AABB tree; branch-and-bound prunes candidates, and the final constrained nearest-point calculation is unchanged.

In the repeated S−19 sibling-cell pan probe, cold `prepare_observation + observe` fell from a **22.35 ms** median (18.9–27.1 ms range) to **10.12 ms** median (8.7–15.0 ms range), about **2.2× faster**. The transition-stage trace shows the 961-vertex strip case's boundary pin pass falling from about **4.5 ms** to **0.38–0.41 ms**, while preserving the same strip output count (961 vertices / 1,800 triangles). These are isolated headless CPU timings, not a claim that the interactive viewport is now smooth; they exclude full Bevy frame scheduling, render upload, GPU work, and unrelated UI.

The remaining measured cold transition cost is primarily 3D strip extraction and polygonization (about **3.3–4.8 ms** for the shown 20×30×30 to 20×40×30 lattices), not POC address preparation (about **0.25–0.35 ms**) or parent triangle-index construction (about **0.03 ms**). The parent correspondence lookup is about **0.2–0.3 ms** in those samples. This is a more useful profile target for the next pass than broadening the cache without a memory budget.

## Interpretation of parent immutability

The existing seam strip is derived from the same shape but is separate from the parent's source mesh. The parent base surface need not be edited or re-generated to “make a hole.” The compositor can use a child-region mask to hide parent fragments. The unresolved domain issue is the visible seam between independently sampled child geometry and the parent surface, not the existence of the aperture itself. A GPU mask solves the hole precision problem independently of parent vertex density; a separate seam treatment may still be required.

## Candidate directions to compare, not choose yet

- **Conservative content culling:** geometry definitions report whether an addressed volume can intersect their surface. Skip local sampling and seam work only on a proven miss; unknown shape types remain uncullable.
- **Immutable parent + shader mask:** represent the child aperture as a per-parent presentation mask and discard parent fragments in the shader. Keep the parent source mesh untouched.
- **Static GPU geometry + dynamic transforms/uniforms:** retain scale-local mesh assets and send camera-relative transforms/scale context rather than rebuilding the Bevy vertex buffer on every repaint. Cross-scale presentation transforms must remain bounded; this cannot be a global huge float.
- **Seam strip as explicit transition content:** retain the current strip where measured seam evidence justifies it, but cache it by stable shape/address/configuration and don't build it for cells proven empty.
- **Cache policy experiment:** compare current live-path pruning against a small bounded neighboring-region cache. This is a responsiveness trade-off only; it is not a substitute for avoiding unnecessarily expensive empty or per-frame work.

## Next measurements

1. Compare exact chart-coordinate versus `f32`/GPU aperture approaches without changing the user branch; the diagnostic bypass already isolates a large CPU cost.
2. Measure asset update/upload and GPU time on an interactive run later; this pass did not launch the workbench.
3. Stress the direct-bounds/address transform with other shapes and faces, and prove that its surface culling is conservative. The one cube boundary probe is not a general proof.
4. Explore a smaller surface-boundary transition algorithm. Current transition construction samples a 3D band, with active `[30,40,40]` lattices and hundreds of thousands of aggregate strip triangles. A 2D boundary/seam representation may be much cheaper, but requires geometry-domain review.
5. Keep camera-control work separate. Current `effective_boom_length = boom_length * 10^(-scale_zoom_log10)`, while `rebase_scale` separately rescales the position offset. The explicit `boom_length` field therefore is not itself the current effective camera distance. The user has confirmed the boom control should remain the actual scale-local camera distance across wheel-driven scale changes; no camera behavior was changed here.

## Exact analytic cube surface path (supersedes prior cube triangle counts)

`LocalImplicitShape` now has an optional exact-region extraction hook. The prepared `RootCellBox` chart implements it by clipping its six analytic planes to the requested local region and assigning a plane on a chart boundary to only one side. Shapes without exact geometry continue through the existing sampled-SDF path. This keeps the optimization attached to a shape that can prove the exact surface, rather than reducing sampling resolution or adding a cube-specific renderer shortcut.

The two cube scenarios were run across S+35…S−35 with the shared RustRover toolchain and target cache. The grid-misaligned cube emitted **148 base triangles + 144 transition triangles = 292** at S−35; the aligned cube emitted **156 + 150 = 306**. The old misaligned S−35 path emitted 53,344 base and 515,300 transition triangles. Thus the active deep cube path now submits roughly **1,950× fewer source triangles** in this probe. Both profiles' cold sibling-cell preparation/observation samples were about 0.5–0.7 ms combined at S−35, and stable cached observation was about 0.26–0.27 ms. These are CPU-only dev-profile probes, not application frame-time claims.

The corrected workbench probe now measures the actual triangle count returned by the generated deep snapshot instead of a stale hard-coded 336,545-triangle estimate. With the misaligned cube it reported 1,704 triangles/533 edges through `surfaces::draw`, about **0.33 ms warm composition**, and about **0.005 ms** for the synthetic CPU mesh-build at 290 source triangles. Changed wheel-morph composition samples were about **0.34–0.48 ms** after the first cold packet. These numbers say the exact cube path no longer feeds the renderer hundreds of thousands of triangles; they do not measure asset upload, frame scheduling, or GPU time.

The exact path has focused tests for outward face winding and single ownership of a face on a chart boundary. It has not been visually checked in the interactive workbench. The remaining GUI acceptance check is to inspect both aligned and misaligned cubes through multiple scale changes and pan/rotation, looking for missing faces, cracks, or geometry popping. No claim is made here that every implicit shape or the complete app now meets the user's performance target.
