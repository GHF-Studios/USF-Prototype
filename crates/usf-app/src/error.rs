/// Built-in policy for errors raised by scheduled systems, conditions,
/// commands, and observers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ErrorPolicy {
    /// React according to each error's severity metadata.
    #[default]
    MatchSeverity,
    /// Escalate every handled error to a panic.
    Panic,
    /// Log all handled errors as errors.
    Error,
    /// Log all handled errors as warnings.
    Warn,
    /// Log all handled errors as informational messages.
    Info,
    /// Log all handled errors at debug level.
    Debug,
    /// Log all handled errors at trace level.
    Trace,
    /// Discard handled errors.
    Ignore,
}

impl ErrorPolicy {
    pub(crate) fn backend_handler(self) -> bevy_ecs::error::ErrorHandler {
        use bevy_ecs::error;
        match self {
            Self::MatchSeverity => error::match_severity,
            Self::Panic => error::panic,
            Self::Error => error::error,
            Self::Warn => error::warn,
            Self::Info => error::info,
            Self::Debug => error::debug,
            Self::Trace => error::trace,
            Self::Ignore => error::ignore,
        }
    }
}
