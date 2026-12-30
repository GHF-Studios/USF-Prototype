use usf_core::runtime::SpatialChartMappingSnapshot;

/// Affine conversion between two bounded scale-local charts. This is shared
/// by observer navigation and presentation so both follow identical geometry.
#[derive(Clone, Copy)]
pub(crate) struct ChartTransform {
    pub(crate) linear: [[f64; 3]; 3],
    pub(crate) translation: [f64; 3],
}

impl ChartTransform {
    pub(crate) fn identity() -> Self {
        Self {
            linear: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            translation: [0.0; 3],
        }
    }

    /// Coordinate transform is defined by chart metadata. Geometry is an
    /// optional occupant of a chart and must not determine its scale mapping.
    pub(crate) fn from_chart_mapping(mapping: &SpatialChartMappingSnapshot) -> Option<Self> {
        let units = mapping.source_units_in_target;
        let center = mapping.source_region_center?;
        let basis = mapping.source_basis_in_target?;
        if !units.is_finite() || units <= 0.0 {
            return None;
        }
        let linear =
            std::array::from_fn(|row| std::array::from_fn(|column| basis[row][column] * units));
        linear
            .iter()
            .flatten()
            .chain(center.iter())
            .all(|value| value.is_finite())
            .then_some(Self {
                linear,
                translation: center,
            })
    }

    pub(crate) fn from_render_mapping(
        mapping: &super::visualization::GeometryRenderMapping,
    ) -> Option<Self> {
        let linear = std::array::from_fn(|row| {
            std::array::from_fn(|column| {
                mapping.source_basis_in_target[row][column] * mapping.source_units_in_target
            })
        });
        linear
            .iter()
            .flatten()
            .chain(mapping.target_center.iter())
            .all(|value| value.is_finite())
            .then_some(Self {
                linear,
                translation: mapping.target_center,
            })
    }

    pub(crate) fn inverse(self) -> Option<Self> {
        let linear = inverse_3x3(self.linear)?;
        let translation = scale(apply_linear(linear, self.translation), -1.0);
        Some(Self {
            linear,
            translation,
        })
    }

    /// Compose `inner` followed by `self`.
    pub(crate) fn compose(self, inner: Self) -> Self {
        Self {
            linear: multiply_linear(self.linear, inner.linear),
            translation: add(
                apply_linear(self.linear, inner.translation),
                self.translation,
            ),
        }
    }

    pub(crate) fn point(self, point: [f64; 3]) -> [f64; 3] {
        add(apply_linear(self.linear, point), self.translation)
    }
}

pub(crate) fn inverse_linear(matrix: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    inverse_3x3(matrix)
}

pub(crate) fn apply_linear(linear: [[f64; 3]; 3], point: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| {
        (0..3)
            .map(|column| linear[row][column] * point[column])
            .sum()
    })
}

pub(crate) fn multiply_linear(left: [[f64; 3]; 3], right: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            (0..3)
                .map(|inner| left[row][inner] * right[inner][column])
                .sum()
        })
    })
}

fn inverse_3x3(matrix: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let [[a, b, c], [d, e, f], [g, h, i]] = matrix;
    let cofactors = [
        [e * i - f * h, c * h - b * i, b * f - c * e],
        [f * g - d * i, a * i - c * g, c * d - a * f],
        [d * h - e * g, b * g - a * h, a * e - b * d],
    ];
    let determinant = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if !determinant.is_finite() || determinant.abs() <= f64::MIN_POSITIVE {
        return None;
    }
    let inverse = cofactors.map(|row| row.map(|value| value / determinant));
    inverse
        .iter()
        .flatten()
        .all(|value| value.is_finite())
        .then_some(inverse)
}

fn add(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| left[axis] + right[axis])
}

fn scale(vector: [f64; 3], value: f64) -> [f64; 3] {
    vector.map(|component| component * value)
}
