# POC scale-local fractal proof invariants

- The only authored Universe is `POC.universe.rs`. Its homogeneous Phenomenon
  collection is a `Vec<PhenomenonDefinition>`; this proof validates exactly one
  logical identity, Aster. `MengerSponge.geometry.rs` supplies a geometry
  choice independently of that identity; `Cube.geometry.rs` remains a plain
  cube choice. Content uses typed Core scale and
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
  enumeration of sibling ECS entities or a full subdivision tree. Fractal
  subdivision is represented by mesh geometry, not one ECS entity per cell.
- The authored S+35 geometry has a one-unit cubic envelope centered at
  `[0.5; 3]`, with half extent `0.5`; its initial anchor is
  `[0.1, 0.2, 0.3]`.
  Root bounds are positive, finite, contained in the unit root cell, and
  contain the observer anchor. Every descent chooses a child from that anchor,
  clips the current envelope to the child cell, and rebases the intersection
  and anchor into finer local coordinates. The envelope may contain holes;
  it does not assert that every point is occupied.
- The decimal Menger shape removes a child cell when at least two of its three
  digits match the authored central pair `[4, 5]`. The rule recurs in every
  retained cell. Its first local subdivision has 896 retained cells. Any
  addressed model whose ancestry enters a removed cell has an empty surface;
  it does not restart the fractal in that hole. The default `[1, 2, 3]`
  first cell followed by `[0, 0, 0]` cells is retained through the full 71-scale path.
- Each scale-local surface is a finite one-subdivision approximation generated
  in that model's bounded chart. The selected child is one retained subvolume
  of the parent shape; its local mesh shows the next recursive detail. This is
  not a simultaneous all-level mesh or a composite renderer.
- Navigation is scale-local. `SetAnchor` must remain in the selected local
  geometry envelope; a valid position may lie in a fractal hole and therefore
  yield an empty surface at finer scales. Change a coarser scale to select a
  different coarser cell.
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
  presentation choices; POC src owns procedural geometry evaluation, variable
  indexed meshes, ECS components, clipping, address traversal, parent links,
  and entity creation. No registry, model-factory trait, source generation,
  renderer, or permanent test suite is introduced for this proof.
