use super::*;

pub(crate) fn install(app: &mut App, definition: &CubeContent, scales: &[PocScaleDomain]) {
    register_generation_schedule(app);
    let world = &mut app.world_mut();
    world.insert_resource(CubeGenerationState::from_definition(definition));
    world.insert_resource(CubePresentationState::default());
    world.insert_resource(CubeRuntimeTopology::from_definition(definition));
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
        world.spawn((Phenomenon::<Cube>::new(id), CubeName(name)));
    }
    for scale in scales {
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
                item.phenomenon,
                definition.classifier,
                &item.procedure,
            );
            world.spawn((realization, name, mesh));
            world.spawn((
                RealizationSubject(item.id),
                AcceptedSemanticState::new(state),
            ));
        }
        let field = BoxField::new(procedures).expect("validated Box Field procedures");
        world.spawn((
            PocScaleMembership(scale.scale),
            FieldRepresentation::new(FieldInstance::new(
                FieldId::new(BoxField::DEFINITION_ID),
                field,
            )),
        ));
    }
}
