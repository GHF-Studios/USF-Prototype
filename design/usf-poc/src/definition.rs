use crate::fields::relations::FieldPhenomenonRelations;
use crate::orbital_classifier::OrbitalClassifierDefinition;
use crate::phenomena::PointMassPhenomenon;
use std::collections::BTreeSet;

use usf::{field::FieldId, phenomenon::PhenomenonId};

/// Authored gravity settings, initial Phenomenon state, Field membership, and
/// orbital recognition configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct GravityDefinition {
    settings: crate::gravity::GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
    field_relations: FieldPhenomenonRelations,
    orbital_classifier: OrbitalClassifierDefinition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GravityDefinitionError {
    DuplicatePhenomenon(PhenomenonId),
    UnknownContributor(PhenomenonId),
}

impl std::fmt::Display for GravityDefinitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicatePhenomenon(id) => {
                write!(formatter, "duplicate PointMass Phenomenon ID {}", id.get())
            }
            Self::UnknownContributor(id) => {
                write!(
                    formatter,
                    "unknown mass Field contributor Phenomenon ID {}",
                    id.get()
                )
            }
        }
    }
}

impl std::error::Error for GravityDefinitionError {}

impl GravityDefinition {
    pub fn new(
        settings: crate::gravity::GravitySettings,
        initial_masses: Vec<PointMassPhenomenon>,
    ) -> Result<Self, GravityDefinitionError> {
        let mut ids = BTreeSet::new();
        for phenomenon in &initial_masses {
            if !ids.insert(phenomenon.id()) {
                return Err(GravityDefinitionError::DuplicatePhenomenon(phenomenon.id()));
            }
        }
        let field_relations = FieldPhenomenonRelations::from_contributors(
            FieldId::new(crate::fields::mass::MassField::DEFINITION_ID),
            initial_masses.iter().map(PointMassPhenomenon::id),
        );
        Ok(Self {
            settings,
            initial_masses,
            field_relations,
            orbital_classifier: OrbitalClassifierDefinition::default(),
        })
    }

    pub fn settings(&self) -> crate::gravity::GravitySettings {
        self.settings
    }

    /// Definition of the POC's orbital classification evidence threshold.
    pub fn orbital_classifier(&self) -> OrbitalClassifierDefinition {
        self.orbital_classifier
    }

    pub fn initial_masses(&self) -> &[PointMassPhenomenon] {
        &self.initial_masses
    }

    pub fn with_settings(mut self, settings: crate::gravity::GravitySettings) -> Self {
        self.settings = settings;
        self
    }

    /// Replace the classifier configuration authored by this gravity POC.
    pub fn with_orbital_classifier(mut self, classifier: OrbitalClassifierDefinition) -> Self {
        self.orbital_classifier = classifier;
        self
    }

    /// Replace the authored contributors to the POC's mass Field.
    ///
    /// The relation container is keyed by `FieldId`, but this gravity POC
    /// currently evaluates only the mass Field; other Field IDs have no
    /// runtime effect here.
    pub fn with_mass_contributors(
        mut self,
        contributors: impl IntoIterator<Item = PhenomenonId>,
    ) -> Result<Self, GravityDefinitionError> {
        let contributors = contributors.into_iter().collect::<BTreeSet<_>>();
        if let Some(unknown) = contributors.iter().find(|id| {
            !self
                .initial_masses
                .iter()
                .any(|phenomenon| phenomenon.id() == **id)
        }) {
            return Err(GravityDefinitionError::UnknownContributor(*unknown));
        }
        self.field_relations = FieldPhenomenonRelations::from_contributors(
            FieldId::new(crate::fields::mass::MassField::DEFINITION_ID),
            contributors,
        );
        Ok(self)
    }

    /// Set whether one Phenomenon contributes to the POC's mass Field.
    pub fn set_mass_contributor(
        &mut self,
        phenomenon: PhenomenonId,
        contributes: bool,
    ) -> Result<bool, GravityDefinitionError> {
        if !self
            .initial_masses
            .iter()
            .any(|candidate| candidate.id() == phenomenon)
        {
            return Err(GravityDefinitionError::UnknownContributor(phenomenon));
        }
        Ok(self.field_relations.set(
            FieldId::new(crate::fields::mass::MassField::DEFINITION_ID),
            phenomenon,
            contributes,
        ))
    }

    /// Read authored contributors for a Field ID. Only the mass Field is
    /// currently consumed by this gravity POC.
    pub fn field_contributors(
        &self,
        field: &FieldId,
    ) -> Option<&std::collections::BTreeSet<PhenomenonId>> {
        self.field_relations.contributors(field)
    }

    /// Return the authored logical Field-to-Phenomenon membership relations.
    pub fn field_relations(&self) -> &FieldPhenomenonRelations {
        &self.field_relations
    }
}

impl Default for GravityDefinition {
    fn default() -> Self {
        Self::new(
            crate::gravity::GravitySettings::default(),
            crate::gravity::initial_masses(),
        )
        .expect("the default gravity POC has unique Phenomenon identities")
    }
}
