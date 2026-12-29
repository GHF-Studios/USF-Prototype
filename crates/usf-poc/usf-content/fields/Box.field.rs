use usf_core::{
    SpatialChartId,
    definition::{FieldDefinition, FieldDefinitionKind},
    field::Field,
};

/// A point in one scale-local chart. Equal coordinates in two charts are
/// different addresses even when one has no Phenomenon realization.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxAddress {
    pub chart: SpatialChartId,
    pub position: [f64; 3],
}

/// One analytical axis-aligned box procedure in a scale-local chart.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxProcedure {
    pub id: String,
    pub phenomenon_id: usf_core::PhenomenonId,
    pub chart_id: SpatialChartId,
    pub center: [f64; 3],
    pub half_extent: [f64; 3],
}

impl BoxProcedure {
    pub fn contains(&self, point: [f64; 3]) -> bool {
        point.iter().enumerate().all(|(axis, value)| {
            value.is_finite() && (value - self.center[axis]).abs() <= self.half_extent[axis]
        })
    }

    pub fn mesh(&self) -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
        let [x, y, z] = self.half_extent;
        let [cx, cy, cz] = self.center;
        let vertices = vec![
            [cx - x, cy - y, cz - z],
            [cx + x, cy - y, cz - z],
            [cx + x, cy + y, cz - z],
            [cx - x, cy + y, cz - z],
            [cx - x, cy - y, cz + z],
            [cx + x, cy - y, cz + z],
            [cx + x, cy + y, cz + z],
            [cx - x, cy + y, cz + z],
        ];
        let triangles = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        (vertices, triangles)
    }

    pub fn is_valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && self
                .half_extent
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
    }
}

/// Analytical occupancy Field. Its procedures are the authored geometry;
/// mesh extraction is a consumer-side representation of those procedures.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxField {
    procedures: Vec<BoxProcedure>,
}

impl BoxField {
    pub const DEFINITION_ID: &'static str = "geometry.boxes";

    pub fn new(procedures: Vec<BoxProcedure>) -> Result<Self, BoxFieldError> {
        if procedures.iter().any(|procedure| !procedure.is_valid()) {
            return Err(BoxFieldError::InvalidProcedure);
        }
        Ok(Self { procedures })
    }

    pub fn definition() -> FieldDefinition {
        FieldDefinition {
            id: Self::DEFINITION_ID.into(),
            name: "Box geometry".into(),
            rust_type: std::any::type_name::<Self>().into(),
            address_type: "BoxAddress { chart, position }".into(),
            value_type: "bool".into(),
            description: "Analytical occupancy from authored box procedures; geometry is not stored as a sample grid.".into(),
            kind: FieldDefinitionKind::Computed,
            source_field_ids: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxFieldError {
    InvalidProcedure,
    InvalidAddress,
}

impl Field for BoxField {
    type Address = BoxAddress;
    type Value = bool;
    type Error = BoxFieldError;
    type Procedures = Vec<BoxProcedure>;

    fn sample(&self, address: &Self::Address) -> Result<Option<Self::Value>, Self::Error> {
        if !address.position.iter().all(|value| value.is_finite()) {
            return Err(BoxFieldError::InvalidAddress);
        }
        let mut chart_procedures = self
            .procedures
            .iter()
            .filter(|procedure| procedure.chart_id == address.chart)
            .peekable();
        if chart_procedures.peek().is_none() {
            return Ok(None);
        }
        Ok(Some(
            chart_procedures.any(|procedure| procedure.contains(address.position)),
        ))
    }

    fn procedures(&self) -> &Self::Procedures {
        &self.procedures
    }
}
