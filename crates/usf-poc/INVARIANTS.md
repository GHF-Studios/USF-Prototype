# POC invariants

- One `PocUniverseDefinition` selects one authored startup scenario. The
  current scenarios are Empty Universe and Cube.
- A logical `Phenomenon` is its own ECS entity. Each address-local
  `PhenomenonModel` is another entity that points back to its owner.
- The address ladder spans S+35 through S−35, but the resident path stops at
  the active scale plus one finer buffer model. Every resident model keeps
  its complete ancestor path and structured `ScalePathAddress`; unobserved
  finer descendants are not materialized.
- Cube content selects one root-cell unit-box description and a local sample
  density. The description is shared by every model; content does not provide
  a separate mesh per scale.
- The POC evaluates that description from the full address path and bounded
  local coordinates. It extracts each requested model's local isosurface and
  clips the result to that model's unit chart. Local sampling resolution is
  independent from spatial scale.
- The observer's valid address path is independent of the finite shape's
  geometry bounds. A scale-local model outside those bounds is an empty
  realization; it must not panic or fabricate geometry.
- Composite presentation removes the exact child volume from its parent's
  surface in parent-chart coordinates. Polygon intersections do not depend on
  parent vertices landing on the aperture boundary, and parent surface outside
  the child region remains.
- Requested local meshes are cached by complete address. Shape evaluation
  does not construct a global cross-scale float coordinate.
- Deep view projection precision and visible seam quality remain unverified
  until the workbench is inspected interactively.
- No permanent test suite is added for this proof. Compile checks validate
  integration; interactive visual acceptance remains necessary.
