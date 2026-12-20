use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValuePort {
    pub id: String,
    pub value_type: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldPort {
    pub id: String,
    pub value_type: String,
    pub domain: String,
    pub access: super::AccessMode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RustUnit {
    pub id: String,
    pub rust_path: String,
    pub inputs: Vec<ValuePort>,
    pub outputs: Vec<ValuePort>,
    pub fields: Vec<FieldPort>,
}

/// A graph-addressable Rust item and editor-facing declaration. `rust_path` is
/// intentionally not treated as a callable signature; authored adapters own
/// invocation and the Rust compiler checks generated calls.
impl RustUnit {
    pub fn new(id: impl Into<String>, rust_path: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            rust_path: rust_path.into(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            fields: Vec::new(),
        }
    }

    pub fn input(mut self, id: impl Into<String>, value_type: impl Into<String>) -> Self {
        self.inputs.push(ValuePort {
            id: id.into(),
            value_type: value_type.into(),
        });
        self
    }

    pub fn output(mut self, id: impl Into<String>, value_type: impl Into<String>) -> Self {
        self.outputs.push(ValuePort {
            id: id.into(),
            value_type: value_type.into(),
        });
        self
    }

    pub fn field(
        mut self,
        id: impl Into<String>,
        value_type: impl Into<String>,
        domain: impl Into<String>,
        access: super::AccessMode,
    ) -> Self {
        self.fields.push(FieldPort {
            id: id.into(),
            value_type: value_type.into(),
            domain: domain.into(),
            access,
        });
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog {
    units: BTreeMap<String, RustUnit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CatalogError {
    DuplicateUnitId(String),
    DuplicatePortId { unit: String, port: String },
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateUnitId(id) => write!(f, "duplicate Rust unit id `{id}`"),
            Self::DuplicatePortId { unit, port } => {
                write!(f, "Rust unit `{unit}` declares duplicate port id `{port}`")
            }
        }
    }
}

impl std::error::Error for CatalogError {}

impl Catalog {
    pub fn gravity_poc() -> Result<Self, CatalogError> {
        Self::try_new([
            RustUnit::new(
                "initialize-point-masses",
                "crate::definition::gravity::initialize_point_masses",
            )
            .field(
                "point-masses",
                "PointMasses",
                "PerScale",
                super::AccessMode::Initialize,
            ),
            RustUnit::new(
                "advance-point-masses",
                "crate::definition::gravity::advance_point_masses",
            )
            .field(
                "point-masses",
                "PointMasses",
                "PerScale",
                super::AccessMode::ReadWrite,
            ),
        ])
    }

    pub fn try_new(units: impl IntoIterator<Item = RustUnit>) -> Result<Self, CatalogError> {
        let mut catalog = BTreeMap::new();
        for unit in units {
            if catalog.contains_key(&unit.id) {
                return Err(CatalogError::DuplicateUnitId(unit.id));
            }
            let mut ids = std::collections::BTreeSet::new();
            for port in unit
                .inputs
                .iter()
                .chain(unit.outputs.iter())
                .map(|port| port.id.as_str())
                .chain(unit.fields.iter().map(|port| port.id.as_str()))
            {
                if !ids.insert(port) {
                    return Err(CatalogError::DuplicatePortId {
                        unit: unit.id.clone(),
                        port: port.into(),
                    });
                }
            }
            catalog.insert(unit.id.clone(), unit);
        }
        Ok(Self { units: catalog })
    }

    pub fn get(&self, id: &str) -> Option<&RustUnit> {
        self.units.get(id)
    }

    pub fn units(&self) -> impl Iterator<Item = &RustUnit> {
        self.units.values()
    }
}
