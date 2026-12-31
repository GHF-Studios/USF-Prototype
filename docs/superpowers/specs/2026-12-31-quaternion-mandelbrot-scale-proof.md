# Deep-zoom fractal scale proof

## User-facing acceptance

Replace the radix-aligned Menger mesh that looks cloned at every scale with a visually distinguishable 3D fractal whose scale-local models are nested windows into one coherent object. Give the fractal a deliberately non-radix authored parameter-space extent (3.79 is the current candidate) and stable spatial color so a person can compare neighboring scales. Keep the existing S+35…S−35 hierarchy and bounded chart coordinates.

## Design

Use one quaternionic quadratic Mandelbrot 3D slice, explicitly named as a slice rather than a canonical 3D Mandelbrot. Its content selects the slice and the parameter-space mapping. The POC engine evaluates the set from `ScalePathAddress` plus a bounded local sample; it must not restart a similar-looking mesh at each scale or collapse the address to one root `f64`.

The geometry sampler extracts a finite surface approximation from the same evaluator in each local chart. Stable per-vertex color is generic presentation data on a mesh, copied through Core's geometry snapshot and rendered by the existing generic surface path. Color derives from the global addressed point / orbit result, not from local scale labels.

## Scope

- Retain the single authored POC Phenomenon and one selected nested address path.
- Retire the Menger-specific shape from the active proof.
- Add only the numerical precision, global evaluator, surface extraction, and generic color payload required to prove a non-cloned deep zoom.
- Add a reviewable selected-scale-plus-coarser-ancestors composite before the user inspects the branch. This is an anchored translucent overlay; aperture/stencil replacement, multi-region chunk loading, and screen-space mesh LOD remain later work.
- No permanent tests. Verify with workspace compilation/formatting and a temporary probe that checks deep-address distinction, finite bounded meshes, and nested point consistency.

## Risks

- A 70-step address must remain distinguishable beyond ordinary `f64` precision.
- The surface extraction is a bounded approximation, not an adaptive production fractal renderer. Composite mode currently overlays mapped ancestors without a parent aperture/stencil.
- A single path proves nested regional identity, not complete spatial coverage or chunk loading.
- The user must inspect the running workbench before visual acceptance can be claimed.
