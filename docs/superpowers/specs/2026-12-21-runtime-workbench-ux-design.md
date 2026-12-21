# Runtime Workbench UX Redesign

## Intent

Make the runtime workbench feel like one coherent inspection and simulation tool. A user should be able to find a thing, understand it in context, inspect its details, and act on it without controls jumping between global and page-specific areas. Repair the visibly blank Universe workspace as the first concrete defect.

## Goals

- Establish a consistent browse, view, inspect layout across Universe, Scales, Fields, Phenomena, and Semantic State.
- Keep simulation transport and global run status in persistent app chrome.
- Put camera, probe, representation, and selection-dependent controls beside the view or data they affect.
- Make selection state visible and predictable, including multi-selection in collections where group actions make sense.
- Provide direct per-item actions and discoverable contextual actions without permanently spending space on unused controls.
- Preserve the boundary: this is runtime workbench UI; Core and POC semantics stay owned by their existing crates unless a real missing runtime contract blocks a user-visible capability.
- Validate the result in a running desktop window at the normal size and a constrained size.

## Non-goals

- A broad Core or POC redesign.
- A generic plug-in/docking framework or a user-configurable IDE shell.
- Inventing bulk operations where the current data has no meaningful group action.
- Treating every inspectable value as editable or exposing false ontology through UI labels.

## Approaches

1. **Unify the workbench grammar first — selected.** Keep app navigation and simulation transport persistent. Give every workspace the same flexible browse/view/inspect structure, with page-specific content and actions. Fix Universe within that structure, then migrate the other pages. This directly addresses the shared cause of duplication and confusion.
2. **Patch Universe first, then align pages independently.** This could make the first screen usable sooner, but would leave parallel layout conventions and repeated controls in place longer.

The first approach was selected by the user on 21 December 2026.

## Proposed structure

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ Workbench · Run/Pause · Step · Reset · simulation time / status          │
├───────────────┬──────────────────┬──────────────────────────┬─────────────┤
│ Workspaces    │ Browse / select  │ Main view                │ Inspector   │
│               │ page contents    │ viewport, table, or map  │ for current │
│ Universe      │                  │ with local view controls │ selection   │
│ Scales        │ filter, counts,  │                          │ and actions │
│ Fields        │ row actions      │                          │             │
│ Phenomena     │                  │                          │             │
│ Semantic      │                  │                          │             │
└───────────────┴──────────────────┴──────────────────────────┴─────────────┘
```

The page-specific browse pane and inspector are collapsible/resizable. On a constrained window they become drawers or tabs so the main view keeps useful space; they do not become several vertically stacked mini-pages. If nothing is selected, the inspector shows a short orientation or an empty state. A page may omit a pane when it adds no value, while retaining the same interaction vocabulary.

### Page roles

- **Universe:** the selectable Phenomena/mass collection and scale context, a large configurable world view, and the selected Phenomenon's identity, state, and supported actions. Camera, world observation point, field probes, and visible layers stay with this workspace and are grouped by purpose.
- **Scales:** a browsable scale collection and a coherent selected-scale view of what the current snapshot actually exposes. Selecting a scale updates the shared observation scale; the UI states when a field has no value at that scale.
- **Fields:** a field/source browser, a central representation view, and an inspector for the chosen field/address/sample. Sample-lattice settings live under the view's sampling controls.
- **Phenomena:** a filterable hierarchy, a spatial manifestation view, and selected-item details. Hierarchy records remain distinct from current manifestations and associations.
- **Semantic State:** an orbital/classification view and its related state and live controls together. Missing classification is explained in the page, not hidden in a global gravity box.

## Selection and actions

Selection is workbench state, not Core ontology. Use one clear selected state per page, with multi-select in lists where the displayed records support group actions. Ctrl/Cmd toggles items; Shift selects a contiguous range in ordered lists; Escape clears selection. The interface displays selection count and exposes only actions valid for the selected item set. Row actions are directly visible on hover/focus or in a consistent overflow menu. Permanent POC Phenomena remain protected by the POC; unavailable actions are disabled with a brief reason.

The initial implementation should support meaningful, non-destructive shared group actions (for example focus/inspect selected items and show/hide selected visualization instances) before introducing removal or other state-changing bulk operations. Scale selection remains single-select unless a genuine comparison action is defined. No generic group action is added merely to make multi-select appear functional.

## Visual and interaction rules

- One clear primary action per region; secondary controls sit in compact toolbars, menus, or collapsed advanced sections.
- Use consistent labels, spacing, row heights, selected/focused states, and empty/error/loading states across pages.
- Reserve color for stable meaning (selection, object/data type, warning/error) and provide labels/legend where color encodes type.
- Keep high-frequency controls visible; move detailed camera, sampling, and representation parameters into named local popovers/sections.
- Every viewport has a visible minimum size and an explicit fallback/error state. A provider or draw failure must not look like a valid empty universe.
- Preserve existing 2D/3D view modes, world-space grids and samples, live state editing, and field-derived vector data.

## Universe defect investigation

The user reports a blank canvas with masses missing. The native executable was launched and captured: the workbench chrome and active Grid, PointMasses, and computed-vector controls are visible, the observation inspector is populated, but the center canvas is uniformly blank and shows no mass markers, grid, map annotations, or error text. Source state confirms the POC snapshot defines two masses at Scale 0 and the default view contains visible Grid, PointMasses, ComputedVectors, and Trajectories instances. Existing unit coverage validates provider and renderer pieces, but not the full initial `WorkbenchApp::ui` layout. The first implementation step must measure and fix the real canvas allocation/rendering path, and add a regression check around startup layout/render output; do not assume camera zoom alone explains the blank view.

## Boundaries and implementation order

1. Diagnose and fix the blank Universe canvas; make the viewport occupy the available central area and report invalid/empty render data visibly.
2. Replace the always-on global observation inspector with global transport/status plus workspace-owned context, and establish shared pane/toolbar primitives.
3. Migrate Universe and Phenomena to the shared selection, hierarchy, viewport, and inspector semantics.
4. Migrate Fields, Scales, and Semantic State; remove duplicate controls and add supported direct and group actions.
5. Review the complete app at normal and constrained sizes, then refine type/selection color, density, labels, and keyboard behavior.

Core and POC changes are allowed only where the current public runtime contract demonstrably cannot express a required supported interaction; any such contract change must stay small, be justified by an existing use case, and be recorded separately from workbench presentation code.

## Validation

- Unit tests for shared selection behavior, responsive pane allocation, and view-state isolation.
- Runtime smoke checks: initial Universe shows both masses and world grid; layer toggles affect the correct layers; selection updates the inspector; supported edits apply and rejected edits are visible; Run/Step/Reset remain usable; each other workspace has the same navigation and inspector grammar.
- Visual inspection at the default window size and a constrained window size; verify that no page becomes a narrow, deeply stacked scroll column.
- Run only targeted formatting and package/workspace checks relevant to changed crates. Record any environment limitations and preserve unrelated existing test failures.
