# POC cube proof invariants

- The only authored Universe is `POC.universe.rs`. Its homogeneous Phenomenon
  collection is a `Vec<PhenomenonDefinition>`; this proof validates exactly one
  logical identity, Aster. `Cube.geometry.rs` supplies
  geometry independently of that identity. Content uses typed Core scale and
  position values and POC geometry values; it never names address traversal or
  ECS installation. Ordinary `#[path]` modules preserve source locations.
- `PocPlugins` validates and installs that Universe before the first step.
  The group composes model installation and runtime navigation. The sole runtime
  system executes in `Update`; no artificial inter-system ordering is needed.
  Plugin insertion order does not determine execution order.
- One selected path has exactly 71 model entities, root S+35 through S−35.
  All carry the same PhenomenonId. Each visited scale-path address receives a
  distinct RealizationId, retained in a local address-to-ID map for the lifetime
  of this installed Universe. Revisiting an address restores that ID, even if
  its old ECS entity was evicted; different addresses never reuse an ID.
  Reset starts a fresh installation and its identity allocation scope.
  Each non-root model's parent is the previous scale's entity. There is no
  enumeration of sibling cells or a full subdivision tree.
- The authored S+35 cube is one local unit per side, centered at `[0.5; 3]`,
  with half extent `0.5`; its initial anchor is strictly interior.
  Root physical bounds are positive, finite, contained in the unit root cell,
  and contain the observer anchor. Every descent chooses a child from that
  anchor, intersects the current physical subvolume with that cell, then
  rebases the intersection and anchor into finer local coordinates. This is
  a subvolume of the same featureless solid, never a new independent cube or
  recursively authored geometry. The extent is not set from cell size.
- Mesh faces describe the closed local subvolume for inspection. Face flags
  distinguish original physical exterior from artificial cell cuts, in order
  −X,+X,−Y,+Y,−Z,+Z. Internal cuts do not become physical cube surfaces.
- Navigation is scale-local. `SetAnchor` must remain in the selected local
  solid subvolume; change a coarser scale to select a different coarser cell.
  Rebuilding preserves the selected prefix, changes its observation anchors
  via inverse rebase, clamped to each ancestor's physical half-open bounds so
  rounding cannot place an anchor on an excluded physical maximum. It then
  materializes only its finer tail. Equal addresses
  retain ECS entities; changed addresses get new entities. Logical identity
  remains unchanged. Floating-point approximations inherit Core's limits.
- The ECS world is authoritative. `PocView` is an owned read-only projection;
  it stores no competing state. Selecting scale changes view context only.
  A step or an accepted anchor update executes the same update schedule; this
  proof has no physical dynamics, update counter, or random seed state. The
  generic Core instantiate method accepts but ignores its seed parameter.
  Rejected commands change nothing. Reset reinstalls the authored initial state.
- The workbench consumes typed observations/commands downstream. It owns
  presentation choices; POC src owns geometry projection, ECS components,
  clipping, address traversal, parent links, and entity creation. No registry,
  model-factory trait, source generation, renderer, or permanent test suite is
  introduced for this single cube consumer.
