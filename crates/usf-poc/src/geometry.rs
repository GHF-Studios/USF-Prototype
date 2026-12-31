//! Scale-local geometry definitions and indexed surface extraction.
use usf_core::{LocalPosition, Scale, ScalePathAddress};
use usf_ecs::Component;

const RADIX: usize = Scale::RADIX as usize;

/// Authored shape choice and its local placement. Shape algorithms stay in the
/// POC engine; content selects and parameterizes them.
#[derive(Clone, Debug)]
pub struct GeometryDefinition {
    pub scale: Scale,
    pub center: LocalPosition,
    pub half_extent: f64,
    pub shape: ShapeDefinition,
}

#[derive(Clone, Debug)]
pub enum ShapeDefinition {
    Cube,
    /// Keep a subcell only when fewer than two axes use a central digit.
    /// Recursive subdivision uses the Core's radix-10 address cells.
    DecimalMenger {
        central_digits: [u8; 2],
    },
}

/// Axis-aligned local bounding envelope. A procedural shape may have holes
/// inside this envelope; it is not a claim that every point is occupied.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct GeometryBounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl GeometryBounds {
    pub fn contains(self, position: LocalPosition) -> bool {
        let p = position.coordinates();
        (0..3).all(|axis| self.min[axis] <= p[axis] && p[axis] < self.max[axis])
    }

    pub fn center(self) -> [f64; 3] {
        std::array::from_fn(|axis| (self.min[axis] + self.max[axis]) * 0.5)
    }

    pub fn half_extent(self) -> [f64; 3] {
        std::array::from_fn(|axis| (self.max[axis] - self.min[axis]) * 0.5)
    }
}

impl GeometryDefinition {
    pub(crate) fn bounds(&self) -> Option<GeometryBounds> {
        if !self.half_extent.is_finite() || self.half_extent <= 0.0 {
            return None;
        }
        if let ShapeDefinition::DecimalMenger { central_digits } = &self.shape {
            if central_digits[0] >= Scale::RADIX
                || central_digits[1] >= Scale::RADIX
                || central_digits[0] == central_digits[1]
            {
                return None;
            }
        }
        let center = self.center.coordinates();
        let bounds = GeometryBounds {
            min: center.map(|p| p - self.half_extent),
            max: center.map(|p| p + self.half_extent),
        };
        (0..3)
            .all(|axis| {
                bounds.min[axis].is_finite()
                    && bounds.max[axis].is_finite()
                    && bounds.min[axis] < bounds.max[axis]
            })
            .then_some(bounds)
    }

    pub(crate) fn mesh(&self, address: &ScalePathAddress, bounds: GeometryBounds) -> SurfaceMesh {
        match &self.shape {
            ShapeDefinition::Cube => SurfaceMesh::cuboid(bounds),
            ShapeDefinition::DecimalMenger { central_digits } => {
                if address
                    .path()
                    .iter()
                    .any(|cell| !menger_cell_is_solid(cell.digits(), *central_digits))
                {
                    SurfaceMesh::default()
                } else {
                    SurfaceMesh::decimal_menger(bounds, *central_digits)
                }
            }
        }
    }
}

/// Indexed triangle surface consumed by Core observations and the generic UI.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct SurfaceMesh {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl SurfaceMesh {
    fn cuboid(bounds: GeometryBounds) -> Self {
        let [x0, y0, z0] = bounds.min;
        let [x1, y1, z1] = bounds.max;
        let mut mesh = Self::default();
        mesh.quad([[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]]);
        mesh.quad([[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]]);
        mesh.quad([[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]]);
        mesh.quad([[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]]);
        mesh.quad([[x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]]);
        mesh.quad([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]]);
        mesh
    }

    fn decimal_menger(bounds: GeometryBounds, central_digits: [u8; 2]) -> Self {
        let mut occupied = [[[false; RADIX]; RADIX]; RADIX];
        for x in 0..RADIX {
            for y in 0..RADIX {
                for z in 0..RADIX {
                    occupied[x][y][z] =
                        menger_cell_is_solid([x as u8, y as u8, z as u8], central_digits);
                }
            }
        }

        let mut mesh = Self::default();
        for x in 0..RADIX {
            for y in 0..RADIX {
                for z in 0..RADIX {
                    if !occupied[x][y][z] {
                        continue;
                    }
                    let digits = [x, y, z];
                    let lo = std::array::from_fn(|axis| {
                        bounds.min[axis]
                            + (bounds.max[axis] - bounds.min[axis]) * digits[axis] as f64
                                / Scale::RADIX as f64
                    });
                    let hi = std::array::from_fn(|axis| {
                        bounds.min[axis]
                            + (bounds.max[axis] - bounds.min[axis]) * (digits[axis] + 1) as f64
                                / Scale::RADIX as f64
                    });
                    let [x0, y0, z0] = lo;
                    let [x1, y1, z1] = hi;
                    if x == 0 || !occupied[x - 1][y][z] {
                        mesh.quad([[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]]);
                    }
                    if x == RADIX - 1 || !occupied[x + 1][y][z] {
                        mesh.quad([[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]]);
                    }
                    if y == 0 || !occupied[x][y - 1][z] {
                        mesh.quad([[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]]);
                    }
                    if y == RADIX - 1 || !occupied[x][y + 1][z] {
                        mesh.quad([[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]]);
                    }
                    if z == 0 || !occupied[x][y][z - 1] {
                        mesh.quad([[x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]]);
                    }
                    if z == RADIX - 1 || !occupied[x][y][z + 1] {
                        mesh.quad([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]]);
                    }
                }
            }
        }
        mesh
    }

    fn quad(&mut self, corners: [[f64; 3]; 4]) {
        let base = u32::try_from(self.vertices.len()).expect("mesh vertex count fits u32");
        self.vertices.extend(corners);
        self.triangles
            .extend([[base, base + 1, base + 2], [base, base + 2, base + 3]]);
    }
}

fn menger_cell_is_solid(digits: [u8; 3], central_digits: [u8; 2]) -> bool {
    digits
        .iter()
        .filter(|digit| central_digits.contains(*digit))
        .count()
        < 2
}
