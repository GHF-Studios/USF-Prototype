use std::{collections::BTreeMap, sync::Arc};

use usf_app::{App, Schedule, exclusive_system};
use usf_core::RealizationId;
use usf_ecs::{ScheduleLabel, WorldMut};

#[derive(Clone, Copy, Debug)]
pub(super) struct GenerationTask {
    pub parent: RealizationId,
    pub depth: usize,
}

#[derive(Clone, Debug)]
pub(super) struct StreamScheduleInput {
    pub(super) budget: usize,
    pub(super) expandable: Arc<BTreeMap<RealizationId, usize>>,
    pub(super) start_after: Option<RealizationId>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct StreamScheduleOutput {
    pub(super) tasks: Vec<GenerationTask>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
pub(super) struct CubeGenerationSchedule;

pub(in crate::runtime::poc_universe_state::geometry_runtime) fn register_generation_schedule(
    app: &mut App,
) {
    let mut schedule = Schedule::new(CubeGenerationSchedule);
    schedule.add_systems(exclusive_system(select_generation_work));
    app.add_schedule(schedule);
}

fn select_generation_work(world: &mut WorldMut<'_>) {
    let Some(input) = world.get_resource::<StreamScheduleInput>().cloned() else {
        return;
    };
    let budget = input.budget.min(input.expandable.len());
    let mut tasks = Vec::with_capacity(budget);
    if let Some(cursor) = input.start_after {
        for (&parent, &depth) in input.expandable.range((
            std::ops::Bound::Excluded(cursor),
            std::ops::Bound::Unbounded,
        )) {
            if tasks.len() == budget {
                break;
            }
            tasks.push(GenerationTask { parent, depth });
        }
        for (&parent, &depth) in input.expandable.range(..=cursor) {
            if tasks.len() == budget {
                break;
            }
            tasks.push(GenerationTask { parent, depth });
        }
    } else {
        for (&parent, &depth) in input.expandable.iter().take(budget) {
            tasks.push(GenerationTask { parent, depth });
        }
    }
    world.insert_resource(StreamScheduleOutput { tasks });
}
