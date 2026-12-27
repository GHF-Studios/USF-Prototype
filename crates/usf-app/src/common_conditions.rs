//! Common schedule conditions expressed through USF system parameters.

use usf_ecs::{
    ComponentType, Local, MessageReader, Or, Query, QueryFilter, RemovedComponents, Res,
    SparseStorage, TableStorage, With,
};

/// Returns true only on the first evaluation of this condition.
pub fn run_once(mut has_run: Local<bool>) -> bool {
    if *has_run {
        false
    } else {
        *has_run = true;
        true
    }
}

/// Runs while the specified resource exists.
pub fn resource_exists<T: Send + Sync + 'static>(resource: Option<Res<T>>) -> bool {
    resource.is_some()
}

/// Runs when the specified resource was added during the current
/// change-detection interval.
pub fn resource_added<T: Send + Sync + 'static>(resource: Option<Res<T>>) -> bool {
    resource.is_some_and(|resource| resource.is_added())
}

/// Generates a condition that is true when the resource equals the captured
/// value. This condition requires the resource to exist.
pub fn resource_equals<T: Send + Sync + PartialEq + 'static>(
    value: T,
) -> impl FnMut(Res<T>) -> bool {
    move |resource| *resource == value
}

/// Generates a condition that is true when the resource exists and equals
/// the captured value.
pub fn resource_exists_and_equals<T: Send + Sync + PartialEq + 'static>(
    value: T,
) -> impl FnMut(Option<Res<T>>) -> bool {
    move |resource| resource.is_some_and(|resource| *resource == value)
}

/// Generates a condition that is true when the resource exists and satisfies
/// the predicate.
pub fn resource_exists_and<T: Send + Sync + 'static>(
    condition: impl Fn(&T) -> bool,
) -> impl FnMut(Option<Res<T>>) -> bool {
    move |resource| resource.is_some_and(|resource| condition(&resource))
}

/// Runs when the specified resource was added or changed since the previous
/// change-detection tick. The condition is skipped if the resource is absent.
pub fn resource_changed<T: Send + Sync + 'static>(resource: Res<T>) -> bool {
    resource.is_changed()
}

/// Runs when the specified resource exists and was added or changed since the
/// previous change-detection tick.
pub fn resource_exists_and_changed<T: Send + Sync + 'static>(resource: Option<Res<T>>) -> bool {
    resource.is_some_and(|resource| resource.is_changed())
}

/// Runs when the specified resource was changed, added, or removed since the
/// previous condition evaluation.
pub fn resource_changed_or_removed<T: Send + Sync + 'static>(
    resource: Option<Res<T>>,
    mut existed: Local<bool>,
) -> bool {
    match resource {
        Some(resource) => {
            *existed = true;
            resource.is_changed()
        }
        None if *existed => {
            *existed = false;
            true
        }
        None => false,
    }
}

/// Runs when the specified resource has been removed since the previous
/// condition evaluation.
pub fn resource_removed<T: Send + Sync + 'static>(
    resource: Option<Res<T>>,
    mut existed: Local<bool>,
) -> bool {
    match resource {
        Some(_) => {
            *existed = true;
            false
        }
        None if *existed => {
            *existed = false;
            true
        }
        None => false,
    }
}

/// Runs when the message reader has unread messages of the specified type.
pub fn on_message<T: Send + Sync + 'static>(mut messages: MessageReader<T>) -> bool {
    messages.read().count() > 0
}

/// Runs when one or more components of the specified type were removed since
/// this condition last ran.
pub fn any_component_removed<T: ComponentType>(
    mut table_removed: RemovedComponents<T, TableStorage>,
    mut sparse_removed: RemovedComponents<T, SparseStorage>,
) -> bool {
    let table_had_removals = table_removed.read().count() > 0;
    let sparse_had_removals = sparse_removed.read().count() > 0;
    table_had_removals || sparse_had_removals
}

/// Runs while at least one entity has the specified component.
pub fn any_with_component<T: ComponentType>(
    query: Query<(), Or<(With<T, TableStorage>, With<T, SparseStorage>)>>,
) -> bool {
    !query.is_empty()
}

/// Runs when at least one entity matches the supplied query filter.
pub fn any_match_filter<F: QueryFilter>(query: Query<(), F>) -> bool {
    !query.is_empty()
}

/// Negates another read-only system condition.
pub fn not<Condition, Marker>(
    condition: Condition,
) -> bevy_ecs::schedule::NotSystem<Condition::System>
where
    Condition: usf_ecs::IntoSystem<(), bool, Marker>,
    Condition::System: usf_ecs::ReadOnlySystem,
{
    bevy_ecs::schedule::common_conditions::not(condition)
}

/// Runs when another condition's result changes from its previous evaluation.
pub fn condition_changed<Condition, Marker, Input>(
    condition: Condition,
) -> impl bevy_ecs::schedule::SystemCondition<(), Input>
where
    Input: usf_ecs::SystemInput,
    for<'i> Input:
        bevy_ecs::system::SystemInput<Inner<'i> = <Input as usf_ecs::SystemInput>::Inner<'i>>,
    Condition: usf_ecs::IntoSystem<Input, bool, Marker>,
    Condition::System: usf_ecs::ReadOnlySystem,
{
    bevy_ecs::schedule::common_conditions::condition_changed(condition)
}

/// Runs when another condition changes to the requested boolean value.
pub fn condition_changed_to<Condition, Marker, Input>(
    value: bool,
    condition: Condition,
) -> impl bevy_ecs::schedule::SystemCondition<(), Input>
where
    Input: usf_ecs::SystemInput,
    for<'i> Input:
        bevy_ecs::system::SystemInput<Inner<'i> = <Input as usf_ecs::SystemInput>::Inner<'i>>,
    Condition: usf_ecs::IntoSystem<Input, bool, Marker>,
    Condition::System: usf_ecs::ReadOnlySystem,
{
    bevy_ecs::schedule::common_conditions::condition_changed_to(value, condition)
}
