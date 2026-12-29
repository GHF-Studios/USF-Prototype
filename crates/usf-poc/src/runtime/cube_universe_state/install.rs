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
            let accepted = classify(&item.procedure);
            let state = solid_geometry::instance(
                item.phenomenon,
                item.id,
                scale.scale.label(),
                accepted.clone(),
            );
            let (name, mesh) = cube::manifestation(item.phenomenon, item.name.clone(), &accepted);
            app.world_mut().spawn((
                CubeRealization {
                    id: item.id,
                    phenomenon: item.phenomenon,
                    scale: scale.scale,
                    procedure_id: item.procedure.id.clone(),
                },
                name,
                mesh,
            ));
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

pub(super) fn classify(procedure: &BoxProcedure) -> SolidGeometry {
    BoxClassifier.classify(procedure)
}
