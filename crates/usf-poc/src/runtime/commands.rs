//! Runtime command routing between independent POC content domains.

use usf_core::runtime::{RuntimeCommand, RuntimeCommandOutcome, RuntimeError};

use super::PocUniverseState;

#[path = "commands/gravity.rs"]
mod gravity;

pub(super) fn apply(
    state: &mut PocUniverseState,
    command: RuntimeCommand,
) -> Result<RuntimeCommandOutcome, RuntimeError> {
    if geometry_owns_command(state, &command) {
        return super::geometry_runtime::commands::apply(state, command);
    }
    if state.definition.gravity_scale_domains().next().is_some() {
        gravity::apply(state, command)
    } else {
        Err(RuntimeError(
            "no installed POC content accepts this command".into(),
        ))
    }
}

fn geometry_owns_command(state: &PocUniverseState, command: &RuntimeCommand) -> bool {
    state.definition.content().geometry.is_some()
        && match command {
            RuntimeCommand::CreatePhenomenon { type_id, .. } => {
                type_id == crate::usf_content::phenomena::cube::TYPE_ID
            }
            RuntimeCommand::RemoveFieldContribution { field_id, .. } => {
                field_id == crate::usf_content::fields::boxes::BoxField::DEFINITION_ID
            }
            RuntimeCommand::SetSemanticStateValue {
                semantic_state_id, ..
            } => super::geometry_runtime::observation::owns_semantic_state(
                &state.app.world(),
                semantic_state_id,
            ),
            RuntimeCommand::SetPhenomenonProperty { phenomenon_id, .. }
            | RuntimeCommand::RemovePhenomenon { phenomenon_id }
            | RuntimeCommand::ReplacePhenomenonRepresentation { phenomenon_id, .. } => {
                super::geometry_runtime::observation::logical_phenomenon_entity(
                    &state.app.world(),
                    *phenomenon_id,
                )
                .is_some()
            }
        }
}
