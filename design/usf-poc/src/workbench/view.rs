use crate::gravity::Vec3;
use usf::scale::SpatialScale;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewpoint {
    scale: SpatialScale,
    position: Vec3,
    view_radius: f64,
}

impl Default for Viewpoint {
    fn default() -> Self {
        Self {
            scale: SpatialScale::new(0),
            position: Vec3([0.0, 0.0, 0.0]),
            view_radius: 2.0,
        }
    }
}

impl Viewpoint {
    pub fn new(scale: SpatialScale, position: Vec3, view_radius: f64) -> Self {
        Self {
            scale,
            position,
            view_radius: if view_radius.is_finite() && view_radius > 0.0 {
                view_radius
            } else {
                2.0
            },
        }
    }

    pub fn scale(self) -> SpatialScale {
        self.scale
    }

    pub fn set_scale(&mut self, scale: SpatialScale) {
        self.scale = scale;
    }

    pub fn position(self) -> Vec3 {
        self.position
    }

    pub fn set_position(&mut self, position: Vec3) -> bool {
        if position.0.iter().all(|coordinate| coordinate.is_finite()) {
            self.position = position;
            true
        } else {
            false
        }
    }

    pub fn view_radius(self) -> f64 {
        self.view_radius
    }

    pub fn set_view_radius(&mut self, view_radius: f64) -> bool {
        if view_radius.is_finite() && view_radius > 0.0 {
            self.view_radius = view_radius;
            true
        } else {
            false
        }
    }

    pub fn move_to_radar(&mut self, uv: [f64; 2]) -> bool {
        if uv
            .iter()
            .any(|coordinate| !coordinate.is_finite() || !(0.0..=1.0).contains(coordinate))
        {
            return false;
        }
        self.position.0[0] += (uv[0] - 0.5) * 2.0 * self.view_radius;
        self.position.0[1] += (0.5 - uv[1]) * 2.0 * self.view_radius;
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkbenchPage {
    Universe,
    Definition,
    Scales,
    Fields,
    Phenomena,
    SemanticState,
}

#[cfg(test)]
mod tests {
    use super::Viewpoint;
    use crate::gravity::Vec3;
    use usf::scale::SpatialScale;

    #[test]
    fn viewpoint_defaults_to_scale_zero() {
        let viewpoint = Viewpoint::default();

        assert_eq!(viewpoint.scale(), SpatialScale::new(0));
        assert_eq!(viewpoint.position(), Vec3([0.0, 0.0, 0.0]));
        assert_eq!(viewpoint.view_radius(), 2.0);
    }

    #[test]
    fn selecting_scale_preserves_exact_position() {
        let position = Vec3([1.234_567_891, -4.987_654_321, 0.000_000_123]);
        let mut viewpoint = Viewpoint::new(SpatialScale::new(4), position, 2.0);

        viewpoint.set_scale(SpatialScale::new(17));

        assert_eq!(viewpoint.scale(), SpatialScale::new(17));
        assert_eq!(viewpoint.position(), position);
    }

    #[test]
    fn radar_click_maps_xy_and_preserves_z() {
        let mut viewpoint = Viewpoint::new(SpatialScale::new(0), Vec3([1.0, -2.0, 7.0]), 2.5);

        assert!(viewpoint.move_to_radar([1.0, 0.0]));

        assert_eq!(viewpoint.position(), Vec3([3.5, 0.5, 7.0]));
        assert!(!viewpoint.move_to_radar([f64::NAN, 0.5]));
    }
}
