# Runtime Contract Boundaries Design

## Intent

Remove `usf-runtime-api` as a standalone crate and make the package structure
match the actual ownership of Universe lifecycle, Bevy hosting, and workbench
presentation. Keep the POC's authored simulation behavior out of the app.

## Goals

- Put backend-neutral `UniverseDefinition` and `UniverseState` lifecycle
  contracts in `usf-core`.
- Put runtime observation, Field sampling, and content mutation exchange in
  the existing `usf-bevy-host` integration crate, which both POC and workbench
  already need to cross.
- Extract the substantial eframe UI into `usf-runtime-workbench-ui`.
- Leave `usf-runtime-workbench` as the application composition root.
- Keep `usf-poc` independent of workbench UI types and dependencies.

## Non-goals

- Redesign snapshots, runtime commands, Field semantics, or the UI itself.
- Add a new general registry, reflection layer, or serialization format.
- Add tests. Preserve the user's high bar for authored tests; use focused
  compilation and source inspection for this boundary move.
- Modify unrelated local work or stage/commit changes.

## Approaches considered

1. Move the entire current runtime API into Core. Rejected because its owned
   snapshots, `InspectableValue`, selection context, and commands describe a
   tool exchange protocol rather than fundamental USF semantics.
2. Keep the separate `usf-runtime-api` crate. Rejected because the repo has an
   existing integration host that already sits between POC runtime content and
   the workbench, and the extra crate currently carries no independent backend.
3. Split by responsibility — selected. Core owns definition and state
   lifecycle; `usf-bevy-host` owns runtime host interaction; the UI crate owns
   eframe presentation; the app composes the POC and UI. This removes the
   redundant package without making POC depend on UI.

## Calls

- `UniverseDefinition` uses an associated concrete state type. The app can
  instantiate the POC concretely and erase it only at the host interaction
  boundary. This keeps Core object-safe concerns out of the model.
- Core state lifecycle includes `step` and `reset`, not UI observation or
  edit commands.
- POC scale traversal remains content/host composition data; Core does not
  impose an ordered scale list on every definition.
- Runtime DTOs retain their current semantics in this pass and move into a
  clearly named module of `usf-bevy-host`.
- The new UI crate is justified by the existing large eframe module tree. The
  app remains the concrete POC composition root and has no eframe or host
  dependency; the UI crate accepts state through a generic host-interaction
  bound.

## Acceptance

- There is no `usf-runtime-api` workspace member or dependency.
- Core lifecycle contracts are small and contain no UI exchange DTOs.
- POC implements Core lifecycle and host interaction contracts without
  depending on the UI crate.
- `usf-runtime-workbench-ui` contains the eframe UI; the app contains startup
  and composition only.
- Workspace compilation and formatting checks succeed; no tests are added.
