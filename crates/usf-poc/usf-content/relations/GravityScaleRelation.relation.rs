use crate::{usf_content::scales::PocScale, Vec3};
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
        Vec3(self.detail_basis_in_canonical.map(|axis| vector.dot(axis)))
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
            && x.dot(y).abs() <= tolerance
            && y.dot(z).abs() <= tolerance
            && z.dot(x).abs() <= tolerance
            && x.cross(y).dot(z) > 1.0 - tolerance
    }
}
