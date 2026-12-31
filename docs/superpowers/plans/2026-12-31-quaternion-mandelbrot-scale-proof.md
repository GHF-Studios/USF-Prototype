# Implementation plan — deep-zoom fractal scale proof

1. Replace the Menger shape with a compact authored quaternionic-Mandelbrot-slice definition, including a non-radix spatial window and palette choice.
2. Add a POC evaluator that maps `(ScalePathAddress, bounded local sample)` into the root parameter domain without converting the whole path to `f64`; compute escape/orbit-trap values and deterministic color.
3. Extract a modest bounded surface from that evaluator for every scale-local model; keep meshes in bounded local chart coordinates.
4. Add optional generic per-vertex sRGBA to Core spatial geometry snapshots and thread it through the existing surface renderer, preserving default color for uncolored meshes and selection highlighting.
5. Add an anchored selected-scale-plus-coarser-ancestors composite using the existing realization relations; keep each transform step separate to preserve bounded chart precision. This is a translucent overlay, not aperture/stencil replacement.
6. Update POC content composition, invariants, the USF checklist, architecture-decision record, and living research map to describe the isosurface and composite evidence, including remaining limitations.
7. Run formatting and workspace compile checks. Use disposable probes for scale/projection behavior, remove them, and report that the running workbench still requires the user’s visual review.
