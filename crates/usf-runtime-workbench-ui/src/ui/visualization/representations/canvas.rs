//! Shared world canvas: resolve typed provider data, validate, then dispatch by method descriptor.
use super::{InteractivePoint, depth_surface, draw_single};
use crate::runtime::{ObservationContext, RuntimeAccess, UniverseSnapshot};
use crate::{
    ui::viewport::ViewState,
    ui::visualization::providers::{ProviderRegistry, provide_for_view},
};
use egui::{self, Rect};
use std::sync::Arc;
use usf_core::phenomenon::PhenomenonId;
use usf_core::runtime::{
    PhenomenonModelSnapshot, RealizationRelationSnapshot, SpatialGeometrySnapshot,
};

const COMPOSITE_SURFACE_CACHE_ID: &str = "usf.composite_surface_composition";

#[derive(Default)]
pub struct CanvasOutput {
    pub points: Vec<InteractivePoint>,
    pub errors: Vec<String>,
}

#[derive(Clone)]
struct CompositeSurfaceCache {
    key: CompositeSurfaceCacheKey,
    batch: Arc<depth_surface::SurfaceBatch>,
}

#[derive(Clone)]
struct CompositeSurfaceCacheKey {
    rect: Rect,
    view: ViewState,
    observation: ObservationContext,
    selected_phenomenon: Option<PhenomenonId>,
    selected_realization: Option<usf_core::phenomenon::RealizationId>,
    scales: Vec<String>,
    selected_scale: Option<String>,
    scale_contexts: Vec<String>,
    phenomenon_models: Vec<PhenomenonModelSnapshot>,
    relations: Vec<RealizationRelationSnapshot>,
    geometry: Vec<SpatialGeometrySnapshot>,
}

impl CompositeSurfaceCacheKey {
    fn new(
        rect: Rect,
        view: &ViewState,
        snapshot: &UniverseSnapshot,
        observation: &ObservationContext,
        selected_phenomenon: Option<PhenomenonId>,
        selected_realization: Option<usf_core::phenomenon::RealizationId>,
    ) -> Self {
        Self {
            rect,
            view: view.clone(),
            observation: observation.clone(),
            selected_phenomenon,
            selected_realization,
            scales: snapshot.scales.clone(),
            selected_scale: snapshot.selected_scale.clone(),
            scale_contexts: snapshot
                .scale_contexts
                .iter()
                .map(|context| context.scale.clone())
                .collect(),
            phenomenon_models: snapshot.phenomenon_models.clone(),
            relations: snapshot.realization_relations.clone(),
            geometry: snapshot.spatial_geometry.clone(),
        }
    }

    fn matches(&self, other: &Self) -> bool {
        self.rect == other.rect
            && self.view == other.view
            && self.observation == other.observation
            && self.selected_phenomenon == other.selected_phenomenon
            && self.selected_realization == other.selected_realization
            && self.scales == other.scales
            && self.selected_scale == other.selected_scale
            && self.scale_contexts == other.scale_contexts
            && self.phenomenon_models == other.phenomenon_models
            && self.relations == other.relations
            && same_geometry_buffers(&self.geometry, &other.geometry)
    }
}

fn same_geometry_buffers(
    left: &[SpatialGeometrySnapshot],
    right: &[SpatialGeometrySnapshot],
) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            left.phenomenon_id == right.phenomenon_id
                && left.realization_id == right.realization_id
                && left.realization_address == right.realization_address
                && left.scale == right.scale
                && left.name == right.name
                && left.local_bounds == right.local_bounds
                && left.sampling_divisions == right.sampling_divisions
                && Arc::ptr_eq(&left.vertices, &right.vertices)
                && Arc::ptr_eq(&left.triangles, &right.triangles)
                && Arc::ptr_eq(&left.vertex_colors, &right.vertex_colors)
                && same_morph_buffers(&left.parent_morph, &right.parent_morph)
                && same_morph_buffers(&left.child_transition_strip, &right.child_transition_strip)
        })
}

fn same_morph_buffers(
    left: &Option<usf_core::runtime::SurfaceMeshMorphSnapshot>,
    right: &Option<usf_core::runtime::SurfaceMeshMorphSnapshot>,
) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            left.parent_scale == right.parent_scale
                && left.replacement_bounds == right.replacement_bounds
                && Arc::ptr_eq(&left.source_vertices, &right.source_vertices)
                && Arc::ptr_eq(&left.target_vertices, &right.target_vertices)
                && Arc::ptr_eq(&left.triangles, &right.triangles)
        }
        _ => false,
    }
}

/// Shared by the Universe and inspection pages; each pane supplies its own view.
pub fn draw_composition(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    state: &dyn RuntimeAccess,
    providers: &ProviderRegistry,
) -> CanvasOutput {
    draw_composition_with_selection(
        painter,
        rect,
        view,
        snapshot,
        observation,
        state,
        observation.selected_phenomenon,
        observation.selected_realization,
        providers,
    )
}

/// Render provider data from the complete observation context while allowing
/// a page to keep another tab's Phenomenon selection out of its presentation.
pub fn draw_composition_with_selection(
    painter: &egui::Painter,
    rect: Rect,
    view: &ViewState,
    snapshot: &UniverseSnapshot,
    observation: &ObservationContext,
    state: &dyn RuntimeAccess,
    selected_phenomenon: Option<PhenomenonId>,
    selected_realization: Option<usf_core::phenomenon::RealizationId>,
    providers: &ProviderRegistry,
) -> CanvasOutput {
    let cache_key = observation.is_composite().then(|| {
        CompositeSurfaceCacheKey::new(
            rect,
            view,
            snapshot,
            observation,
            selected_phenomenon,
            selected_realization,
        )
    });
    if let Some(key) = &cache_key {
        let cached = painter.ctx().data(|data| {
            data.get_temp::<CompositeSurfaceCache>(egui::Id::new(COMPOSITE_SURFACE_CACHE_ID))
        });
        if let Some(cached) = cached.filter(|cached| cached.key.matches(key)) {
            // The grid method paints directly into egui rather than the Bevy
            // surface batch. Re-run only those lightweight layers on a cache
            // hit so caching the expensive geometry never hides the grid.
            let mut output = CanvasOutput::default();
            let mut ignored_surfaces = depth_surface::SurfaceBatch::default();
            for layer in view.composition.layers.iter().filter(|layer| {
                layer.visible
                    && matches!(
                        layer.source,
                        super::super::providers::ProviderRequest::CoordinateFrame
                    )
            }) {
                let result = provide_for_view(
                    providers,
                    snapshot,
                    observation,
                    &layer.source,
                    view.position,
                    state,
                    &view.focus_address,
                )
                .and_then(|data| {
                    layer.validate(&data)?;
                    draw_single(
                        painter,
                        rect,
                        view,
                        observation,
                        &data,
                        layer.representation,
                        selected_phenomenon,
                        selected_realization,
                        &mut output.points,
                        &mut ignored_surfaces,
                    )
                });
                if let Err(error) = result {
                    output.errors.push(error);
                }
            }
            depth_surface::paint(painter, rect, view, Arc::clone(&cached.batch));
            depth_surface::append_diagnostic(painter.ctx(), "Composite surfaces: cached");
            return output;
        }
    } else {
        painter.ctx().data_mut(|data| {
            data.remove::<CompositeSurfaceCache>(egui::Id::new(COMPOSITE_SURFACE_CACHE_ID));
        });
    }

    let mut output = CanvasOutput::default();
    let mut surfaces = depth_surface::SurfaceBatch::default();
    for layer in &view.composition.layers {
        if !layer.visible {
            continue;
        }
        // Composite mode composes the nested world grid and authored surfaces.
        // Field overlays still use one scale-local sampling contract and are
        // held back until their own cross-scale mapping is authored.
        if observation.is_composite()
            && !matches!(
                layer.source,
                super::super::providers::ProviderRequest::CoordinateFrame
                    | super::super::providers::ProviderRequest::SpatialGeometry
            )
        {
            continue;
        }
        let result = provide_for_view(
            providers,
            snapshot,
            observation,
            &layer.source,
            view.position,
            state,
            &view.focus_address,
        )
        .and_then(|data| {
            layer.validate(&data)?;
            draw_single(
                painter,
                rect,
                view,
                observation,
                &data,
                layer.representation,
                selected_phenomenon,
                selected_realization,
                &mut output.points,
                &mut surfaces,
            )
        });
        if let Err(error) = result {
            output.errors.push(error);
        }
    }
    let surfaces = Arc::new(surfaces);
    if let Some(key) = cache_key.filter(|_| output.errors.is_empty() && output.points.is_empty()) {
        painter.ctx().data_mut(|data| {
            data.insert_temp(
                egui::Id::new(COMPOSITE_SURFACE_CACHE_ID),
                CompositeSurfaceCache {
                    key,
                    batch: Arc::clone(&surfaces),
                },
            );
        });
    }
    depth_surface::paint(painter, rect, view, surfaces);
    if observation.is_composite() {
        depth_surface::append_diagnostic(painter.ctx(), "Composite surfaces: rebuilt");
    }
    output
}

pub fn value_label(value: f64, declared_unit: Option<&str>) -> String {
    match declared_unit {
        Some(unit) if !unit.is_empty() => format!("{value:.3} {unit}"),
        _ => format!("{value:.3}"),
    }
}
