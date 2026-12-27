use crate::ChangeTick;

/// The system's prior and current world change ticks for this execution.
#[derive(bevy_ecs::system::SystemParam)]
pub struct SystemChangeTick {
    inner: bevy_ecs::system::SystemChangeTick,
}

impl SystemChangeTick {
    /// Tick observed on the previous execution of this system.
    pub fn last_run(&self) -> ChangeTick {
        ChangeTick::from_backend(self.inner.last_run())
    }

    /// Tick observed at the start of this system execution.
    pub fn this_run(&self) -> ChangeTick {
        ChangeTick::from_backend(self.inner.this_run())
    }
}

/// The name assigned to the currently running system, for diagnostics and logs.
#[derive(bevy_ecs::system::SystemParam)]
pub struct SystemName {
    inner: bevy_ecs::system::SystemName,
}

impl SystemName {
    /// Return the system name as a borrowed string. Without the USF ECS
    /// `debug` feature, the substrate may return a placeholder name.
    pub fn as_str(&self) -> &str {
        self.inner.as_str()
    }

    /// Return an owned system name.
    pub fn name(&self) -> String {
        self.as_str().to_owned()
    }
}

impl core::fmt::Display for SystemName {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.as_str().fmt(formatter)
    }
}
