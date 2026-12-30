use super::*;

pub(crate) fn install(app: &mut App, definition: &CubeContent, scales: &[PocScaleDomain]) {
    let world = &mut app.world_mut();
    world.insert_resource(CubeRuntimeTopology::from_definition(definition));
    world.insert_resource(surface_chunks::CubeSurfaceResidency::default());

    let (realization, state, name, mesh) = prepare_cube_realization(
        definition.root.id,
        definition.root.scale,
        definition.root.name.clone(),
        definition.root.phenomenon,
        definition.classifier,
        &definition.root.procedure,
    );
    world.spawn((
        Phenomenon::<Cube>::new(definition.root.phenomenon),
        CubeName(definition.root.name.clone()),
    ));
    world.spawn((realization, name, mesh));
    world.spawn((
        RealizationSubject(definition.root.id),
        AcceptedSemanticState::new(state),
    ));

    for scale in scales {
        let procedures = if scale.scale == definition.root.scale {
            vec![definition.root.procedure.clone()]
        } else {
            Vec::new()
        };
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
