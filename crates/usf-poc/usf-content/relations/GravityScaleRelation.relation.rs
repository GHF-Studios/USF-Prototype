use crate::{math::Vec3, usf_content::scales::PocScale};
use usf_core::phenomenon::PhenomenonId;

/// A coarse Phenomenon represented by a set of finer-scale Phenomena.
#[derive(Clone, Debug, PartialEq)]
pub struct PocGravityScaleRelation {
    pub aggregate_scale: PocScale,
    pub aggregate: PhenomenonId,
    pub detail_scale: PocScale,
    /// Orthonormal detail-chart axes expressed in canonical coordinates.
    /// The aggregate Phenomenon supplies the moving origin; this basis supplies
    /// the static orientation of the detail chart relative to that origin.
    /// Geometry and translation are still authored by content; this first
    /// mapping is a rigid Euclidean chart relation.
    pub detail_basis_in_canonical: [Vec3; 3],
    pub members: Vec<PhenomenonId>,
}

impl PocGravityScaleRelation {
    /// Maps a vector from the aggregate frame into the detail chart's axes.
    pub fn canonical_to_detail_vector(&self, vector: Vec3) -> Vec3 {
        Vec3(self.detail_basis_in_canonical.map(|axis| dot(vector, axis)))
    }

    /// Maps a vector from the detail chart's axes into the aggregate frame.
    pub fn detail_to_canonical_vector(&self, vector: Vec3) -> Vec3 {
        self.detail_basis_in_canonical[0]
            .scale(vector.0[0])
            .add(self.detail_basis_in_canonical[1].scale(vector.0[1]))
            .add(self.detail_basis_in_canonical[2].scale(vector.0[2]))
    }

    pub fn has_valid_detail_basis(&self) -> bool {
        let [x, y, z] = self.detail_basis_in_canonical;
        let tolerance = 1.0e-12;
        x.is_finite()
            && y.is_finite()
            && z.is_finite()
            && (x.magnitude() - 1.0).abs() <= tolerance
            && (y.magnitude() - 1.0).abs() <= tolerance
            && (z.magnitude() - 1.0).abs() <= tolerance
            && dot(x, y).abs() <= tolerance
            && dot(y, z).abs() <= tolerance
            && dot(z, x).abs() <= tolerance
            && dot(cross(x, y), z) > 1.0 - tolerance
    }
}

fn dot(left: Vec3, right: Vec3) -> f64 {
    left.0[0] * right.0[0] + left.0[1] * right.0[1] + left.0[2] * right.0[2]
}

fn cross(left: Vec3, right: Vec3) -> Vec3 {
    Vec3([
        left.0[1] * right.0[2] - left.0[2] * right.0[1],
        left.0[2] * right.0[0] - left.0[0] * right.0[2],
        left.0[0] * right.0[1] - left.0[1] * right.0[0],
    ])
}
