use crate::math::geometry::TriangleMesh3;
use usf_ecs::Component;

/// A spatial realization can expose this renderable geometric capability.
/// The mesh is local geometry; chart placement and draw policy stay elsewhere.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Mesh(pub TriangleMesh3);
