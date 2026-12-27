use core::num::NonZeroU8;

/// Application termination status exposed by USF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppExit {
    #[default]
    Success,
    Error(NonZeroU8),
}

impl AppExit {
    pub const fn error() -> Self {
        Self::Error(NonZeroU8::MIN)
    }
    pub const fn from_code(code: u8) -> Self {
        match NonZeroU8::new(code) {
            Some(code) => Self::Error(code),
            None => Self::Success,
        }
    }
    pub const fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Error(code) => code.get(),
        }
    }
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }
}

impl From<bevy_app::AppExit> for AppExit {
    fn from(value: bevy_app::AppExit) -> Self {
        match value {
            bevy_app::AppExit::Success => Self::Success,
            bevy_app::AppExit::Error(code) => Self::Error(code),
        }
    }
}

impl From<AppExit> for bevy_app::AppExit {
    fn from(value: AppExit) -> Self {
        match value {
            AppExit::Success => Self::Success,
            AppExit::Error(code) => Self::Error(code),
        }
    }
}
