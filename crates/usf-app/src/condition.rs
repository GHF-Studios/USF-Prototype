//! Boolean run-condition composition for app schedules.

/// Composes read-only systems that produce run-condition booleans.
///
/// Import this alongside [`crate::IntoSystemConfigs`] to use Bevy-shaped `.and_then`,
/// `.and_eager`, `.or_else`, `.or_eager`, and `.xor` condition composition.
pub trait SystemCondition<Marker>: usf_ecs::IntoSystem<(), bool, Marker>
where
    <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System: usf_ecs::ReadOnlySystem,
{
    fn and_then<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::AndThen<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::and_then(first, second)
    }

    fn and_eager<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::AndEager<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::and_eager(first, second)
    }

    fn nand_then<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::NandThen<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::nand_then(first, second)
    }

    fn nand_eager<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::NandEager<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::nand_eager(first, second)
    }

    fn or_else<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::OrElse<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::or_else(first, second)
    }

    fn or_eager<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::OrEager<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::or_eager(first, second)
    }

    fn nor_else<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::NorElse<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::nor_else(first, second)
    }

    fn nor_eager<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::NorEager<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::nor_eager(first, second)
    }

    fn xnor<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::Xnor<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::xnor(first, second)
    }

    fn xor<Other, OtherMarker>(
        self,
        other: Other,
    ) -> bevy_ecs::schedule::Xor<
        <Self as usf_ecs::__private::IntoSystem<(), bool, Marker>>::System,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System,
    >
    where
        Other: SystemCondition<OtherMarker>,
        <Other as usf_ecs::__private::IntoSystem<(), bool, OtherMarker>>::System:
            usf_ecs::ReadOnlySystem,
    {
        let first = usf_ecs::IntoSystem::into_system(self);
        let second = usf_ecs::IntoSystem::into_system(other);
        bevy_ecs::schedule::SystemCondition::xor(first, second)
    }
}

impl<Condition, Marker> SystemCondition<Marker> for Condition
where
    Condition: usf_ecs::IntoSystem<(), bool, Marker>,
    Condition::System: usf_ecs::ReadOnlySystem,
{
}
