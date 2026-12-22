pub(crate) mod gravity;
mod inventory;
pub(crate) use inventory::{GRAVITY_ACCELERATION_ID, MASS_ID};

use crate::fields::relations::FieldPhenomenonRelations;
use crate::gravity_poc_phenomenon_integration::point_mass_phenomenon;
use crate::phenomena::PointMassPhenomenon;
use crate::runtime::{DefinitionContext, SpatialScale};
use usf::{field::FieldId, phenomenon::PhenomenonId};

/// The authored scale carrying the PointMass Phenomena in this gravity POC.
pub(crate) const POINT_MASS_SCALE: SpatialScale = SpatialScale::new(0);

/// Authored gravity content shared by inventory, instantiation, and reset.
#[derive(Clone, Debug, PartialEq)]
pub struct GravityDefinition {
    pub settings: crate::gravity::GravitySettings,
    pub initial_masses: Vec<PointMassPhenomenon>,
    pub(crate) field_relations: FieldPhenomenonRelations,
}

impl GravityDefinition {
    pub fn new(
        settings: crate::gravity::GravitySettings,
        initial_masses: Vec<PointMassPhenomenon>,
    ) -> Self {
        let field_relations = FieldPhenomenonRelations::from_contributors(
            FieldId::new(MASS_ID),
            initial_masses.iter().map(PointMassPhenomenon::id),
        );
        Self {
            settings,
            initial_masses,
            field_relations,
        }
    }

    /// Replace the authored contributors to the POC's mass Field.
    ///
    /// The relation container is keyed by `FieldId`, but this gravity POC
    /// currently evaluates only `MASS_ID`; other Field IDs have no runtime
    /// effect here.
    pub fn with_mass_contributors(
        mut self,
        contributors: impl IntoIterator<Item = PhenomenonId>,
    ) -> Self {
        self.field_relations =
            FieldPhenomenonRelations::from_contributors(FieldId::new(MASS_ID), contributors);
        self
    }

    /// Set whether one Phenomenon contributes to the POC's mass Field.
    pub fn set_mass_contributor(&mut self, phenomenon: PhenomenonId, contributes: bool) -> bool {
        self.field_relations
            .set(FieldId::new(MASS_ID), phenomenon, contributes)
    }

    /// Read authored contributors for a Field ID. Only the mass Field is
    /// currently consumed by this gravity POC.
    pub fn field_contributors(
        &self,
        field: &FieldId,
    ) -> Option<&std::collections::BTreeSet<PhenomenonId>> {
        self.field_relations.contributors(field)
    }
}

impl Default for GravityDefinition {
    fn default() -> Self {
        Self::new(
            crate::gravity::GravitySettings::default(),
            crate::gravity::initial_masses()
                .into_iter()
                .map(point_mass_phenomenon)
                .collect(),
        )
    }
}

pub fn define(
    definition: &mut DefinitionContext<'_>,
    settings: crate::gravity::GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
    field_relations: FieldPhenomenonRelations,
) {
    definition.set_spatial_scale_traversal((0..=35).rev().map(SpatialScale::new));
    crate::composition::register(definition, settings, initial_masses, field_relations);
}
