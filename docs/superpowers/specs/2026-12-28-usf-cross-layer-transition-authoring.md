# USF Cross-Layer Transition and Authoring Design

**Status:** Owner-directed implementation in progress. The three-layer distinctions and the need to carry rich authored creation across affected layers are agreed; details below remain POC-specific unless promoted by later evidence.

## Problem

The POC has separate Phenomenon-, Semantic-State-, and Field-originating paths, but their preparation is hand-wired. Startup now classifies Mass Field procedures into `SphericalMass` and then materializes PointMass Phenomena; the two default procedures are supplied by explicit `SphericalMassCreation` inputs that also carry the authored Phenomenon names. Runtime Phenomenon creation prepares Semantic-State and Field changes. Orbital Semantic-State edits prepare physical state and Field changes. Only the last publication boundary is shared.

## Proposed model

The three layers remain distinct domains with distinct state. A simulation change may originate in any one of them. Content interprets that origin and prepares the changes it can justify in the other layers. An explicit rich creation (for example, a named spherical mass) supplies enough authored information to initialize its Phenomenon manifestation, Semantic State, and Field contribution together. An inferred Field-originating change only produces higher-layer state when a classifier has sufficient evidence; it does not invent canonical identity or a human name from physical values.

Source-specific authoring APIs remain distinct because their meanings and available information differ. A POC-authored influence or creation may package a causal input with typed manifestations in multiple layers; the package does not collapse those layer states into one value. The POC composition owns the mappings, policy, and affected participants. They converge on one POC-owned prepared candidate and one publication boundary. This is not a universal Core cross-layer transaction or a single shared runtime object/state type.

## Transition outcomes

- A successful resolution prepares every affected participant and Field representation, checks identity and content-specific coherence, then publishes the candidate together.
- A valid classifier result saying “no longer supported” may accept Semantic-State decay and linked Phenomenon/Field removal.
- A required mechanism that cannot compute or validate its transition is an execution failure; it must not partially publish. The POC's existing requirement is to panic the application when required simulation work cannot be performed.
- No classifier may defer required classification across ticks in this POC. Unsupported domain state is an authored semantic outcome; a technical inability to perform required work is an application failure.

## Identity and names

Stable logical identity must survive the relation among a Phenomenon, its accepted Semantic State, and any linked Field contribution. Names belong to authored Phenomenon metadata, not to the scalar/vector sampling result or a disposable Field-population step. The POC stores names on Phenomenon components and projects those authored values. A Field-originating procedure may materialize an unnamed or content-generically named Phenomenon, but an author-supplied canonical name must travel explicitly with the originating change. The workbench only displays that content-provided label. The current POC deliberately allocates a logical `PhenomenonId` with each `MassContribution`, before requiring a live entity. Classification and any later manifestation use that identity; the Field still does not contain a Phenomenon. Distinct contribution IDs and an explicit general relation remain open for content that needs independent or many-to-many lifetimes.

## Scenario consequence

A development scenario is a POC-authored starting composition, not a Core ontology type and not a sequence of UI spawn commands. It must be able to express explicit rich object creation and Field-only starting state as separate typed categories. Loading a scenario constructs and validates a candidate Universe State before replacing the active run; reset restores the active scenario. The first catalog is native Rust, which is type-safe and matches the current content modules. The external data format remains deferred until the 36-body table demonstrates that Rust authoring is insufficient; an external format would need a stable schema and explicit rules for referring to executable content. Arbitrary startup scripts are not part of this proposal.

Implementation checkpoint: `PocScenario` catalogs the two-mass demonstration and Solar System. The generic workbench picker receives only names, descriptions, and state factories. It replaces the running state only after the factory has built the new POC definition and state, resets transient workbench selection, and frames the newly loaded scenario. A headless runtime probe installed 36 named bodies, advanced one N-body tick, and removed a starting body through the normal accepted transition; the picker has compiled but still needs interactive review.

The first object-model slice now makes the existing two-mass scene express the explicit rich-creation path and carry authored names through runtime observation. A separate Field-only path remains available to demonstrate inference. Initial membership is not permanence: the accepted transition can remove any Phenomenon and its linked Semantic State and Field procedure.

## Solar System acceptance scenario

The named Solar System is a required POC acceptance scenario, not an optional stretch example. It now exists in the same content-authored creation machinery rather than as a workbench-only fixture. The selected scope is 36 named bodies: Sun, eight planets, Earth's Moon, selected major moons, Pluto/Charon, four large main-belt asteroids, and three outer dwarf planets.

Its source data uses a same-epoch JPL Horizons Cartesian state set at JDTDB 2461406.5 (2027-01-01 00:00 TDB), SSB origin, ICRF/J2000 ecliptic frame, AU and AU/day. Target-specific ephemeris and physical-value provenance are recorded in `docs/usf-solar-system-scenario.md`. The committed Rust dataset is the startup snapshot and does not query the network at runtime. The body-specific ephemerides are not a single globally fitted solution. Planet-only GM values are used where moons are separate Phenomena, preventing explicit moon mass from being counted twice. Rounded mean distances and velocities are useful display/reference values, but are not used to initialize the interacting scenario.

Initial research points to [JPL Horizons](https://ssd.jpl.nasa.gov/horizons/manual.html) Vector Tables for same-epoch Cartesian positions and velocities, and JPL's [Planetary Physical Parameters](https://ssd.jpl.nasa.gov/planets/phys_par.html) and [Astrodynamic Parameters](https://ssd.jpl.nasa.gov/astro_par.html) for physical values and gravitational parameters. NASA's [Planet Compare](https://solarsystem.nasa.gov/planet-compare/) is a readable cross-check for the major bodies. Actual scenario values should be gathered and pinned when the Solar System implementation slice starts, because the epoch and chosen ephemeris solution are part of the authored data rather than timeless constants.

Solar-system extents and distances are a serious scale pressure, but a single Scale label does not itself mean equal physical size or limited numeric range. This scenario uses one POC Scale domain, AU and `f64`, while preserving the physical radius of each spherical mass. A headless probe verified installation and one real N-body tick; it does not prove long-term numerical accuracy. The scenario demonstrates neither nested scale hierarchy nor alternate local Field resolutions, and is not multiscale evidence.

Orbit classification must not replace the N-body evolution with fitted two-body geometry. Keep trajectory truth from the shared gravitational simulation. A pair may receive orbital Semantic State only while the content-authored classifier's evidence and perturbation policy support that interpretation; otherwise expose raw trajectories. Many-body classification is not solved by the present two-body classifier and must be designed against this scenario.

## Boundaries

- **USF Core:** remains ECS-independent and does not define scenarios, field acceleration trees, labels, or a universal cross-layer object.
- **USF POC:** owns the typed source-layer inputs, mappings, classification/materialization policy, and coherent prepared transition.
- **Spacetime Engine:** owns reusable spatial acceleration and numerical tools. The public Engine repository has no source tree available in this checkout, so the existing POC octree remains local prototype evidence until it can be extracted and validated against Engine code.
- **Runtime workbench:** selects/loads a development scenario and presents accepted names/state. It does not construct domain content or directly synchronize the three layers.

## Deliberately unresolved

- Whether a Semantic State authored as a starting condition is already accepted state or an initial proposal that must gain Field grounding.
- Which classes of Field-originated contributions can persist without a Semantic State/Phenomenon backing, and their exact lifetime.
- Whether cross-layer links are stored as explicit relations, shared stable identities, or both for a given content relation.
- The external scenario file format and whether it is needed before the initial Rust-authored scenario catalog is proven.
- The general Classifier interface beyond the POC's concrete per-procedure Mass classifier and two-body orbital classifier.
