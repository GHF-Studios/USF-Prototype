use super::*;

pub(super) fn install(definition: &CubeUniverseDefinition, seed: u64) -> App {
    let mut app = App::new();
    register_streaming_schedule(&mut app);
    app.world_mut().insert_resource(seed);
    app.world_mut()
        .insert_resource(CubeStreamingState::from_definition(definition));
    app.world_mut()
        .insert_resource(CubeRuntimeTopology::from_definition(definition));
    let mut logical_phenomena = definition
        .realizations
        .iter()
        .map(|item| item.phenomenon)
        .collect::<Vec<_>>();
    logical_phenomena.sort_unstable();
    logical_phenomena.dedup();
    for id in logical_phenomena {
        let name = definition
            .realizations
            .iter()
            .find(|realization| realization.phenomenon == id)
            .map(|realization| realization.name.clone())
            .unwrap_or_else(|| format!("Cube {}", id.get()));
        app.world_mut()
            .spawn((Phenomenon::<Cube>::new(id), CubeName(name)));
    }
    for scale in &definition.scales {
        let procedures = definition
            .realizations
            .iter()
            .filter(|item| item.scale == scale.scale)
            .map(|item| item.procedure.clone())
            .collect::<Vec<_>>();
        for item in definition
            .realizations
            .iter()
            .filter(|item| item.scale == scale.scale)
        {
            let (realization, state, name, mesh) = prepare_cube_realization(
                item.id,
                scale.scale,
                item.name.clone(),
                &item.procedure,
            );
            app.world_mut().spawn((realization, name, mesh));
            app.world_mut().spawn((
                RealizationSubject(item.id),
                AcceptedSemanticState::new(state),
            ));
        }
        let field = BoxField::new(procedures).expect("validated Box Field procedures");
        app.world_mut().spawn((
            PocScaleMembership(scale.scale),
            FieldRepresentation::new(FieldInstance::new(
                FieldId::new(BoxField::DEFINITION_ID),
                field,
            )),
        ));
    }
    app
}
