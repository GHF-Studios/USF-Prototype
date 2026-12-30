/// A bounded region of a parent chart represented by a child chart. Half
/// extents follow child-chart axes and are measured in parent-chart units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScaleRegion {
    pub center_in_target: [f64; 3],
    pub half_extent_in_target: [f64; 3],
    pub basis_in_target: [[f64; 3]; 3],
}

impl ScaleRegion {
    pub fn is_valid(self) -> bool {
        self.center_in_target.iter().all(|value| value.is_finite())
            && self
                .half_extent_in_target
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && (0..3).all(|left| {
                (0..3).all(|right| {
                    let dot = (0..3)
                        .map(|row| {
                            self.basis_in_target[row][left] * self.basis_in_target[row][right]
                        })
                        .sum::<f64>();
                    let expected = if left == right { 1.0 } else { 0.0 };
                    dot.is_finite() && (dot - expected).abs() <= 1.0e-9
                })
            })
    }
}
