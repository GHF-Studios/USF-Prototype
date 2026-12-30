# POC Math Framework Design

## Intent

Give POC authors a substantial, reusable mathematical toolkit under one
cohesive `usf-poc/src/math/` home. Geometry is one domain in that toolkit,
not the identity of the toolkit. Authors should be able to express concepts
using meaningful mathematical structures and reusable algorithms, then assign
physical meaning and behavior in focused `usf-content/` modules.

## Goals

- Organize reusable mathematics by mathematical responsibility inside the
  existing `src/math/` module tree.
- Cover both structures and operations: values, mappings, predicates,
  algorithms, numerical methods, and spatial/discrete data structures.
- Keep mathematical distinctions explicit where they matter: point versus
  vector, domain versus codomain, coordinate frame, dimensional quantity,
  transformation, approximation, and validity.
- Keep content-authored physical interpretation downstream. A generic vector
  can be interpreted as a position, velocity, field value, or another physical
  quantity by content; `src/math/` does not choose that role or its law.
- Grow the inventory from the POC's concrete needs, while recording broader
  candidate areas so geometry does not become the only visible math domain.
- Keep `usf-core`, Bevy hosting, and workbench rendering independent of this
  POC-local math implementation.

## Non-goals

- Build an exhaustive replacement for Rust's numeric ecosystem in one pass.
- Add one crate per mathematical domain or expose a new external library API.
- Put gravity, mass, orbit, collision, temperature, or other physical laws in
  the reusable math layer.
- Add empty module shells or generic abstractions without a concrete use.
- Make workbench projection or visualization policy part of math.
- Claim that the current Cube, Sphere, or H³ slice proves the complete
  framework.

## Approaches considered

1. **Continue geometry-only.** This keeps the current slice small but does not
   meet the requested breadth; rejected as the overall direction.
2. **Split each area into a separate crate.** This advertises boundaries before
   there are independent consumers and burdens authors with package wiring;
   rejected for this repository.
3. **One cohesive math module with focused submodules.** Keep one source-side
   home and split it internally by responsibility. Record a broad inventory,
   then implement useful pieces against content/runtime needs. This matches the
   requested structure and is the selected approach.

## Inventory and current evidence

The inventory is a coverage map, not an instruction to implement every area
immediately. A module advances from candidate to implementation when a
concrete content or POC-runtime use establishes its API.

| Area | Candidate concepts | Current evidence / status |
| --- | --- | --- |
| Scalar and numeric foundations | finite values, intervals, tolerances, interpolation, stable scalar operations | Mostly standard scalar operations are currently inlined; define shared contracts only from repeated needs. |
| Linear algebra | vectors, matrices, linear maps, basis, decomposition | `Vec2`, `Vec3`, and `Basis3` exist; matrices and general maps do not. |
| Mathematical coordinate structures | points, vectors, frames, affine/rigid transforms, coordinate maps | `Basis3` and H³ point/tangent types exist; the broad Euclidean frame/transform surface is incomplete. |
| Measurement and dimensions | dimension vectors, unit scales, typed ratios/quantities, conversion rules | Scale and spacetime content have authored conversions; there is no shared dimensional quantity layer yet. |
| Geometry | primitives, bounds, predicates, intersections, meshes, tessellation, subdivisions | Cuboid, sphere, oriented regions, planes/frusta, mesh data, and cube-surface subdivision exist. |
| Metric and topology | metrics, distance, geodesics, manifolds, connected regions and mappings | H³ has a focused manifold implementation; topology and cross-domain mappings are research-level. |
| Change and numerical analysis | derivatives, finite differences, interpolation, integration, ODE methods, root finding | Time mappings and gravity integrators exist in POC content; reusable numerical-method ownership is not established. |
| Discrete structures and partitioning | ranges, grids, addresses, trees, graphs, sparse/dense layouts, combinatorics | Cube surface addresses and a gravity-specific mass index exist; reusable structures remain sparse. |
| Functions and Fields | procedural composition, evaluation, aggregation, sampling, approximation and error bounds | Core Field exposes sampling and typed procedure access; POC supplies the laws and structures. Reusable adapters/algorithms remain open. |
| Statistics and stochastic methods | distributions, noise, estimation, sampling, uncertainty | No current implementation; future candidate area, not an immediate dependency. |

## Boundary rules

- `src/math/` owns mathematically reusable concepts and algorithms. Its
  submodules are organized by responsibility rather than by the current demo.
- Public vector, point, matrix, and transform types are owned by this math
  module. They do not re-export a backend's concrete types. A backend may be
  used internally or through explicit conversions later, but it does not set
  this authoring API's shape or layout contract.
- `usf-content/` owns authored domain types and physical interpretation. It
  may wrap or compose mathematical values to state that a vector is a
  position, that a scalar is density, or that a mapping represents a gravity
  model's coordinates.
- Mathematical point/vector/frame distinctions belong in the framework.
  `Point3 - Point3` yields a vector, and points do not add to points;
  transforms apply translation to points but not vectors. These are geometric
  rules, not physical roles. Content can wrap a `Point3` as a physical
  `Position`, and a vector as a physical `Velocity`, with units and laws kept
  in content.
- `src/spacetime.rs` remains the POC's chart-and-kinematics integration
  contract. It uses math-owned coordinate values and transforms; it does not
  become a second generic math framework or move authored scale laws out of
  content.
- A numerical structure such as a tree is general math only if its behavior is
  independent of one physical Field. A mass-specific tree or gravity
  approximation stays with its authored Field/Kernel.
- Rendering, residency, view demand, and camera policy remain outside math.
- `usf-core` remains independent of `usf-poc::math`. A future shared package
  requires actual consumers and a package-boundary review.

## Initial implementation sequence

1. Audit the existing math and duplicated POC calculations against this
   inventory; correct the inventory's status labels and identify only
   recurring, meaningful gaps.
2. Make point/vector distinction and linear/affine mapping concrete in the
   geometry and coordinate code that already needs them.
3. Extract only reusable numerical operations with current callers, beginning
   with interpolation and bracketed scalar root finding; keep the Kepler
   equation and its physical/domain validation in content.
4. Reuse shared spatial queries in the existing Field acceleration structure
   where their inputs and semantics match.
5. Keep the Living Research Map and `usf-todo.md` explicit about what exists,
   what is proven by use, and what remains a candidate.

## Acceptance

- The math inventory includes reusable values, semantic mathematical
  structures, and algorithms beyond geometry.
- Existing and added math submodules have distinct, readable responsibilities
  under one `src/math/` home.
- Content consumes the math-owned point/vector/transform and numerical APIs
  outside shape description, while physical equations and scale policy remain
  content or POC-runtime responsibilities.
- No physical laws move into reusable math, and no display/residency policy
  becomes math-owned.
- The workspace compiles. Automated tests are added only for a named invariant
  whose failure would be costly and whose contract is documented.
