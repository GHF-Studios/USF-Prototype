use crate::runtime::SpatialGeometrySnapshot;
use usf_core::runtime::SpatialChartMappingSnapshot;

/// Affine conversion between two bounded scale-local charts. This is shared
/// by observer navigation and presentation so both follow identical geometry.
#[derive(Clone, Copy)]
pub(crate) struct ChartTransform {
    pub(crate) linear: [[f64; 3]; 3],
    pub(crate) translation: [f64; 3],
}

impl ChartTransform {
    pub(crate) fn from_bounds(
        source_center: [f64; 3],
        source_half_extent: [f64; 3],
        target_center: [f64; 3],
        target_half_extent: [f64; 3],
        source_basis_in_target: [[f64; 3]; 3],
    ) -> Option<Self> {
        if source_center
            .iter()
            .chain(target_center.iter())
            .chain(source_half_extent.iter())
            .chain(target_half_extent.iter())
            .chain(source_basis_in_target.iter().flatten())
            .any(|value| !value.is_finite())
            || source_half_extent
                .iter()
                .chain(target_half_extent.iter())
                .any(|value| *value <= 0.0)
        {
            return None;
        }
        let linear = std::array::from_fn(|row| {
            std::array::from_fn(|column| {
                source_basis_in_target[row][column] * target_half_extent[column]
                    / source_half_extent[column]
            })
        });
        let translation = subtract(target_center, apply_linear(linear, source_center));
        linear
            .iter()
            .flatten()
            .chain(translation.iter())
            .all(|value| value.is_finite())
            .then_some(Self {
                linear,
                translation,
            })
    }

    pub(crate) fn from_mapping(
        source_geometry: &SpatialGeometrySnapshot,
        mapping: &SpatialChartMappingSnapshot,
    ) -> Option<Self> {
        let (source_center, source_half_extent) = geometry_bounds(source_geometry)?;
        Self::from_bounds(
            source_center,
            source_half_extent,
            mapping.source_region_center?,
            mapping.source_region_half_extent?,
            mapping.source_basis_in_target?,
        )
    }

    pub(crate) fn from_render_mapping(
        mapping: &super::visualization::GeometryRenderMapping,
    ) -> Option<Self> {
        Self::from_bounds(
            mapping.source_center,
            mapping.source_half_extent,
            mapping.target_center,
            mapping.target_half_extent,
            mapping.source_basis_in_target,
        )
    }

    pub(crate) fn inverse(self) -> Option<Self> {
        let linear = inverse_3x3(self.linear)?;
        let translation = scale(apply_linear(linear, self.translation), -1.0);
        Some(Self {
            linear,
            translation,
        })
    }

    pub(crate) fn point(self, point: [f64; 3]) -> [f64; 3] {
        add(apply_linear(self.linear, point), self.translation)
    }
}

pub(crate) fn inverse_linear(matrix: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    inverse_3x3(matrix)
}

pub(crate) fn geometry_bounds(geometry: &SpatialGeometrySnapshot) -> Option<([f64; 3], [f64; 3])> {
    if geometry.vertices.is_empty()
        || geometry
            .vertices
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
    {
        return None;
    }
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for point in &geometry.vertices {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(point[axis]);
            maximum[axis] = maximum[axis].max(point[axis]);
        }
    }
    let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let half_extent = std::array::from_fn(|axis| (maximum[axis] - minimum[axis]) * 0.5);
    half_extent
        .iter()
        .all(|extent| extent.is_finite() && *extent > 0.0)
        .then_some((center, half_extent))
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

fn subtract(left: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| left[axis] - right[axis])
}

fn scale(vector: [f64; 3], value: f64) -> [f64; 3] {
    vector.map(|component| component * value)
}
