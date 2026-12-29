use usf_core::{Kernel, definition::KernelDefinition, runtime::ViewDemand};

use crate::usf_content::geometry::cube_relations::{CubePhenomenonRelationKind, ScaleRegion};

/// Input localized by the POC host into the parent realization's chart.
/// Evaluation describes the content's complete child set; view demand is a
/// separate query against those candidates.
pub struct CubeFaceGenerationInput {
    pub parent_center: [f64; 3],
    pub parent_half_extent: [f64; 3],
    pub child_units_in_parent: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeGenerationChild {
    /// Stable content key used with the parent path to derive child identity.
    pub key: u8,
    pub local_center: [f64; 3],
    pub local_half_extent: [f64; 3],
    pub source_units_in_target: f64,
    pub region_in_parent: ScaleRegion,
    pub relation: CubePhenomenonRelationKind,
}

impl CubeGenerationChild {
    pub fn is_valid(self) -> bool {
        self.local_center.iter().all(|value| value.is_finite())
            && self
                .local_half_extent
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self.source_units_in_target.is_finite()
            && self.source_units_in_target > 0.0
            && self.region_in_parent.is_valid()
    }
}

/// The POC's authored six-face refinement rule. Kernel evaluation returns the
/// complete deterministic child set; view demand is a separate domain query.
/// Work budgets and ECS materialization remain host responsibilities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubeFaceGenerationKernel {
    pub child_half_extent_ratio: f64,
}

impl CubeFaceGenerationKernel {
    pub const DEFINITION_ID: &'static str = "geometry.cube-face-generation";

    pub fn definition() -> KernelDefinition {
        KernelDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Cube face generation".into(),
            rust_type: std::any::type_name::<Self>().into(),
            description: "Defines adjacent-scale cube-face candidates and tests which authored regions intersect a localized view demand.".into(),
            input_field_ids: vec![
                crate::usf_content::fields::boxes::BoxField::DEFINITION_ID.into(),
            ],
            input_phenomenon_type_ids: vec![crate::usf_content::phenomena::cube::TYPE_ID.into()],
            output_field_ids: Vec::new(),
        }
    }

    fn face_children(
        &self,
        parent_center: [f64; 3],
        parent_half_extent: [f64; 3],
        child_units_in_parent: f64,
    ) -> Vec<CubeGenerationChild> {
        let directions = [
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ];
        directions
            .into_iter()
            .enumerate()
            .map(|(key, direction)| {
                let local_half_extent =
                    parent_half_extent.map(|extent| extent * self.child_half_extent_ratio);
                let mapped_half_extent =
                    local_half_extent.map(|extent| extent * child_units_in_parent);
                let axis = direction.iter().position(|value| *value != 0.0).unwrap();
                let mut center_in_parent = parent_center;
                center_in_parent[axis] +=
                    direction[axis] * (parent_half_extent[axis] + mapped_half_extent[axis]);
                CubeGenerationChild {
                    key: key as u8,
                    local_center: [0.0; 3],
                    local_half_extent,
                    source_units_in_target: child_units_in_parent,
                    region_in_parent: ScaleRegion {
                        center_in_target: center_in_parent,
                        half_extent_in_target: mapped_half_extent,
                        basis_in_target: identity_basis(),
                    },
                    relation: CubePhenomenonRelationKind::AttachedTo,
                }
            })
            .collect()
    }

    fn region_is_demanded(demand: &ViewDemand, center: [f64; 3], half_extent: [f64; 3]) -> bool {
        demand.planes.iter().all(|plane| {
            let distance =
                plane[0] * center[0] + plane[1] * center[1] + plane[2] * center[2] + plane[3];
            let support = plane[0].abs() * half_extent[0]
                + plane[1].abs() * half_extent[1]
                + plane[2].abs() * half_extent[2];
            distance + support >= 0.0
        })
    }

    pub fn region_is_demanded_in_chart(
        &self,
        demand: &ViewDemand,
        center: [f64; 3],
        half_extent: [f64; 3],
    ) -> bool {
        Self::region_is_demanded(demand, center, half_extent)
    }

    /// Return the candidates whose authored regions intersect this view.
    /// This does not change or truncate the content recipe itself.
    pub fn children_for_demand(
        &self,
        children: impl IntoIterator<Item = CubeGenerationChild>,
        demand: &ViewDemand,
    ) -> Vec<CubeGenerationChild> {
        children
            .into_iter()
            .filter(|child| {
                self.region_is_demanded_in_chart(
                    demand,
                    child.region_in_parent.center_in_target,
                    child.region_in_parent.half_extent_in_target,
                )
            })
            .collect()
    }
}

impl Kernel<CubeFaceGenerationInput> for CubeFaceGenerationKernel {
    type Output = Vec<CubeGenerationChild>;
    type Error = &'static str;

    fn evaluate(&mut self, input: &CubeFaceGenerationInput) -> Result<Self::Output, Self::Error> {
        if !self.child_half_extent_ratio.is_finite()
            || self.child_half_extent_ratio <= 0.0
            || self.child_half_extent_ratio >= 1.0
            || !input.child_units_in_parent.is_finite()
            || input.child_units_in_parent <= 0.0
        {
            return Err("invalid cube face-generation parameters");
        }
        if input
            .parent_center
            .iter()
            .chain(input.parent_half_extent.iter())
            .any(|value| !value.is_finite())
            || input.parent_half_extent.iter().any(|value| *value <= 0.0)
        {
            return Err("invalid cube face-generation parent geometry");
        }

        let children = self.face_children(
            input.parent_center,
            input.parent_half_extent,
            input.child_units_in_parent,
        );
        let mut keys = std::collections::BTreeSet::new();
        if children
            .iter()
            .any(|child| !child.is_valid() || !keys.insert(child.key))
        {
            return Err("invalid cube face-generation output");
        }
        Ok(children)
    }
}

fn identity_basis() -> [[f64; 3]; 3] {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
}
