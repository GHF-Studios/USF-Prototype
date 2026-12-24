use usf_bevy_host::{DefinitionContext, SpatialScale, Universe};
use usf_core::{field::FieldId, semantic_state::SemanticStateId};

use crate::{
    definition::GravityDefinition,
    fields::{
        gravity::GravitationalField, mass::MassField, mass_contributors::MassFieldContributors,
    },
    gravity::GravitySettings,
    gravity_runtime::{self, GravityRuntime, PreparedFieldInstances},
    orbital::{
        initial_orbital_semantic_state, ActiveModel, OrbitalSemanticState, OrbitalSemanticSubject,
        ORBITAL_STATE_INSTANCE_ID,
    },
    phenomena::{PointMassPhenomenon, PointMassState},
};

pub const POINT_MASS_SCALE: SpatialScale = SpatialScale::new(0);

/// Install the gravity POC's authored participants and evolution into a host.
///
/// This is the POC's executable composition: the order and relationships are
/// ordinary Rust, beside the content that gives them meaning.
pub fn install(context: &mut DefinitionContext<'_>, definition: &GravityDefinition) {
    let masses = definition.initial_masses().to_vec();
    let fields = prepare_fields(
        &masses,
        definition.mass_contributors(),
        definition.settings(),
        ActiveModel::SoftenedNBody,
    )
    .expect("GravityDefinition validates its initial Fields before installation");
    let (mass_field, gravity_field) = fields.into_fields();

    context.install_field(POINT_MASS_SCALE, mass_field);
    context.install_field(POINT_MASS_SCALE, gravity_field);
    context.install_semantic_state(POINT_MASS_SCALE, initial_orbital_semantic_state());
    context.install_phenomena(POINT_MASS_SCALE, masses);
    context.insert_resource(GravityRuntime::new(definition));
    context.add_phenomenon_system_with_resource_and_semantic_state::<
        PointMassState,
        GravityRuntime,
        OrbitalSemanticState,
        OrbitalSemanticSubject,
    >(
        POINT_MASS_SCALE,
        SemanticStateId::new(ORBITAL_STATE_INSTANCE_ID),
        POINT_MASS_SCALE,
        |masses, runtime, semantic_state| runtime.step(masses, semantic_state),
    );
}

pub fn prepare_fields(
    masses: &[PointMassPhenomenon],
    contributors: &MassFieldContributors,
    settings: GravitySettings,
    active_model: ActiveModel,
) -> Result<PreparedFieldInstances, crate::gravity::GravityError> {
    gravity_runtime::prepare_field_instances(masses, contributors, settings, active_model)
}

pub fn can_publish_fields(universe: &Universe) -> bool {
    universe.can_upsert_field_instance::<MassField>(
        &FieldId::new(MassField::DEFINITION_ID),
        POINT_MASS_SCALE,
    ) && universe.can_upsert_field_instance::<GravitationalField>(
        &FieldId::new(GravitationalField::DEFINITION_ID),
        POINT_MASS_SCALE,
    )
}

/// Publish both already-prepared Field representations after type validation.
pub fn publish_fields(universe: &mut Universe, fields: PreparedFieldInstances) -> bool {
    if !can_publish_fields(universe) {
        return false;
    }
    let (mass, gravity) = fields.into_fields();
    assert!(universe.upsert_field_instance(POINT_MASS_SCALE, mass));
    assert!(universe.upsert_field_instance(POINT_MASS_SCALE, gravity));
    true
}
