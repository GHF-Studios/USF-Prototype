# Scale-local Phenomena and ECS entities

Status: working architecture direction, 30 December 2026.

## Agreed model

- A Phenomenon is scale-local. A finer-scale subregion is a new Phenomenon,
  with its own `PhenomenonId`, and is part of a Phenomenon at the immediately
  coarser scale.
- The cross-scale “thing” is the structure of those scale-local Phenomena and
  their authored relationships. It is not one `PhenomenonId` repeated on every
  scale's entity.
- One scale-local Phenomenon maps to one ECS Entity. The Entity is its storage
  and participation point; `PhenomenonId` is its stable USF identity.
- Component instances belong to ECS entities. Component types may be reused
  across Phenomenon kinds, but values are attached to the individual entity.
  A content kind may declare a statically known component bundle/shape; this
  does not make component state live on the kind or on a cross-scale whole.
- Cross-scale containment is an explicit typed relation between Phenomenon
  entities. “Part of” must not be inferred from proximity, scale labels, or
  shared IDs.

## Current migration slice

The Cube POC previously represented one scale-local Cube Phenomenon using
three ECS entities: a `Phenomenon<Cube>` identity/name entity, a separate
`CubeRealization`/mesh entity, and accepted Semantic State. The identity and
realization entities described the same scale-local participant, so the first
two are being consolidated. The Cube Phenomenon entity now also carries its
per-entity scale-local geometry and mesh components.

Semantic State is a USF meaning, not a required ECS storage shape. It is the
semantic data/result in the model; the logic that creates, revises, or consumes
it belongs to authored classifiers, kernels, or other mechanisms. Authored
state may be an ordinary Rust value, a Component on a relevant entity, a
Resource, or an independently addressable entity when its identity and
relationships warrant that. The current Cube POC uses an accepted-state entity
as one implementation choice; that must not become a universal rule. The
subject, lifetime, authority, and relationships of each semantic state should
drive its storage choice. Its relation to Field procedures and materialized
Phenomena remains an explicit ontology question.

`RealizationId` is retained during this slice because observation, editing, and
selection APIs currently address Cube geometry through it. It must not be
interpreted as permission for multiple scale-local realizations to share one
Phenomenon identity. The next cleanup should either justify this ID as a
distinct authored identity or replace it with the local Phenomenon's identity.

## Scale-local numerical representation

The chart hierarchy is part of how the POC represents spatial reality in
digital form. A cosmic-sized extent cannot be represented faithfully by
pretending one ordinary local coordinate space covers it all. Each chart gives
its values a bounded local coordinate meaning; typed mappings relate regions
between charts. A finer chart is a more local numerical representation of a
bounded part of its parent, with room for detail that the coarser chart does
not encode. The parent still represents its own whole region.

This is stronger than “keep coordinates numerically sane.” If all we needed
were safe floating-point arithmetic, one could just clamp or rebase a camera.
That would not provide a digital representation of the cube's full extent,
spatial continuity, or finer regions. The representation is the authored chart
structure plus each chart's local geometric values and explicit mappings. A
view frustum may request which already-defined regions are prepared for
presentation, but cannot create their meaning or parentage.

Not every geometric mesh tile is a scale-local Phenomenon. A tile used only to
subdivide one mesh remains geometry. When content defines a finer-scale region
as a meaningful part of a coarser Phenomenon, that region is a distinct
Phenomenon with its own identity and ECS Entity, linked to its parent. The
math partition algorithm supplies addresses and geometry; Cube content must
decide which addressed regions carry that semantic meaning and how stable IDs
are assigned. Runtime residency may load or unload their concrete data without
changing that canonical content relation.

## Explicitly unresolved

- The typed ECS representation and cardinality of `PartOf`/`SubregionOf`,
  including whether one region can belong to multiple coarser Phenomena.
- How intermediate pass-through Phenomena are generated and validated.
- Whether a Phenomenon kind declares required/optional component bundles using
  a trait, a derive/macro, or ordinary Rust constructors.
- How Field and Semantic State entities relate to a Phenomenon entity without
  making the Field a container of Phenomena or making Semantic State merely
  duplicated Phenomenon data.
- Which semantic-state forms are useful for which subjects and lifetimes, and
  how those forms relate to classified Field procedures and Phenomena.
- Whether non-Phenomenon ECS entities are ever valid in a USF simulation world;
  this slice only removes a redundant non-Phenomenon sidecar for Cube geometry.

## Invariant for future changes

For any authored scale-local Phenomenon `P`, there is one ECS Entity carrying
`Phenomenon<K>` with `P`'s stable ID. All components describing that local
Phenomenon are attached to that Entity. A distinct finer-scale subregion has a
different `PhenomenonId` and Entity, plus an explicit relation to its parent.
Semantic State and Field values may be stored in whatever ECS or plain-Rust
form fits their authored identity, lifetime, and relationships. Their USF
meaning does not prescribe that storage choice.
