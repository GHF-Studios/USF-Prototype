# POC Math Framework Implementation

## Goal

Turn `usf-poc/src/math/` into one coherent, math-owned authoring surface with
useful non-geometry operations and clear separation between mathematical
structures and content-owned physical meaning. Keep this pass grounded in
existing POC consumers and avoid empty framework scaffolding.

## Agreed design

- The math module owns its public vector, point, matrix, and transform types;
  backend types do not leak through the API.
- Mathematical point/vector distinctions and coordinate transforms belong in
  math. Physical roles, units, and laws belong in `usf-content/`.
- `src/spacetime.rs` remains the POC chart/kinematics contract built on math
  primitives; scale-specific mappings remain authored content.
- Grow the inventory as a coverage map, not an instruction to implement every
  candidate area immediately.
- Do not add tests unless a named, costly invariant requires them. Use scoped
  formatting and compile verification.

## Tasks

1. **Introduce mathematical point and vector contracts.** Add a `Point3` with
   point-safe operations (translation by vectors and point differences), and
   make the existing generic vector type's operations explicit and complete.
   Use points for geometric centers, mesh vertices, bounds, and local/canonical
   coordinate positions. Keep velocities, tangents, and accelerations as
   vectors. Do not assign units or physical meaning in math.
2. **Add reusable linear and affine maps.** Put basis/matrix operations under
   linear algebra, and provide an affine map that distinguishes point mapping
   from vector mapping. Migrate the current basis and rotation uses without
   making a second scale-relation policy in math.
3. **Add the numerical operations already repeated in content.** Provide
   interpolation for scalar/vector/point values and a bounded bisection
   routine. Route related-scale procedure interpolation and the Kepler scalar
   solve through these utilities; leave identity matching, equation choice,
   bracket choice, tolerances, and domain errors with their current owners.
4. **Reuse spatial query code where semantics match.** Add squared distance
   from a point to an AABB and use it in the spherical-mass acceleration
   index. Deduplicate the oriented-rectangle/box support test without hiding
   their different validity rules.
5. **Update the math inventory and boundary records.** Record concrete
   implementations separately from candidates in the design doc, the Living
   Research Map, and `docs/usf-todo.md`. Do not claim a complete math standard
   library or move any physical law.
6. **Verify and checkpoint.** Apply rustfmt only to changed Rust files and run
   `cargo check --locked --workspace -j 2`. Do not run or add tests. Commit each
   coherent implementation slice and push when the remote is available.

## Review focus

- No point+point arithmetic or translation of a vector by an affine offset.
- Coordinate mappings and geometry preserve their current intended directions
  and chart meanings after the type distinction.
- Math utilities return a clear failure for invalid/non-bracketed/non-finite
  root-finding inputs; content retains its own physical-domain failures.
- The mass index's AABB distance is mathematically equivalent to its previous
  point-to-cube calculation.
- Inventory claims name concrete call sites and do not imply candidate areas
  are implemented.
