# Multi-scale gravity implementation sequence

**Implementation checkpoint, 28 December 2026:** stages 1 and 3 have a
bounded implementation; stage 2 is partial. The nested Earth–Moon POC now
uses a quadratic monotone local clock, exact mapped local substep durations,
and a fixed authored Euclidean orientation basis, with candidates still
published at one canonical endpoint. It does **not** implement the plan's
nonlinear spatial chart or full cross-scale acceleration chain rule. The H³
Field/Kernel remains a separate standalone experiment. The evidence and
remaining requirements are tracked in the [Living Research Map](../../USF-Living-Research-Map.md)
and [`usf-todo.md`](../../usf-todo.md); this checkpoint is not completion of
the non-Euclidean multi-scale goal.

## Stage 1 — establish vocabulary and authored domains

- Add POC-owned types for scale-domain identity, hierarchy relation, local
  spacetime chart, and explicit simulation epoch.
- Keep hierarchy, spatial chart, time map, units, and integrator cadence as
  separate fields. Avoid modifying Core until a second content example needs
  the same behavior.
- Add an Earth–Moon nested scenario as a separate authored scenario, leaving
  the default two-mass and existing Solar System scenarios intact.
- Record the chart's exact transform and its position/velocity/acceleration
  chain rules in module documentation.

## Stage 2 — implement one coupled transition

- Materialize a parent aggregate and child Earth/Moon state with explicit
  relation and shared canonical epoch.
- Compute aggregate properties from child accepted state.
- Evolve the parent with the aggregate once; evolve the child with mutual
  gravity plus differential external acceleration from the parent domain.
- Prepare all candidate representations before writing. Reject invalid
  mappings or inconsistent aggregates before the first accepted write.
- Add one scale-local time mapping with bounded ratio and one nonlinear
  invertible spatial chart. Transform derivatives correctly.

## Stage 3 — make runtime exchange truthful

- Carry scale membership, chart/frame identity, and mapped epoch in the Core
  observation DTOs using backend-neutral identifiers and values.
- Project actual scale-local Phenomena, Semantic State, Fields, and trajectories
  from the POC; remove any Scale 0 fallthrough from the new scenario path.
- Keep workbench controls downstream. Show hierarchy and time/frame context
  only when the observation includes it; do not make the viewport authoritative.

## Stage 4 — review and verification

- Re-read the Living Research Map and USF changeset checklist against the
  implementation; update both with current evidence and explicit limits.
- Run formatting and locked workspace checks, plus targeted scenario execution
  through the existing public POC/app path. Do not add a test suite by default;
  document any invariant with a focused executable check only if it protects a
  real failure mode.
- Measure paused observation and active transition costs separately for the
  nested scenario. Record hardware, build mode, workload, and method.
- Review code ownership, module size, POC/Core boundaries, and source diffs.
- Commit and push the feature branch when the branch is coherent and remote
  access is available.

## Stop conditions

- Do not claim physical curvature, relativistic time dilation, or GR from a
  coordinate chart / authored time map.
- Do not mix the parent aggregate with its child masses in one gravity source
  set.
- Do not expose a scale selector that changes only the UI while observations
  still come from another domain.
- If a correct coupled multi-scale transition cannot be completed, preserve a
  coherent, compiling stage and document the exact remaining integration gap
  instead of shipping a misleading partial multi-scale label.
