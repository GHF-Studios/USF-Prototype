use std::time::{Duration, Instant};

use usf_core::{
    runtime::{ObservationContext, RuntimeAccess, ScalePresentation, ScaleSelection},
    AddressedPosition, Scale, ScalePathAddress,
};
use usf_poc::{usf_content::scenarios, PocUniverseState};

fn main() {
    let scenario = if std::env::args().nth(1).as_deref() == Some("misaligned") {
        scenarios::cube()
    } else {
        scenarios::cube_aligned()
    };
    let root_anchor = scenario.definition.initial_anchor;
    let geometry = scenario
        .definition
        .phenomenon
        .as_ref()
        .map(|phenomenon| phenomenon.model.geometry.clone());
    let mut state = PocUniverseState::new(scenario.definition).expect("valid cube scenario");
    let root = AddressedPosition::new(
        ScalePathAddress::root(Scale::COARSEST),
        root_anchor,
    )
    .expect("valid root address");

    println!("Deep-scale POC observation profile · {}", scenario.name);
    println!("scale,prepare_ms,observe_ms,models,vertices,triangles,strip_vertices,strip_triangles");
    if geometry.is_some() {
        println!("Boundary probe at authored surface point: scale,local_sdf,conservative_surface_hit");
    }

    let mut deep_context = None;
    for exponent in (Scale::FINEST.exponent()..=Scale::COARSEST.exponent()).rev() {
        let scale = Scale::new(exponent).expect("scale in fixed ladder");
        let addressed = root.at_scale(scale).expect("root location fits scale");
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
        if let Some(geometry) = &geometry {
            let prepared = geometry.shape.prepare_chart(addressed.address());
            let local_sdf = prepared.signed_distance(addressed.local().coordinates());
            println!(
                "  S{exponent},{local_sdf:.6e},{}",
                geometry.shape.may_intersect_surface(addressed.address())
            );
        }

        let started = Instant::now();
        state.prepare_observation(&context);
        let prepare = started.elapsed();
        let started = Instant::now();
        let snapshot = state.observe(&context);
        let observe = started.elapsed();
        let vertices = snapshot
            .spatial_geometry
            .iter()
            .map(|mesh| mesh.vertices.len())
            .sum::<usize>();
        let triangles = snapshot
            .spatial_geometry
            .iter()
            .map(|mesh| mesh.triangles.len())
            .sum::<usize>();
        let strip_vertices = snapshot
            .spatial_geometry
            .iter()
            .filter_map(|mesh| mesh.child_transition_strip.as_ref())
            .map(|strip| strip.target_vertices.len())
            .sum::<usize>();
        let strip_triangles = snapshot
            .spatial_geometry
            .iter()
            .filter_map(|mesh| mesh.child_transition_strip.as_ref())
            .map(|strip| strip.triangles.len())
            .sum::<usize>();
        println!(
            "S{exponent},{:.3},{:.3},{},{vertices},{triangles},{strip_vertices},{strip_triangles}",
            millis(prepare),
            millis(observe),
            snapshot.spatial_geometry.len(),
        );
        if exponent == Scale::FINEST.exponent() {
            deep_context = Some(context);
        }
    }

    let context = deep_context.expect("finest scale was included");
    let mut samples = Vec::with_capacity(80);
    for _ in 0..80 {
        let started = Instant::now();
        state.prepare_observation(&context);
        let prepare = started.elapsed();
        let started = Instant::now();
        std::hint::black_box(state.observe(&context));
        let observe = started.elapsed();
        samples.push((prepare, observe));
    }
    samples.sort_by_key(|sample| sample.0 + sample.1);
    println!(
        "Cached S-35 observation over 80 iterations: median {:.3} ms, p95 {:.3} ms",
        millis(samples[40].0 + samples[40].1),
        millis(samples[75].0 + samples[75].1),
    );
    let final_snapshot = state.observe(&context);
    let nonempty = final_snapshot
        .spatial_geometry
        .iter()
        .filter(|mesh| !mesh.triangles.is_empty())
        .map(|mesh| format!("S{}:{}/{}", mesh.scale, mesh.vertices.len(), mesh.triangles.len()))
        .collect::<Vec<_>>();
    println!("Non-empty scale meshes: {}", nonempty.join(", "));

    let pan_scale = Scale::FINEST;
    let pan_parent = root.at_scale(pan_scale).expect("root location fits pan scale");
    let mut pan_samples = Vec::new();
    for step in 0..10 {
        // Move by more than one local unit so `translate` carries into the
        // address path. Merely changing LocalPosition would not model a cold
        // pan into a neighboring addressed cell.
        let mut addressed = pan_parent.clone();
        addressed
            .translate([0.0, f64::from(step) + 1.01, 0.0])
            .expect("neighboring scale-local cells remain addressable");
        let pan_context = ObservationContext {
            scale: ScaleSelection::Specific(pan_scale.exponent().to_string()),
            presentation: ScalePresentation::Nested,
            include_spatial_geometry: true,
            addressed_location: Some(addressed.clone()),
            location: addressed.local().coordinates().to_vec(),
            radius: 2.0,
            selected_phenomenon: None,
            selected_realization: None,
        };
        let started = Instant::now();
        state.prepare_observation(&pan_context);
        let prepare = started.elapsed();
        let started = Instant::now();
        std::hint::black_box(state.observe(&pan_context));
        let observe = started.elapsed();
        pan_samples.push((prepare, observe));
    }
    println!("S-35 sibling-cell pan cold samples (prepare/observe ms): {}", pan_samples
        .iter()
        .map(|(prepare, observe)| format!("{:.3}/{:.3}", millis(*prepare), millis(*observe)))
        .collect::<Vec<_>>()
        .join(", "));
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}
