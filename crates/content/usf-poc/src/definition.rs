use crate::{
    fields::relations::FieldPhenomenonRelations,
    gravity::{validate_anchored_masses, validate_point_masses, GravityError, GravitySettings},
    orbital_classifier::OrbitalClassifierDefinition,
    phenomena::{AnchoredMassPhenomenon, PointMassPhenomenon},
};
use std::collections::BTreeSet;

use usf_core::{
    definition::DefinitionInventory,
    field::{FieldId, FieldRead},
    phenomenon::PhenomenonId,
};

mod inventory;

/// Authored gravity settings, initial Phenomenon state, Field membership, and
/// orbital recognition configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct GravityDefinition {
    settings: crate::gravity::GravitySettings,
    initial_masses: Vec<PointMassPhenomenon>,
    initial_anchored_masses: Vec<AnchoredMassPhenomenon>,
    field_relations: FieldPhenomenonRelations,
    orbital_classifier: OrbitalClassifierDefinition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GravityDefinitionError {
    InvalidGravitySettings,
    DuplicatePhenomenon(PhenomenonId),
    InvalidPhenomenonState(PhenomenonId),
    UnknownContributor(PhenomenonId),
    InvalidFieldConfiguration(GravityError),
}

impl std::fmt::Display for GravityDefinitionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidGravitySettings => formatter.write_str("invalid gravity settings"),
            Self::DuplicatePhenomenon(id) => {
                write!(formatter, "duplicate Phenomenon ID {}", id.get())
            }
            Self::InvalidPhenomenonState(id) => {
                write!(
                    formatter,
                    "invalid mass Phenomenon state for ID {}",
                    id.get()
                )
            }
            Self::UnknownContributor(id) => {
                write!(
                    formatter,
                    "unknown mass Field contributor Phenomenon ID {}",
                    id.get()
                )
            }
            Self::InvalidFieldConfiguration(error) => {
                write!(formatter, "invalid initial mass/gravity Field: {error:?}")
            }
        }
    }
}

impl std::error::Error for GravityDefinitionError {}

impl GravityDefinition {
    /// Describe the concrete types and mechanisms available in the gravity POC.
    ///
    /// This schema is the same for every `GravityDefinition`; the instance's
    /// initial values and contributor relationships are separate definition
    /// data and are not listed here.
    pub fn inventory() -> DefinitionInventory {
        inventory::build()
    }

    pub fn new(
        settings: GravitySettings,
        initial_masses: Vec<PointMassPhenomenon>,
    ) -> Result<Self, GravityDefinitionError> {
        Self::with_anchored_masses(settings, initial_masses, Vec::new())
    }

    /// Create a gravity definition from independently typed moving and fixed
    /// mass Phenomena. Both types share logical identity and Field membership;
    /// only PointMass Phenomena are evolution targets.
    pub fn with_anchored_masses(
        settings: GravitySettings,
        initial_masses: Vec<PointMassPhenomenon>,
        initial_anchored_masses: Vec<AnchoredMassPhenomenon>,
    ) -> Result<Self, GravityDefinitionError> {
        let field_relations = FieldPhenomenonRelations::from_contributors(
            FieldId::new(crate::fields::mass::MassField::DEFINITION_ID),
            initial_masses.iter().map(PointMassPhenomenon::id).chain(
                initial_anchored_masses
                    .iter()
                    .map(AnchoredMassPhenomenon::id),
            ),
        );
        validate_initial_configuration(
            settings,
            &initial_masses,
            &initial_anchored_masses,
            &field_relations,
        )?;
        Ok(Self {
            settings,
            initial_masses,
            initial_anchored_masses,
            field_relations,
            orbital_classifier: OrbitalClassifierDefinition::default(),
        })
    }

    pub fn settings(&self) -> GravitySettings {
        self.settings
    }

    /// Definition of the POC's orbital classification evidence threshold.
    pub fn orbital_classifier(&self) -> OrbitalClassifierDefinition {
        self.orbital_classifier
    }

    pub fn initial_masses(&self) -> &[PointMassPhenomenon] {
        &self.initial_masses
    }

    pub fn initial_anchored_masses(&self) -> &[AnchoredMassPhenomenon] {
        &self.initial_anchored_masses
    }

    /// Replace settings only if the existing authored scene and its initial
    /// Field samples remain valid under them.
    pub fn with_settings(
        mut self,
        settings: GravitySettings,
    ) -> Result<Self, GravityDefinitionError> {
        validate_initial_configuration(
            settings,
            &self.initial_masses,
            &self.initial_anchored_masses,
            &self.field_relations,
        )?;
        self.settings = settings;
        Ok(self)
    }

    /// Replace the classifier configuration authored by this gravity POC.
    pub fn with_orbital_classifier(mut self, classifier: OrbitalClassifierDefinition) -> Self {
        self.orbital_classifier = classifier;
        self
    }

    /// Replace the authored contributors to the POC's mass Field, accepting
    /// identities from either initial Phenomenon collection.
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
                && !self
                    .initial_anchored_masses
                    .iter()
                    .any(|phenomenon| phenomenon.id() == **id)
        }) {
            return Err(GravityDefinitionError::UnknownContributor(*unknown));
        }
        let next_relations = FieldPhenomenonRelations::from_contributors(
            FieldId::new(crate::fields::mass::MassField::DEFINITION_ID),
            contributors,
        );
        validate_initial_configuration(
            self.settings,
            &self.initial_masses,
            &self.initial_anchored_masses,
            &next_relations,
        )?;
        self.field_relations = next_relations;
        Ok(self)
    }

    /// Set whether one Phenomenon contributes to the POC's mass Field.
    ///
    /// The candidate relation is validated against both initial Fields before
    /// it replaces the currently authored relation.
    pub fn set_mass_contributor(
        &mut self,
        phenomenon: PhenomenonId,
        contributes: bool,
    ) -> Result<bool, GravityDefinitionError> {
        if !self
            .initial_masses
            .iter()
            .any(|candidate| candidate.id() == phenomenon)
            && !self
                .initial_anchored_masses
                .iter()
                .any(|candidate| candidate.id() == phenomenon)
        {
            return Err(GravityDefinitionError::UnknownContributor(phenomenon));
        }
        let mut next_relations = self.field_relations.clone();
        let changed = next_relations.set(
            FieldId::new(crate::fields::mass::MassField::DEFINITION_ID),
            phenomenon,
            contributes,
        );
        if changed {
            validate_initial_configuration(
                self.settings,
                &self.initial_masses,
                &self.initial_anchored_masses,
                &next_relations,
            )?;
            self.field_relations = next_relations;
        }
        Ok(changed)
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

fn validate_initial_configuration(
    settings: GravitySettings,
    initial_masses: &[PointMassPhenomenon],
    initial_anchored_masses: &[AnchoredMassPhenomenon],
    field_relations: &FieldPhenomenonRelations,
) -> Result<(), GravityDefinitionError> {
    if !settings.is_valid() {
        return Err(GravityDefinitionError::InvalidGravitySettings);
    }
    match validate_point_masses(initial_masses) {
        Ok(()) => {}
        Err(GravityError::DuplicatePhenomenonId(id)) => {
            return Err(GravityDefinitionError::DuplicatePhenomenon(id));
        }
        Err(GravityError::InvalidBody(id)) => {
            return Err(GravityDefinitionError::InvalidPhenomenonState(id));
        }
        Err(_) => unreachable!("PointMass validation only returns identity/state errors"),
    }
    let mut ids = initial_masses
        .iter()
        .map(PointMassPhenomenon::id)
        .collect::<BTreeSet<_>>();
    match validate_anchored_masses(initial_anchored_masses) {
        Ok(()) => {}
        Err(GravityError::DuplicatePhenomenonId(id)) => {
            return Err(GravityDefinitionError::DuplicatePhenomenon(id));
        }
        Err(GravityError::InvalidBody(id)) => {
            return Err(GravityDefinitionError::InvalidPhenomenonState(id));
        }
        Err(_) => unreachable!("anchored mass validation only returns identity/state errors"),
    }
    for mass in initial_anchored_masses {
        if !ids.insert(mass.id()) {
            return Err(GravityDefinitionError::DuplicatePhenomenon(mass.id()));
        }
    }
    let sources = crate::gravity_field_integration::mass_field_contributions(
        initial_masses,
        initial_anchored_masses,
        field_relations,
    );
    crate::gravity_field_integration::mass_field_from_sources(sources.iter().copied())
        .map_err(GravityDefinitionError::InvalidFieldConfiguration)?;
    let gravity_field =
        crate::gravity_field_integration::gravity_field_from_sources(&sources, settings)
            .map_err(GravityDefinitionError::InvalidFieldConfiguration)?;
    for phenomenon in initial_masses {
        gravity_field
            .sample(&phenomenon.state().position)
            .map_err(GravityDefinitionError::InvalidFieldConfiguration)?
            .ok_or(GravityDefinitionError::InvalidFieldConfiguration(
                GravityError::MissingMassSample,
            ))?;
    }
    Ok(())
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
