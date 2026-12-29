use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use crate::usf_content::geometry::cube_recipe_path::CubeRecipePath;
use crate::usf_content::geometry::cubes::CubeContent;
use usf_core::runtime::ViewDemand;
use usf_core::{PhenomenonId, RealizationId, SpatialChartId};

#[derive(Clone, Debug, Default)]
pub(in crate::runtime::poc_universe_state::geometry_runtime) struct CubeGenerationState {
    /// Canonical realizations that still have a content-authored refinement rule.
    /// This is durable work inventory, not a bounded queue: the per-pass schedule
    /// budget bounds how many parents are serviced at once.
    pub expandable: Arc<BTreeMap<RealizationId, usize>>,
    /// Canonically generated child → owning generation parent. View changes do
    /// not remove these accepted world facts.
    pub generated_parent: Arc<BTreeMap<RealizationId, RealizationId>>,
    /// Generated identities retain their content paths for the run. This
    /// detects a hash collision against any previously issued identity.
    pub generated_realization_paths: Arc<BTreeMap<RealizationId, CubeRecipePath>>,
    pub generated_phenomenon_paths: Arc<BTreeMap<PhenomenonId, CubeRecipePath>>,
    /// Generated identities explicitly removed by runtime commands. Their
    /// parent recipe does not silently recreate them during this run.
    pub suppressed: Arc<BTreeSet<RealizationId>>,
    /// Runtime-edited generated realizations prevent an ancestor edit from
    /// silently regenerating and overwriting their accepted descendants.
    pub edited_realizations: Arc<BTreeSet<RealizationId>>,
}

/// Observer-specific work and projection state. This resource may affect what
/// is prepared for a view, but it does not own accepted world facts.
#[derive(Clone, Debug, Default)]
pub(in crate::runtime::poc_universe_state::geometry_runtime) struct CubePresentationState {
    /// Renderable realizations selected by the latest valid view demand.
    /// `None` means no view-specific projection was requested.
    pub presentation_visible: Option<Arc<BTreeSet<RealizationId>>>,
    /// Round-robin cursor for bounded view servicing; never simulation state.
    pub(crate) last_scheduled_parent: Option<RealizationId>,
    /// Progress through one demand's inventory scan.
    pub(crate) pending_view_service: Option<PendingViewService>,
    pub(crate) last_view_service: Option<ViewServiceKey>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViewServiceKey {
    pub(super) demand: ViewDemand,
    pub(super) anchor: SpatialChartId,
    pub(super) requested_floor: i32,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingViewService {
    pub(super) key: ViewServiceKey,
    pub(super) remaining_parents: usize,
}

impl CubeGenerationState {
    pub fn from_definition(definition: &CubeContent) -> Self {
        let mut expandable = BTreeMap::new();
        if definition.generation.generation_depth > 0
            && definition
                .realizations
                .iter()
                .any(|item| item.id == definition.generation.root_realization)
        {
            expandable.insert(definition.generation.root_realization, 0);
        }
        Self {
            expandable: Arc::new(expandable),
            generated_parent: Arc::default(),
            generated_realization_paths: Arc::default(),
            generated_phenomenon_paths: Arc::default(),
            suppressed: Arc::default(),
            edited_realizations: Arc::default(),
        }
    }
}
