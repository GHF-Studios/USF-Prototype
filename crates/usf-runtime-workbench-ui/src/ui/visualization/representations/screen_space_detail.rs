//! Reusable projected-size policy for view-only representation detail.

#[derive(Clone, Copy)]
pub(super) struct ScreenFootprint {
    pub width: f64,
    pub height: f64,
    pub area: f64,
}

#[derive(Clone, Copy)]
pub(super) struct ScreenSpaceDetailPolicy {
    enter_area: f64,
    exit_area: f64,
    enter_span: f64,
    exit_span: f64,
}

impl ScreenSpaceDetailPolicy {
    /// Conservative default for the current nested-chart workbench proof.
    /// Other representations can choose different content-appropriate detail
    /// alternatives without changing the meaning of Scale or simulation state.
    pub const WORKBENCH_DEFAULT: Self = Self {
        enter_area: 64.0,
        exit_area: 16.0,
        enter_span: 2.0,
        exit_span: 1.0,
    };

    pub fn resolves(self, footprint: ScreenFootprint, already_open: bool) -> bool {
        let (minimum_area, minimum_span) = if already_open {
            (self.exit_area, self.exit_span)
        } else {
            (self.enter_area, self.enter_span)
        };
        footprint.area >= minimum_area
            && footprint.width >= minimum_span
            && footprint.height >= minimum_span
    }
}
