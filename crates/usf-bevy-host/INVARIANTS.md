# Bevy host invariants

This crate owns the Bevy `App`, `World`, schedules, hosted typed participants,
and the runtime interaction boundary exposed to applications. It does not
own POC physics, authored content policy, or UI presentation.

- `RuntimeAccess` extends Core's `UniverseState` lifecycle with observation,
  Field sampling, and content-validated mutation requests.
- The host interaction DTOs are transport values. Their existence does not
  grant the host authority to interpret POC commands or derive simulation
  state.
- The content implementation validates and applies commands, produces
  observations, and returns outcomes. The host contract standardizes how an
  application asks for those operations.
- `UniverseDefinition` and `UniverseState` remain in Core and do not mention
  Bevy. A definition's concrete state can use this host without making Bevy a
  foundational Core dependency.
- The runtime workbench UI depends on this contract for display and input; it
  does not own state transitions or POC-specific algorithms.

The contract currently serves the in-repository runtime workbench and POC.
This is not evidence of an independent backend or a general reflection system.
