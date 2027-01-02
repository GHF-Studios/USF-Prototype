use super::runtime::WorkbenchApp;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{CameraOutputMode, Viewport, visibility::RenderLayers};
use bevy::prelude::*;
use bevy::render::mesh::PrimitiveTopology;
use bevy_egui::{EguiContexts, PrimaryEguiContext};
use egui;

#[derive(Component)]
pub(super) struct WorkbenchSceneCamera;

#[derive(Resource)]
pub(super) struct SceneMeshHandles {
    fill: Option<(Entity, Handle<Mesh>)>,
    edges: Option<(Entity, Handle<Mesh>)>,
    fill_material: Handle<StandardMaterial>,
    edge_material: Handle<StandardMaterial>,
    last_batch_key: Option<
        Vec<
            std::sync::Arc<
                crate::ui::visualization::representations::depth_surface::SurfaceGeometry,
            >,
        >,
    >,
}

/// Synthetic CPU-only load probe for the isolated experiment branch.
pub(super) fn profile_mesh_build(triangle_count: usize, iterations: usize) -> Vec<f64> {
    let mut batch =
        crate::ui::visualization::representations::depth_surface::SurfaceBatch::default();
    let mut part =
        crate::ui::visualization::representations::depth_surface::SurfaceGeometry::default();
    for index in 0..triangle_count {
        let x = (index % 64) as f64 * 0.001;
        let y = (index / 64 % 64) as f64 * 0.001;
        part.triangles.push(
            crate::ui::visualization::representations::depth_surface::SurfaceTriangle {
                points: [[x, y, 0.0], [x + 0.0008, y, 0.0], [x, y + 0.0008, 0.0]],
                colors: [egui::Color32::WHITE; 3],
            },
        );
    }
    batch.parts.push(std::sync::Arc::new(part));
    (0..iterations)
        .map(|_| {
            let started = std::time::Instant::now();
            let result = meshes_from_submission(&batch);
            std::hint::black_box(result);
            started.elapsed().as_secs_f64() * 1_000.0
        })
        .collect()
}

pub(super) fn setup(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let fill_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Opaque,
        unlit: true,
        cull_mode: Some(bevy::render::render_resource::Face::Back),
        ..default()
    });
    let edge_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(SceneMeshHandles {
        fill: None,
        edges: None,
        fill_material: fill_material.clone(),
        edge_material: edge_material.clone(),
        last_batch_key: None,
    });
    commands.spawn((
        WorkbenchSceneCamera,
        Camera3d::default(),
        Msaa::Off,
        bevy::core_pipeline::oit::OrderIndependentTransparencySettings::default(),
        Camera {
            order: 0,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::srgb(0.075, 0.098, 0.133)),
            ..default()
        },
        Transform::default(),
        RenderLayers::layer(0),
    ));
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(bevy::render::render_resource::BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));
}

fn empty_mesh(topology: PrimitiveTopology) -> Mesh {
    Mesh::new(
        topology,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

pub(super) fn draw(
    mut commands: Commands,
    mut contexts: EguiContexts,
    mut workbench: NonSendMut<WorkbenchApp>,
    scene_camera: Single<
        (&mut Camera, &mut Transform, &mut Projection),
        With<WorkbenchSceneCamera>,
    >,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mut handles: ResMut<SceneMeshHandles>,
    mut meshes: ResMut<Assets<Mesh>>,
) -> Result {
    #[cfg(feature = "profiling-tracy")]
    let _frame_span = bevy::log::info_span!("usf.viewport.frame").entered();
    let frame_started = std::time::Instant::now();
    let ctx = contexts.ctx_mut()?;
    ctx.data_mut(|data| {
        data.remove::<crate::ui::visualization::representations::depth_surface::SurfaceSubmission>(
            egui::Id::new("usf.bevy_surface_submission"),
        )
    });
    let mut root = egui::Ui::new(
        ctx.clone(),
        egui::Id::new("usf_workbench_root"),
        egui::UiBuilder::new().max_rect(ctx.viewport_rect()),
    );
    workbench.draw_ui(&mut root);
    let workbench_draw_ms = frame_started.elapsed().as_secs_f64() * 1_000.0;
    let submission = crate::ui::visualization::representations::depth_surface::take_submission(ctx);
    let (mut camera, mut transform, mut projection) = scene_camera.into_inner();
    let Some(submission) = submission else {
        crate::ui::visualization::representations::depth_surface::append_diagnostic(
            ctx,
            format!("Workbench UI: {workbench_draw_ms:.2} ms; no scene submission"),
        );
        camera.is_active = false;
        set_mesh_visibility(&mut commands, handles.fill.as_ref(), Visibility::Hidden);
        set_mesh_visibility(&mut commands, handles.edges.as_ref(), Visibility::Hidden);
        handles.last_batch_key = None;
        return Ok(());
    };

    camera.is_active = true;
    let scale = window.scale_factor() as f32;
    let rect = submission.rect;
    camera.viewport = Some(Viewport {
        physical_position: UVec2::new(
            (rect.min.x * scale).max(0.0) as u32,
            (rect.min.y * scale).max(0.0) as u32,
        ),
        physical_size: UVec2::new(
            (rect.width() * scale).max(1.0) as u32,
            (rect.height() * scale).max(1.0) as u32,
        ),
        ..default()
    });
    // Provider projections already rebase each model into the active bounded
    // view chart. Keep mesh assets there and move the camera, so camera motion
    // no longer rebuilds every triangle on the CPU.
    let (_, up, forward) = crate::ui::viewport::view_basis(&submission.view);
    *transform = Transform::from_translation(Vec3::from_array(
        submission.view.position.map(|value| value as f32),
    ))
    .looking_to(
        Vec3::from_array(forward.map(|value| value as f32)),
        Vec3::from_array(up.map(|value| value as f32)),
    );
    *projection = match submission.view.mode {
        crate::ui::viewport::ViewMode::Perspective => {
            let near = crate::ui::viewport::camera_near_clip_distance(&submission.view) as f32;
            Projection::Perspective(PerspectiveProjection {
                fov: crate::ui::viewport::vertical_fov_radians(&submission.view) as f32,
                near,
                far: 1.0e6,
                near_clip_plane: Vec4::new(0.0, 0.0, -1.0, -near),
                ..default()
            })
        }
        _ => Projection::Orthographic(OrthographicProjection {
            near: crate::ui::viewport::camera_near_clip_distance(&submission.view) as f32,
            far: 1.0e6,
            scaling_mode: bevy::camera::ScalingMode::FixedVertical {
                viewport_height: (submission.view.effective_view_range() * 2.0) as f32,
            },
            ..OrthographicProjection::default_3d()
        }),
    };

    #[cfg(feature = "profiling-tracy")]
    let _mesh_build_span = bevy::log::info_span!(
        "usf.viewport.cpu_mesh_build",
        triangles = submission
            .batch
            .parts
            .iter()
            .map(|part| part.triangles.len())
            .sum::<usize>(),
        edges = submission
            .batch
            .parts
            .iter()
            .map(|part| part.edges.len())
            .sum::<usize>(),
    )
    .entered();
    let scene_changed = handles.last_batch_key.as_ref().is_none_or(|previous| {
        previous.len() != submission.batch.parts.len()
            || previous
                .iter()
                .zip(&submission.batch.parts)
                .any(|(left, right)| !std::sync::Arc::ptr_eq(left, right))
    });
    let mut mesh_build_ms = 0.0;
    let mut scene_update_ms = 0.0;
    if scene_changed {
        let mesh_build_started = std::time::Instant::now();
        let (fill_mesh, edge_mesh) = meshes_from_submission(&submission.batch);
        mesh_build_ms = mesh_build_started.elapsed().as_secs_f64() * 1_000.0;
        let scene_update_started = std::time::Instant::now();
        let fill_material = handles.fill_material.clone();
        let edge_material = handles.edge_material.clone();
        update_mesh(
            &mut commands,
            &mut meshes,
            &mut handles.fill,
            fill_mesh,
            fill_material,
        );
        update_mesh(
            &mut commands,
            &mut meshes,
            &mut handles.edges,
            edge_mesh,
            edge_material,
        );
        scene_update_ms = scene_update_started.elapsed().as_secs_f64() * 1_000.0;
        handles.last_batch_key = Some(submission.batch.parts.clone());
    }
    #[cfg(feature = "profiling-tracy")]
    drop(_mesh_build_span);
    crate::ui::visualization::representations::depth_surface::append_diagnostic(
        ctx,
        format!(
            "Frame CPU: UI+composition {workbench_draw_ms:.2} ms; Bevy mesh build {mesh_build_ms:.2} ms; asset update {scene_update_ms:.2} ms; scales S{} ({:.3}), boom {:.3} base / {:.3} effective; scene {} triangles, {} edges",
            submission.view.focus_address.scale().exponent(),
            submission.view.scale_zoom_log10,
            submission.view.boom_length,
            submission.view.effective_boom_length(),
            submission
                .batch
                .parts
                .iter()
                .map(|part| part.triangles.len())
                .sum::<usize>(),
            submission
                .batch
                .parts
                .iter()
                .map(|part| part.edges.len())
                .sum::<usize>(),
        ),
    );
    Ok(())
}

fn set_mesh_visibility(
    commands: &mut Commands,
    mesh: Option<&(Entity, Handle<Mesh>)>,
    visibility: Visibility,
) {
    if let Some((entity, _)) = mesh {
        commands.entity(*entity).insert(visibility);
    }
}

fn update_mesh(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    current: &mut Option<(Entity, Handle<Mesh>)>,
    next: Option<Mesh>,
    material: Handle<StandardMaterial>,
) {
    match (current.as_ref(), next) {
        (Some((entity, handle)), Some(next)) => {
            if let Some(mut mesh) = meshes.get_mut(handle) {
                *mesh = next;
            }
            commands.entity(*entity).insert(Visibility::Visible);
        }
        (None, Some(next)) => {
            let handle = meshes.add(next);
            let entity = commands
                .spawn((
                    Mesh3d(handle.clone()),
                    MeshMaterial3d(material),
                    Transform::default(),
                    RenderLayers::layer(0),
                ))
                .id();
            *current = Some((entity, handle));
        }
        (Some((entity, _)), None) => {
            commands.entity(*entity).insert(Visibility::Hidden);
        }
        (None, None) => {}
    }
}

fn meshes_from_submission(
    batch: &crate::ui::visualization::representations::depth_surface::SurfaceBatch,
) -> (Option<Mesh>, Option<Mesh>) {
    let triangle_count = batch
        .parts
        .iter()
        .map(|part| part.triangles.len())
        .sum::<usize>();
    let edge_count = batch
        .parts
        .iter()
        .map(|part| part.edges.len())
        .sum::<usize>();
    let mut positions = Vec::<[f32; 3]>::with_capacity(triangle_count * 3);
    let mut colors = Vec::<[f32; 4]>::with_capacity(triangle_count * 3);
    for triangle in batch.parts.iter().flat_map(|part| &part.triangles) {
        // Preserve primitive arity: a single unrepresentable source point
        // drops the whole triangle, never two loose vertices.
        let triangle_positions = triangle.points.map(|point| point.map(|value| value as f32));
        if triangle_positions
            .iter()
            .flatten()
            .all(|value| value.is_finite())
        {
            positions.extend(triangle_positions);
            colors.extend(triangle.colors.map(|color| color.to_normalized_gamma_f32()));
        }
    }
    let fill = (!positions.is_empty()).then(|| {
        let mut mesh = empty_mesh(PrimitiveTopology::TriangleList);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh
    });

    let mut positions = Vec::<[f32; 3]>::with_capacity(edge_count * 2);
    let mut colors = Vec::<[f32; 4]>::with_capacity(edge_count * 2);
    for edge in batch.parts.iter().flat_map(|part| &part.edges) {
        let start = edge.start.map(|value| value as f32);
        let end = edge.end.map(|value| value as f32);
        if start
            .iter()
            .chain(end.iter())
            .all(|value| value.is_finite())
        {
            positions.extend([start, end]);
            let color = edge.color.to_normalized_gamma_f32();
            colors.extend([color, color]);
        }
    }
    let edges = (!positions.is_empty()).then(|| {
        let mut mesh = empty_mesh(PrimitiveTopology::LineList);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh
    });
    (fill, edges)
}
