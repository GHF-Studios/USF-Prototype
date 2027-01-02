use usf_core::{
    AddressedPosition, Scale, ScalePathAddress,
    runtime::{ObservationContext, RuntimeAccess, ScalePresentation, ScaleSelection},
};
use usf_poc::{PocUniverseState, usf_content::scenarios};
use usf_runtime_workbench_ui::ui::{
    profile_bevy_mesh_build,
    visualization::providers::{ProviderRegistry, ProviderRequest},
    visualization::representations::surfaces::{
        profile_nested_composition, profile_transition_composition,
    },
};

fn main() {
    let deep_triangle_count = profile_deep_nested_surface_composition();
    println!("Synthetic CPU Bevy mesh-build profile (no window/GPU upload)");
    for triangle_count in [1_000, 8_000, 32_000] {
        let mut samples = profile_bevy_mesh_build(triangle_count, 80);
        samples.sort_by(f64::total_cmp);
        println!(
            "{triangle_count} input triangles: median {:.3}ms, p95 {:.3}ms",
            samples[40], samples[75]
        );
    }
    let triangle_count = deep_triangle_count;
    let mut samples = profile_bevy_mesh_build(triangle_count, 15);
    samples.sort_by(f64::total_cmp);
    println!(
        "{} input triangles (deep composite count): median {:.3}ms, p95 {:.3}ms",
        triangle_count, samples[7], samples[13]
    );
}

fn profile_deep_nested_surface_composition() -> usize {
    let scenario = scenarios::cube();
    let anchor = scenario.definition.initial_anchor;
    let mut state = PocUniverseState::new(scenario.definition).expect("valid cube scenario");
    let root = AddressedPosition::new(ScalePathAddress::root(Scale::COARSEST), anchor)
        .expect("valid root address");

    let mut deepest_context = ObservationContext::default();
    for exponent in (Scale::FINEST.exponent()..=Scale::COARSEST.exponent()).rev() {
        let addressed = root
            .at_scale(Scale::new(exponent).expect("ladder scale"))
            .unwrap();
        let context = ObservationContext {
            scale: ScaleSelection::Specific(exponent.to_string()),
            presentation: ScalePresentation::Nested,
            include_spatial_geometry: true,
            addressed_location: Some(addressed.clone()),
            location: addressed.local().coordinates().to_vec(),
            radius: 2.0,
            selected_phenomenon: None,
            selected_realization: None,
        };
        state.prepare_observation(&context);
        deepest_context = context;
    }
    let snapshot = state.observe(&deepest_context);
    let registry = ProviderRegistry::builtins();
    let data = registry
        .provide(
            &snapshot,
            &deepest_context,
            &ProviderRequest::SpatialGeometry,
        )
        .expect("spatial geometry provider resolved");
    let actual_triangle_count = match &data.data {
        usf_runtime_workbench_ui::ui::visualization::Dataset::SpatialGeometry(meshes) => meshes
            .iter()
            .map(|mesh| mesh.snapshot.triangles.len())
            .sum(),
        _ => unreachable!("spatial geometry provider returned another dataset kind"),
    };
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(1280.0, 720.0));
    let mut samples = profile_nested_composition(&data, &deepest_context, rect, 35);
    let first = samples.first().copied();
    let last = samples.last().copied();
    samples.sort_by(|left, right| left.0.total_cmp(&right.0));
    let (median_ms, triangles, edges) = samples[17];
    println!(
        "Deep nested CPU surface composition: {:.3}ms median across 35 runs; {} submitted triangles / {} edges",
        median_ms, triangles, edges
    );
    if let (Some(first), Some(last)) = (first, last) {
        println!(
            "Surface composition cold/warm samples: {:.3}ms / {:.3}ms",
            first.0, last.0
        );
    }
    let parent_scale = Scale::new(-19).expect("interior transition scale");
    let transition =
        profile_transition_composition(&data, &deepest_context, rect, parent_scale, 11);
    println!(
        "S-19 wheel-transition surface composition (progress, changed ms, repeat ms): {}",
        transition
            .iter()
            .map(|(progress, changed, repeated)| format!(
                "{progress:.3},{changed:.3},{repeated:.3}"
            ))
            .collect::<Vec<_>>()
            .join("; ")
    );
    actual_triangle_count
}
