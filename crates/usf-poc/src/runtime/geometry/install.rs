use super::*;

pub(crate) fn install(
    world: &mut usf_ecs::WorldMut<'_>,
    content: &CubeContent,
    scales: &[PocScaleDomain],
) {
    world.insert_resource(CubeRuntimeTopology::from_content(content));
    world.insert_resource(CubeChartIds::after(content.root.procedure.chart_id));
    world.insert_resource(surface_chunks::CubeSurfaceResidency::default());

    let (realization, state, name, mesh) = prepare_cube_realization(
        content.root.id,
        content.root.scale,
        content.root.name.clone(),
        content.root.phenomenon,
        content.classifier,
        &content.root.procedure,
    );
    world.spawn((
        Phenomenon::<Cube>::new(content.root.phenomenon),
        CubeName(content.root.name.clone()),
    ));
    world.spawn((realization, name, mesh));
    world.spawn((
        RealizationSubject(content.root.id),
        AcceptedSemanticState::new(state),
    ));

    for scale in scales {
        let procedures = if scale.scale == content.root.scale {
            vec![content.root.procedure.clone()]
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
