# Core and tooling ownership boundaries

## Decision

`usf-core` is the USF language and semantic contract crate. Compile-time Rust graph
composition is tooling and leaves `usf-core`. Runtime host contracts and their
generic inspection/edit exchange protocol also leave `usf-core`; they live in a
small integration crate used by both content and its host. The POC remains a
content library. The runtime workbench UI is a library that depends on the
shared contracts and Core, while the named `usf-runtime-workbench` binary is a
small composition root that statically selects the POC.

## Ownership

- `usf-core`: Phenomenon identity, Field access, and authored definition inventory.
- `usf-rust-composition-graph`: authored Rust unit/catalog/graph validation and
  Rust-call generation. No dependency on USF, Bevy, POC, or egui.
- `usf-runtime-workbench-api`: definition/state host lifecycle and generic snapshot,
  query, and state-command exchange. It depends on Core, not POC or UI.
- `usf-poc`: concrete gravity content, Bevy integration, and its own graph
  build adapter.
- `usf-runtime-workbench-ui`: UI and visualization implementation. It uses
  Core plus runtime contracts; its POC dependency is test-only.
- `usf-runtime-workbench`: binary composition root linking the UI and POC.
- `usf-comptime-workbench`: graph editor using the tooling graph crate; it
  does not depend on POC content.

## Invariants

- Core does not contain callable Rust-path graph metadata or code generation.
- Runtime transport and UI projection are visibly outside Core and POC.
- Neither reusable workbench UI nor composition-graph logic depends on the
  POC. The runtime binary is the sole runtime composition point for the POC.
- The runtime API uses Core IDs and DefinitionInventory without owning POC
  policy or UI rendering types.
- Existing runtime behavior and graph validation/code generation remain
  unchanged by the ownership move.

## Consequence

The comptime workbench necessarily depends on the graph tooling crate in
addition to its UI dependencies; it cannot remain literally Core-only while
editing a graph language that is explicitly outside Core. The runtime UI
library depends on `usf-core` and `usf-runtime-workbench-api`; the binary composes that UI with
the POC. This makes the dependency direction visible instead of hiding the
integration protocol in Core or importing POC content throughout the UI.
